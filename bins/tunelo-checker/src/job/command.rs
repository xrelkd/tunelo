use crate::{
    cli::JobCommand,
    error::Error,
    job::{
        file::{default_job_path, load_job_file, to_yaml, write_template},
        model::DEFAULT_JOB_YAML,
    },
};

/// Handles `tunelo-checker job ...` subcommands.
///
/// # Errors
///
/// Returns an error when reading/writing/validating job files fails.
pub fn handle_command(command: JobCommand) -> Result<(), Error> {
    match command {
        JobCommand::Template => {
            std::io::Write::write_all(&mut std::io::stdout(), DEFAULT_JOB_YAML)
                .map_err(|source| Error::Io { action: "write stdout", source })?;
        }
        JobCommand::Init { job, force } => {
            let path = job.unwrap_or_else(default_job_path);
            write_template(&path, force)?;
            println!("Wrote job template to {}", path.display());
        }
        JobCommand::Validate { job } => {
            let path = job.unwrap_or_else(default_job_path);
            let _job = load_job_file(&path)?;
            println!("OK: {}", path.display());
        }
        JobCommand::Show { job } => {
            let path = job.unwrap_or_else(default_job_path);
            let job = load_job_file(&path)?;
            let yaml = to_yaml(&job)?;
            print!("{yaml}");
        }
    }
    Ok(())
}
