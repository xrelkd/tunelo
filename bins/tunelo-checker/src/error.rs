use std::path::PathBuf;

use snafu::Snafu;

#[derive(Debug, Snafu)]
#[snafu(visibility(pub))]
pub enum Error {
    #[snafu(display("Could not initialize tokio runtime, error: {source}"))]
    Runtime { source: std::io::Error },

    #[snafu(display("Could not {action}, error: {source}"))]
    Io { action: &'static str, source: std::io::Error },

    #[snafu(display("{source}"))]
    Checker { source: tunelo_checker::CheckError },

    #[snafu(display("JSON serialization error: {source}"))]
    Json { source: serde_json::Error },

    #[snafu(display("Could not {action} '{}': {source}", path.display()))]
    JobYaml { action: &'static str, path: PathBuf, source: serde_yaml::Error },

    #[snafu(display("Could not serialize job YAML: {source}"))]
    JobYamlSerialize { source: serde_yaml::Error },

    #[snafu(display("Job file already exists: {}", path.display()))]
    JobAlreadyExists { path: PathBuf },

    #[snafu(display("Invalid proxy target \"{value}\": {source}"))]
    InvalidTarget { value: String, source: tunelo_base::ProxyEndpointError },

    #[snafu(display("Invalid destination \"{value}\": {source}"))]
    InvalidDestination { value: String, source: tunelo_base::HostAddressError },

    #[snafu(display("Invalid URL \"{value}\": {source}"))]
    InvalidUrl { value: String, source: url::ParseError },

    #[snafu(display("Invalid HTTP method \"{value}\" (expected GET, HEAD, or DELETE)"))]
    InvalidHttpMethod { value: String },

    #[snafu(display("No targets provided. Pass target URIs, --targets-file, or --job"))]
    NoTargets,

    #[snafu(display(
        "No probes selected. Use --tcp-connect, --tcp-dest, or --http-url, or define probes in \
         --job"
    ))]
    NoProbes,
}
