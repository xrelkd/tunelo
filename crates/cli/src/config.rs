use std::path::Path;

use serde::de::DeserializeOwned;
use snafu::ResultExt;

use crate::error::{self, ConfigError};

/// Loads and parses a TOML config file.
///
/// # Errors
///
/// Returns an error if the file cannot be read or parsed.
pub fn load_toml<T, P>(path: P) -> Result<T, ConfigError>
where
    T: DeserializeOwned,
    P: AsRef<Path>,
{
    let path = path.as_ref();
    let content = std::fs::read_to_string(path)
        .context(error::ReadFileSnafu { file_path: path.to_path_buf() })?;
    parse_toml(&content, path)
}

/// Parses TOML content with the source path attached to parse errors.
///
/// # Errors
///
/// Returns an error if TOML parsing fails.
pub fn parse_toml<T, P>(content: &str, path: P) -> Result<T, ConfigError>
where
    T: DeserializeOwned,
    P: AsRef<Path>,
{
    toml::from_str(content)
        .context(error::ParseTomlSnafu { file_path: path.as_ref().to_path_buf() })
}
