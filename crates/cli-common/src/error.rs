use std::path::PathBuf;

use snafu::Snafu;

#[derive(Debug, Snafu)]
#[snafu(visibility(pub))]
pub enum ConfigError {
    #[snafu(display("Could not read configuration file {}, error: {source}", file_path.display()))]
    ReadFile { file_path: PathBuf, source: std::io::Error },

    #[snafu(display("Could not parse YAML configuration file {}, error: {source}", file_path.display()))]
    ParseYaml { file_path: PathBuf, source: serde_yaml::Error },

    #[snafu(display("Could not serialize YAML configuration, error: {source}"))]
    SerializeYaml { source: serde_yaml::Error },

    #[snafu(display("Configuration file {} already exists", file_path.display()))]
    AlreadyExists { file_path: PathBuf },

    #[snafu(display("Could not write configuration file {}, error: {source}", file_path.display()))]
    WriteFile { file_path: PathBuf, source: std::io::Error },

    #[snafu(display("Could not create config directory {}, error: {source}", dir.display()))]
    CreateDirectory { dir: PathBuf, source: std::io::Error },
}

impl ConfigError {
    #[must_use]
    pub fn is_not_found(&self) -> bool {
        matches!(self, Self::ReadFile { source, .. } if source.kind() == std::io::ErrorKind::NotFound)
    }
}
