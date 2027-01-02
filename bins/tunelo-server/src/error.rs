use snafu::Snafu;

#[derive(Debug, Snafu)]
#[snafu(visibility(pub))]
pub enum Error {
    #[snafu(display("{source}"))]
    Config { source: tunelo_cli_common::error::ConfigError },

    #[snafu(display("Could not initialize tokio runtime, error: {source}"))]
    Runtime { source: std::io::Error },

    #[snafu(display("Could not {action}, error: {source}"))]
    Io { action: &'static str, source: std::io::Error },

    #[snafu(display("Invalid config: {reason}"))]
    InvalidConfig { reason: String },

    #[snafu(display("Server engine error: {source}"))]
    Engine { source: tunelo_server::engine::EngineError },

    #[snafu(display("Server error: {message}"))]
    Server { message: String },
}
