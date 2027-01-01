use std::path::Path;

use tunelo_base::ProxyEndpoint;
use tunelo_checker::ProbeSpec;

use crate::{
    error::Error,
    job::model::{JobFile, ProbeEntry, TargetEntry},
};

impl JobFile {
    /// Loads and parses proxy targets declared in this job.
    ///
    /// # Errors
    ///
    /// Returns an error when a target URI is invalid or a targets file cannot
    /// be read.
    pub fn load_targets(&self) -> Result<Vec<ProxyEndpoint>, Error> {
        let mut out = Vec::new();
        for entry in &self.targets {
            match entry {
                TargetEntry::Uri(uri) => {
                    let endpoint = uri
                        .parse::<ProxyEndpoint>()
                        .map_err(|source| Error::InvalidTarget { value: uri.clone(), source })?;
                    out.push(endpoint);
                }
                TargetEntry::File { file } => {
                    out.extend(load_targets_file(file)?);
                }
            }
        }
        Ok(out)
    }

    /// Converts configured probe entries into runtime probe specs.
    ///
    /// # Errors
    ///
    /// Returns an error when a probe URL is invalid.
    pub fn load_probes(&self) -> Result<Vec<ProbeSpec>, Error> {
        self.probes
            .iter()
            .map(|entry| match entry {
                ProbeEntry::TcpConnect => Ok(ProbeSpec::TcpConnect),
                ProbeEntry::TcpThroughProxy { destination } => {
                    Ok(ProbeSpec::TcpThroughProxy { destination: destination.clone() })
                }
                ProbeEntry::HttpThroughProxy { method, url, expected_status } => {
                    let url = url
                        .parse()
                        .map_err(|source| Error::InvalidUrl { value: url.clone(), source })?;
                    Ok(ProbeSpec::HttpThroughProxy {
                        method: (*method).into(),
                        url,
                        expected_status: *expected_status,
                    })
                }
            })
            .collect()
    }
}

/// Loads proxy targets from a text file (one URI per line, `#` comments
/// allowed).
///
/// # Errors
///
/// Returns an error when the file cannot be read or contains an invalid target.
pub fn load_targets_file(path: &Path) -> Result<Vec<ProxyEndpoint>, Error> {
    let content = std::fs::read_to_string(path)
        .map_err(|source| Error::Io { action: "read targets file", source })?;
    let mut out = Vec::new();
    for line in content.lines() {
        let line = line.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let endpoint = line
            .parse::<ProxyEndpoint>()
            .map_err(|source| Error::InvalidTarget { value: line.to_owned(), source })?;
        out.push(endpoint);
    }
    Ok(out)
}
