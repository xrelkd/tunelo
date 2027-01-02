use std::path::{Path, PathBuf};

use serde::{Serialize, de::DeserializeOwned};
use snafu::ResultExt;

use crate::error::{self, ConfigError};

/// Loads and parses a YAML config file.
///
/// # Errors
///
/// Returns an error if the file cannot be read or parsed.
pub fn load_yaml<T, P>(path: P) -> Result<T, ConfigError>
where
    T: DeserializeOwned,
    P: AsRef<Path>,
{
    let path = path.as_ref();
    let content = std::fs::read_to_string(path)
        .context(error::ReadFileSnafu { file_path: path.to_path_buf() })?;
    parse_yaml(&content, path)
}

/// Parses YAML content with source path attached to parse errors.
///
/// # Errors
///
/// Returns an error if YAML parsing fails.
pub fn parse_yaml<T, P>(content: &str, path: P) -> Result<T, ConfigError>
where
    T: DeserializeOwned,
    P: AsRef<Path>,
{
    serde_yaml::from_str(content)
        .context(error::ParseYamlSnafu { file_path: path.as_ref().to_path_buf() })
}

/// Serializes a config value to YAML.
///
/// # Errors
///
/// Returns an error if serialization fails.
pub fn to_yaml<T>(value: &T) -> Result<String, ConfigError>
where
    T: Serialize,
{
    serde_yaml::to_string(value).context(error::SerializeYamlSnafu)
}

/// Writes a config template to `path`.
///
/// Returns `AlreadyExists` when the file exists and `force` is false.
///
/// # Errors
///
/// Returns an error if the file exists (and `force` is false) or cannot be
/// written.
pub fn init_config_file(path: &Path, template: &[u8], force: bool) -> Result<(), ConfigError> {
    if path.exists() && !force {
        return Err(ConfigError::AlreadyExists { file_path: path.to_path_buf() });
    }
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)
            .context(error::CreateDirectorySnafu { dir: parent.to_path_buf() })?;
    }
    std::fs::write(path, template).context(error::WriteFileSnafu { file_path: path.to_path_buf() })
}

/// Returns the first existing path from candidates.
#[must_use]
pub fn first_existing(candidates: &[PathBuf]) -> Option<PathBuf> {
    candidates.iter().find(|p| p.exists()).cloned()
}

/// Expands a leading `~` using `$HOME`.
#[must_use]
pub fn expand_tilde(path: &str) -> PathBuf {
    if path == "~"
        && let Some(home) = std::env::var_os("HOME")
    {
        return PathBuf::from(home);
    }
    if let Some(rest) = path.strip_prefix("~/")
        && let Some(home) = std::env::var_os("HOME")
    {
        return PathBuf::from(home).join(rest);
    }
    PathBuf::from(path)
}

#[must_use]
pub fn home_dir() -> Option<PathBuf> { std::env::var_os("HOME").map(PathBuf::from) }
