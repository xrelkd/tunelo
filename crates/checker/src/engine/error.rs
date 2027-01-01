use snafu::Snafu;

#[derive(Debug, Snafu)]
#[snafu(visibility(pub))]
pub enum CheckerError {
    #[snafu(display("No targets provided"))]
    NoTargets,

    #[snafu(display("No probes provided"))]
    NoProbes,

    #[snafu(display("Invalid target URI `{uri}`: {source}"))]
    InvalidTargetUri { uri: String, source: tunelo_base::common::ProxyHostError },

    #[snafu(display("Could not read targets file {}: {source}", path.display()))]
    ReadTargetsFile { path: std::path::PathBuf, source: std::io::Error },

    #[snafu(display("Could not parse target line `{line}`: {source}"))]
    ParseTargetLine { line: String, source: tunelo_base::common::ProxyHostError },

    #[snafu(display("Invalid probe URL `{url}`: {source}"))]
    InvalidProbeUrl { url: String, source: url::ParseError },

    #[snafu(display("Checker engine already stopped"))]
    Stopped,
}
