mod config;
mod run;

use std::{io::Write, path::PathBuf};

use clap::{CommandFactory, Parser, Subcommand};

use crate::{config::Config, error::Error};

#[derive(Debug, Parser)]
#[command(name = "tunelo-server", author, version, about = "Tunelo proxy server")]
pub struct Cli {
    #[arg(long, short = 'c', global = true, env = "TUNELO_SERVER_CONFIG")]
    config: Option<PathBuf>,

    /// Override log level/filter.
    #[arg(
        long,
        global = true,
        env = "TUNELO_SERVER_LOG_LEVEL",
        help = "Override log level/filter (e.g. \"info\", \"debug\", \"tunelo_server=debug\")"
    )]
    log_level: Option<String>,

    /// Override log file path (append mode)
    #[arg(long, global = true, env = "TUNELO_SERVER_LOG_FILE")]
    log_file: Option<PathBuf>,

    /// Override journald log output (true/false)
    #[arg(long, global = true, env = "TUNELO_SERVER_LOG_JOURNALD", action = clap::ArgAction::Set)]
    log_journald: Option<bool>,

    /// Override stdout log output (true/false)
    #[arg(long, global = true, env = "TUNELO_SERVER_LOG_STDOUT", action = clap::ArgAction::Set)]
    log_stdout: Option<bool>,

    /// Override stderr log output (true/false)
    #[arg(long, global = true, env = "TUNELO_SERVER_LOG_STDERR", action = clap::ArgAction::Set)]
    log_stderr: Option<bool>,

    #[command(subcommand)]
    command: Option<Commands>,
}

#[derive(Debug, Subcommand)]
enum Commands {
    /// Run server
    Serve {
        #[arg(long, short = 'c', env = "TUNELO_SERVER_CONFIG")]
        config: Option<PathBuf>,
    },
    /// Manage server config
    Config {
        #[command(subcommand)]
        command: ConfigCommand,
    },
    /// Print version
    Version,
    /// Generate shell completions
    Completions { shell: clap_complete::Shell },
}

#[derive(Debug, Clone, Copy, Subcommand)]
pub enum ConfigCommand {
    /// Print effective config (merged defaults + file)
    Show,
    /// Print raw config file contents
    Cat,
    /// Print built-in default config template
    Default,
    /// Print resolved config path
    Path,
    /// Validate config file
    Check,
    /// Write default config file
    Init {
        #[arg(long)]
        force: bool,
    },
}

impl Cli {
    pub fn apply_log_overrides(&self, cfg: &mut Config) {
        if let Some(level) = &self.log_level {
            cfg.log.level.clone_from(level);
        }
        if let Some(path) = &self.log_file {
            cfg.log.file_path = Some(path.clone());
        }
        if let Some(v) = self.log_journald {
            cfg.log.emit_journald = v;
        }
        if let Some(v) = self.log_stdout {
            cfg.log.emit_stdout = v;
        }
        if let Some(v) = self.log_stderr {
            cfg.log.emit_stderr = v;
        }
    }
}

pub fn run() -> Result<(), Error> {
    let mut cli = Cli::parse();
    let cmd = cli.command.take().unwrap_or_else(|| Commands::Serve { config: cli.config.clone() });
    match cmd {
        Commands::Version => {
            std::io::stdout()
                .write_all(Cli::command().render_long_version().as_bytes())
                .map_err(|source| Error::Io { action: "write stdout", source })?;
            Ok(())
        }
        Commands::Completions { shell } => {
            let mut app = Cli::command();
            let name = app.get_name().to_string();
            clap_complete::generate(shell, &mut app, name, &mut std::io::stdout());
            Ok(())
        }
        Commands::Config { command } => config::handle(command, cli.config.as_deref(), &cli),
        Commands::Serve { config } => run::serve(config.as_deref(), &cli),
    }
}

#[cfg(test)]
mod tests {
    use std::path::Path;

    use clap::Parser;

    use super::{Cli, Config};

    #[test]
    fn log_overrides_apply_to_config() {
        let cli = Cli::try_parse_from([
            "tunelo-server",
            "--log-level",
            "debug",
            "--log-file",
            "/tmp/tunelo.log",
            "--log-journald=false",
            "--log-stdout=true",
            "--log-stderr=true",
            "serve",
        ])
        .expect("cli args should parse");

        let mut cfg = Config::default();
        cli.apply_log_overrides(&mut cfg);

        assert_eq!(cfg.log.level, "debug");
        assert_eq!(cfg.log.file_path.as_deref(), Some(Path::new("/tmp/tunelo.log")));
        assert!(!cfg.log.emit_journald);
        assert!(cfg.log.emit_stdout);
        assert!(cfg.log.emit_stderr);
    }
}
