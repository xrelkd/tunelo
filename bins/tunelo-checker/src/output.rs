use std::io::Write;

use tunelo_checker::{CheckSummary, TargetReport};

use crate::{
    error::Error,
    job::{OutputConfig, OutputFormat},
};

pub struct OutputSink {
    out: Box<dyn Write + Send>,
    format: OutputFormat,
    reports: Vec<TargetReport>,
}

impl OutputSink {
    pub fn new(config: &OutputConfig) -> Result<Self, Error> {
        let out: Box<dyn Write + Send> = match &config.path {
            Some(path) => Box::new(
                std::fs::File::create(path)
                    .map_err(|source| Error::Io { action: "create output file", source })?,
            ),
            None => Box::new(std::io::stdout()),
        };
        Ok(Self { out, format: config.format, reports: Vec::new() })
    }

    pub fn emit_target(&mut self, report: TargetReport) -> Result<(), Error> {
        match self.format {
            OutputFormat::Table => emit_table_report(&mut *self.out, &report),
            OutputFormat::Jsonl => {
                let value = report_to_json(&report);
                writeln!(
                    &mut *self.out,
                    "{}",
                    serde_json::to_string(&value).map_err(|source| Error::Json { source })?
                )
                .map_err(|source| Error::Io { action: "write output", source })?;
                self.out.flush().map_err(|source| Error::Io { action: "flush output", source })
            }
            OutputFormat::Json => {
                self.reports.push(report);
                Ok(())
            }
        }
    }

    pub fn finish(&mut self, summary: &CheckSummary) -> Result<(), Error> {
        match self.format {
            OutputFormat::Table => {
                writeln!(
                    &mut *self.out,
                    "summary: total={} passed={} failed={}",
                    summary.total, summary.passed, summary.failed
                )
                .map_err(|source| Error::Io { action: "write output", source })?;
            }
            OutputFormat::Jsonl => {}
            OutputFormat::Json => {
                let value = serde_json::json!({
                    "summary": {
                        "total": summary.total,
                        "passed": summary.passed,
                        "failed": summary.failed,
                    },
                    "reports": self.reports.iter().map(report_to_json).collect::<Vec<_>>(),
                });
                writeln!(
                    &mut *self.out,
                    "{}",
                    serde_json::to_string_pretty(&value)
                        .map_err(|source| Error::Json { source })?
                )
                .map_err(|source| Error::Io { action: "write output", source })?;
            }
        }
        self.out.flush().map_err(|source| Error::Io { action: "flush output", source })
    }
}

fn emit_table_report(out: &mut dyn Write, report: &TargetReport) -> Result<(), Error> {
    let status = if report.passed { "PASS" } else { "FAIL" };
    writeln!(out, "[{status}] {} ({}ms)", report.target, report.duration.as_millis())
        .map_err(|source| Error::Io { action: "write output", source })?;
    for probe in &report.probes {
        let name = probe.probe.name();
        let probe_status = probe.status.to_string();
        let latency = probe.latency.as_millis();
        if let Some(err) = &probe.error {
            writeln!(out, "  - {name}: {probe_status} ({latency}ms) error={err}")
                .map_err(|source| Error::Io { action: "write output", source })?;
        } else {
            let detail = probe.detail.as_ref().map(detail_string);
            match detail {
                Some(detail) if !detail.is_empty() => {
                    writeln!(out, "  - {name}: {probe_status} ({latency}ms) {detail}")
                        .map_err(|source| Error::Io { action: "write output", source })?;
                }
                _ => {
                    writeln!(out, "  - {name}: {probe_status} ({latency}ms)")
                        .map_err(|source| Error::Io { action: "write output", source })?;
                }
            }
        }
    }
    out.flush().map_err(|source| Error::Io { action: "flush output", source })
}

fn report_to_json(report: &TargetReport) -> serde_json::Value {
    serde_json::json!({
        "target": report.target.to_string(),
        "passed": report.passed,
        "duration_ms": report.duration.as_millis(),
        "probes": report.probes.iter().map(|p| {
            serde_json::json!({
                "name": p.probe.name(),
                "status": p.status.to_string(),
                "latency_ms": p.latency.as_millis(),
                "detail": p.detail.as_ref().map(detail_string),
                "error": p.error.as_ref().map(ToString::to_string),
            })
        }).collect::<Vec<_>>(),
    })
}

fn detail_string(detail: &tunelo_checker::ProbeDetail) -> String {
    match detail {
        tunelo_checker::ProbeDetail::TcpThroughProxy { destination } => {
            format!("destination={destination}")
        }
        tunelo_checker::ProbeDetail::Http { method, url, status_code } => {
            format!("method={method} url={url} status_code={status_code}")
        }
    }
}
