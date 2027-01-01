mod config;
mod error;
mod runner;

use std::{io::Write, path::PathBuf};

use clap::{CommandFactory, Parser, Subcommand};
use tunelo_cli_common::{config as cfg, logging};

use crate::error::Error;

#[derive(Debug, Parser)]
#[command(name = "tunelo-checker", author, version, about = "Tunelo proxy checker")]
struct Cli {
    #[arg(long, short = 't', global = true, env = "TUNELO_CHECKER_TASK")]
    task: Option<PathBuf>,

    #[command(subcommand)]
    command: Option<Commands>,
}

#[derive(Debug, Subcommand)]
enum Commands {
    /// Run checker with a task config
    Run {
        #[arg(long, short = 't', env = "TUNELO_CHECKER_TASK")]
        task: Option<PathBuf>,
        #[arg(long)]
        max_concurrency: Option<usize>,
        #[arg(long)]
        output: Option<PathBuf>,
    },
    /// Manage task config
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
enum ConfigCommand {
    /// Print effective config (merged defaults + file)
    Show,
    /// Print raw config file contents
    Cat,
    /// Print built-in default task template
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

fn main() {
    if let Err(err) = run() {
        eprintln!("Error: {err}");
        std::process::exit(1);
    }
}

fn run() -> Result<(), Error> {
    let cli = Cli::parse();
    match cli.command.unwrap_or_else(|| Commands::Run {
        task: cli.task.clone(),
        max_concurrency: None,
        output: None,
    }) {
        Commands::Version => {
            std::io::stdout()
                .write_all(Cli::command().render_long_version().as_bytes())
                .expect("write stdout");
            Ok(())
        }
        Commands::Completions { shell } => {
            let mut cmd = Cli::command();
            let name = cmd.get_name().to_string();
            clap_complete::generate(shell, &mut cmd, name, &mut std::io::stdout());
            Ok(())
        }
        Commands::Config { command } => handle_config(command, cli.task.as_deref()),
        Commands::Run { task, max_concurrency, output } => {
            let task_path = resolve_task_path(task.as_deref());
            let mut task_cfg = load_task(&task_path)?;
            if let Some(v) = max_concurrency {
                task_cfg.execution.max_concurrency = v;
            }
            if let Some(path) = output {
                task_cfg.output.path = Some(path);
            }
            logging::init("info");
            let rt = tokio::runtime::Builder::new_multi_thread()
                .thread_name("tunelo-checker")
                .enable_all()
                .build()
                .map_err(|source| Error::Runtime { source })?;
            let domain_cfg: tunelo_checker::config::CheckTaskConfig = task_cfg.into();
            rt.block_on(async move { runner::run_task(domain_cfg).await })
        }
    }
}

fn handle_config(command: ConfigCommand, task: Option<&std::path::Path>) -> Result<(), Error> {
    let path = resolve_task_path(task);
    match command {
        ConfigCommand::Default => {
            std::io::stdout()
                .write_all(config::DEFAULT_TASK_YAML)
                .map_err(|source| Error::Io { action: "write stdout", source })?;
        }
        ConfigCommand::Path => {
            println!("{}", path.display());
        }
        ConfigCommand::Cat => {
            let content = std::fs::read_to_string(&path)
                .map_err(|source| Error::Io { action: "read task config", source })?;
            print!("{content}");
            if !content.ends_with('\n') {
                println!();
            }
        }
        ConfigCommand::Show => {
            let cfg = load_task(&path)?;
            let yaml = cfg::to_yaml(&cfg).map_err(|source| Error::Config { source })?;
            print!("{yaml}");
        }
        ConfigCommand::Check => {
            let _cfg = load_task(&path)?;
            println!("OK: {}", path.display());
        }
        ConfigCommand::Init { force } => {
            cfg::init_config_file(&path, config::DEFAULT_TASK_YAML, force)
                .map_err(|source| Error::Config { source })?;
            println!("Wrote default task config to {}", path.display());
        }
    }
    Ok(())
}

fn load_task(path: &std::path::Path) -> Result<config::CheckTaskConfig, Error> {
    cfg::load_yaml(path).map_err(|source| Error::Config { source })
}

fn resolve_task_path(task: Option<&std::path::Path>) -> PathBuf {
    if let Some(p) = task {
        return p.to_path_buf();
    }
    if let Some(p) = std::env::var_os("TUNELO_CHECKER_TASK") {
        return PathBuf::from(p);
    }
    tunelo_cli_common::config::home_dir()
        .unwrap_or_else(|| PathBuf::from("."))
        .join(".config/tunelo/check-task.yaml")
}
