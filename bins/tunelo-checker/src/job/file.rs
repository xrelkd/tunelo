use std::path::{Path, PathBuf};

use crate::{
    error::Error,
    job::model::{DEFAULT_JOB_YAML, JobFile},
};

pub fn load_job_file(path: &Path) -> Result<JobFile, Error> {
    let content = std::fs::read_to_string(path)
        .map_err(|source| Error::Io { action: "read job file", source })?;
    serde_yaml::from_str(&content).map_err(|source| Error::JobYaml {
        action: "parse job file",
        path: path.to_path_buf(),
        source,
    })
}

pub fn write_template(path: &Path, force: bool) -> Result<(), Error> {
    if path.exists() && !force {
        return Err(Error::JobAlreadyExists { path: path.to_path_buf() });
    }
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)
            .map_err(|source| Error::Io { action: "create job directory", source })?;
    }
    std::fs::write(path, DEFAULT_JOB_YAML)
        .map_err(|source| Error::Io { action: "write job file", source })
}

pub fn to_yaml(job: &JobFile) -> Result<String, Error> {
    serde_yaml::to_string(job).map_err(|source| Error::JobYamlSerialize { source })
}

pub fn default_job_path() -> PathBuf {
    std::env::var_os("HOME")
        .map_or_else(|| PathBuf::from("."), PathBuf::from)
        .join(".config/tunelo/check-job.yaml")
}
