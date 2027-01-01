mod config;
mod error;

use std::{
    io::Write,
    path::{Path, PathBuf},
};

use clap::{CommandFactory, Parser, Subcommand};
use tunelo_cli_common::config as common_config;
use tunelo_server::config as domain;

use crate::{config::Config, error::Error};

#[derive(Debug, Parser)]
#[command(name = "tunelo-server", author, version, about = "Tunelo proxy server")]
struct Cli {
    #[arg(long, short = 'c', global = true, env = "TUNELO_SERVER_CONFIG")]
    config: Option<PathBuf>,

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
enum ConfigCommand {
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

fn main() {
    if let Err(err) = run() {
        eprintln!("Error: {err}");
        std::process::exit(1);
    }
}

fn run() -> Result<(), Error> {
    let cli = Cli::parse();
    let cmd = cli.command.unwrap_or_else(|| Commands::Serve { config: cli.config.clone() });
    match cmd {
        Commands::Version => {
            std::io::stdout()
                .write_all(Cli::command().render_long_version().as_bytes())
                .expect("stdout");
            Ok(())
        }
        Commands::Completions { shell } => {
            let mut app = Cli::command();
            let name = app.get_name().to_string();
            clap_complete::generate(shell, &mut app, name, &mut std::io::stdout());
            Ok(())
        }
        Commands::Config { command } => handle_config(command, cli.config.as_deref()),
        Commands::Serve { config } => {
            let explicit = config.as_deref().or(cli.config.as_deref());
            let path = config::resolve_config_path(explicit);
            let cfg = load_config_or_default(&path, explicit.is_some())?;
            cfg.log.init();
            let rt = tokio::runtime::Builder::new_multi_thread()
                .thread_name("tunelo-server")
                .enable_all()
                .build()
                .map_err(|source| Error::Runtime { source })?;
            let domain_cfg =
                cfg.try_into_domain().map_err(|reason| Error::InvalidConfig { reason })?;
            rt.block_on(run_server(domain_cfg))
        }
    }
}

fn handle_config(command: ConfigCommand, explicit: Option<&Path>) -> Result<(), Error> {
    let path = config::resolve_config_path(explicit);
    match command {
        ConfigCommand::Default => {
            std::io::stdout()
                .write_all(config::DEFAULT_SERVER_YAML)
                .map_err(|source| Error::Io { action: "write stdout", source })?;
        }
        ConfigCommand::Path => {
            println!("{}", path.display());
        }
        ConfigCommand::Cat => {
            let content = std::fs::read_to_string(&path)
                .map_err(|source| Error::Io { action: "read config", source })?;
            print!("{content}");
            if !content.ends_with('\n') {
                println!();
            }
        }
        ConfigCommand::Show => {
            let cfg = load_config_or_default(&path, explicit.is_some())?;
            let y = common_config::to_yaml(&cfg).map_err(|source| Error::Config { source })?;
            print!("{y}");
        }
        ConfigCommand::Check => {
            let cfg = load_config(&path)?;
            cfg.validate().map_err(|reason| Error::InvalidConfig { reason })?;
            println!("OK: {}", path.display());
        }
        ConfigCommand::Init { force } => {
            common_config::init_config_file(&path, config::DEFAULT_SERVER_YAML, force)
                .map_err(|source| Error::Config { source })?;
            println!("Wrote default server config to {}", path.display());
        }
    }
    Ok(())
}

fn load_config(path: &Path) -> Result<Config, Error> {
    Config::load(path).map_err(|source| Error::Config { source })
}

fn load_config_or_default(path: &Path, explicit: bool) -> Result<Config, Error> {
    match Config::load(path) {
        Ok(cfg) => Ok(cfg),
        Err(source) if !explicit && source.is_not_found() => {
            eprintln!(
                "Warning: config file {} not found, using built-in defaults. Run `tunelo-server \
                 config init` to create one.",
                path.display()
            );
            Ok(Config::default())
        }
        Err(source) => Err(Error::Config { source }),
    }
}

async fn run_server(cfg: domain::ServerConfig) -> Result<(), Error> {
    tracing::info!("Starting tunelo-server");

    let server = tunelo_server::engine::ServerBuilder::new(cfg)
        .build()
        .map_err(|source| Error::Engine { source })?;
    let handle = server.handle().clone();
    let run = server.run();
    tokio::pin!(run);

    tokio::select! {
        res = &mut run => {
            res.map_err(|source| Error::Engine { source })?;
        }
        () = wait_for_signal() => {
            handle.shutdown();
            run.await.map_err(|source| Error::Engine { source })?;
        }
    }

    Ok(())
}

async fn wait_for_signal() {
    use tokio::signal::unix::{SignalKind, signal};

    let mut sigterm = match signal(SignalKind::terminate()) {
        Ok(s) => s,
        Err(err) => {
            tracing::error!("Failed to install SIGTERM handler: {err}");
            return;
        }
    };
    let mut sigint = match signal(SignalKind::interrupt()) {
        Ok(s) => s,
        Err(err) => {
            tracing::error!("Failed to install SIGINT handler: {err}");
            return;
        }
    };

    tokio::select! {
        _ = sigterm.recv() => tracing::info!("SIGTERM received, requesting graceful shutdown"),
        _ = sigint.recv() => tracing::info!("SIGINT received, requesting graceful shutdown"),
    }
}
