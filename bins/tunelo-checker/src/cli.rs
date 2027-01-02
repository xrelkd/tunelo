use std::{io::Write, path::PathBuf};

use clap::{CommandFactory, Parser, Subcommand, ValueEnum};

use crate::{error::Error, job, run};

#[derive(Clone, Copy, Debug, Default, ValueEnum)]
pub enum OutputFormatArg {
    #[default]
    Table,
    Json,
    Jsonl,
}

#[derive(Debug, Parser)]
#[command(name = "tunelo-checker", author, version, about = "Proxy checking tool")]
pub struct Cli {
    /// Proxy targets (e.g. `socks5://127.0.0.1:1080`)
    #[arg(value_name = "TARGETS")]
    pub targets: Vec<String>,

    /// Load targets from file (one URI per line; # comments allowed).
    /// Repeatable.
    #[arg(long = "targets-file")]
    pub targets_files: Vec<PathBuf>,

    /// Optional job YAML file. CLI flags override job options/output.
    #[arg(long, short = 'j')]
    pub job: Option<PathBuf>,

    /// Add TCP connect probe (default when no probe flags are provided)
    #[arg(long)]
    pub tcp_connect: bool,

    /// Add TCP-through-proxy probe to destination (host:port)
    #[arg(long = "tcp-dest")]
    pub tcp_dests: Vec<String>,

    /// Add HTTP-through-proxy probe URL
    #[arg(long = "http-url")]
    pub http_urls: Vec<String>,

    /// HTTP method for --http-url probes
    #[arg(long, default_value = "GET")]
    pub http_method: String,

    /// Expected HTTP status for --http-url probes
    #[arg(long, default_value_t = 200)]
    pub expect_status: u16,

    /// Max concurrent target checks
    #[arg(long)]
    pub concurrency: Option<usize>,

    /// Per-probe timeout in milliseconds
    #[arg(long)]
    pub timeout_ms: Option<u64>,

    /// Retry count per probe (0 = no retry)
    #[arg(long)]
    pub retries: Option<u32>,

    /// Backoff between retries in milliseconds
    #[arg(long)]
    pub backoff_ms: Option<u64>,

    /// Output format
    #[arg(long, value_enum)]
    pub format: Option<OutputFormatArg>,

    /// Write output to file instead of stdout
    #[arg(long, short = 'o')]
    pub output: Option<PathBuf>,

    /// Exit with status 1 when any target fails (default: true)
    #[arg(long, default_value_t = true, action = clap::ArgAction::Set)]
    pub fail_on_error: bool,

    #[command(subcommand)]
    pub command: Option<Commands>,
}

#[derive(Debug, Subcommand)]
pub enum Commands {
    /// Manage job files
    Job {
        #[command(subcommand)]
        command: JobCommand,
    },
    /// Print version
    Version,
    /// Generate shell completions
    Completions { shell: clap_complete::Shell },
}

#[derive(Debug, Subcommand)]
pub enum JobCommand {
    /// Print built-in job template
    Template,
    /// Write default job file
    Init {
        #[arg(long, short = 'j')]
        job: Option<PathBuf>,
        #[arg(long)]
        force: bool,
    },
    /// Validate a job file
    Validate {
        #[arg(long, short = 'j')]
        job: Option<PathBuf>,
    },
    /// Print a job file (normalized YAML)
    Show {
        #[arg(long, short = 'j')]
        job: Option<PathBuf>,
    },
}

impl Cli {
    pub fn execute(self) -> Result<i32, Error> {
        match self.command {
            Some(Commands::Version) => {
                std::io::stdout()
                    .write_all(Self::command().render_long_version().as_bytes())
                    .expect("write stdout");
                Ok(0)
            }
            Some(Commands::Completions { shell }) => {
                let mut cmd = Self::command();
                let name = cmd.get_name().to_string();
                clap_complete::generate(shell, &mut cmd, name, &mut std::io::stdout());
                Ok(0)
            }
            Some(Commands::Job { command }) => {
                job::handle_command(command)?;
                Ok(0)
            }
            None => run::execute(&self),
        }
    }
}
