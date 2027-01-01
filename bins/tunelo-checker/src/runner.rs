use tunelo_checker::{
    CheckEvent, CheckSummary, CheckerBuilder, TaskReport,
    config::{CheckTaskConfig, OutputFormat},
};

use crate::error::Error;

pub async fn run_task(task: CheckTaskConfig) -> Result<(), Error> {
    let mut running =
        CheckerBuilder::new(task.clone()).start().map_err(|source| Error::Checker { source })?;

    let mut reports: Vec<TaskReport> = Vec::new();
    while let Some(event) = running.events().recv().await {
        if let CheckEvent::TargetCompleted { report, .. } = event {
            reports.push(report);
        }
    }

    let summary = running.wait().await.map_err(|source| Error::Checker { source })?;
    emit_reports(&task, &reports, &summary)
}

fn emit_reports(
    task: &CheckTaskConfig,
    reports: &[TaskReport],
    summary: &CheckSummary,
) -> Result<(), Error> {
    match task.output.format {
        OutputFormat::Table => emit_table(task, reports),
        OutputFormat::Jsonl => emit_jsonl(task, reports),
        OutputFormat::SummaryJson => emit_summary_json(task, summary),
    }
}

fn emit_table(task: &CheckTaskConfig, reports: &[TaskReport]) -> Result<(), Error> {
    let mut out: Box<dyn std::io::Write> = match &task.output.path {
        Some(path) => Box::new(
            std::fs::File::create(path)
                .map_err(|source| Error::Io { action: "create output file", source })?,
        ),
        None => Box::new(std::io::stdout()),
    };

    for r in reports {
        if !task.output.include_failures && !r.is_proxy_server_alive() {
            continue;
        }
        writeln!(out, "proxy={} alive={}", r.proxy_server, r.is_proxy_server_alive())
            .map_err(|source| Error::Io { action: "write output", source })?;
    }
    Ok(())
}

fn emit_jsonl(task: &CheckTaskConfig, reports: &[TaskReport]) -> Result<(), Error> {
    let mut out: Box<dyn std::io::Write> = match &task.output.path {
        Some(path) => Box::new(
            std::fs::File::create(path)
                .map_err(|source| Error::Io { action: "create output file", source })?,
        ),
        None => Box::new(std::io::stdout()),
    };
    for r in reports {
        if !task.output.include_failures && !r.is_proxy_server_alive() {
            continue;
        }
        let line = serde_json::json!({
            "proxy": r.proxy_server.to_string(),
            "alive": r.is_proxy_server_alive(),
        });
        writeln!(out, "{}", serde_json::to_string(&line).map_err(|source| Error::Json { source })?)
            .map_err(|source| Error::Io { action: "write output", source })?;
    }
    Ok(())
}

fn emit_summary_json(task: &CheckTaskConfig, summary: &CheckSummary) -> Result<(), Error> {
    let mut out: Box<dyn std::io::Write> = match &task.output.path {
        Some(path) => Box::new(
            std::fs::File::create(path)
                .map_err(|source| Error::Io { action: "create output file", source })?,
        ),
        None => Box::new(std::io::stdout()),
    };
    let value = serde_json::json!({
        "total": summary.total,
        "alive": summary.alive,
        "dead": summary.dead,
    });
    writeln!(
        out,
        "{}",
        serde_json::to_string_pretty(&value).map_err(|source| Error::Json { source })?
    )
    .map_err(|source| Error::Io { action: "write output", source })?;
    Ok(())
}
