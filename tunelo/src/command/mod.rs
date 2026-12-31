pub mod proxy_checker;
pub mod serve;

use std::{future::Future, io::Write, path::PathBuf, pin::Pin, sync::Arc};

use clap::{CommandFactory, Parser, Subcommand};
use clap_complete::Shell;
use snafu::ResultExt;
use tunelo_transport::{Resolver, TrustDnsResolver};

use crate::{
    consts,
    error::{self, Error},
};

#[derive(Debug, Parser)]
#[command(author, version, about, long_about = None)]
pub struct Cli {
    #[arg(long = "config", short = 'c')]
    config_file: Option<PathBuf>,

    #[command(subcommand)]
    commands: Option<Commands>,
}

#[derive(Debug, Subcommand)]
pub enum Commands {
    #[command(about = "Show current version")]
    Version,

    #[command(about = "Show shell completions")]
    Completions { shell: Shell },

    #[command(about = "Run proxy server (SOCKS/HTTP), configurable via config file")]
    Serve {
        #[arg(long = "config", short = 'c')]
        config_file: Option<PathBuf>,
    },

    #[command(about = "Check proxy availability and latency")]
    Check {
        #[arg(long = "config", short = 'c')]
        config_file: Option<PathBuf>,

        #[clap(flatten)]
        options: proxy_checker::Options,
    },
}

impl Default for Cli {
    #[inline]
    fn default() -> Self { Self::parse() }
}

impl Cli {
    pub fn run(self) -> Result<(), Error> {
        match self.commands {
            Some(Commands::Version) => {
                let mut stdout = std::io::stdout();
                stdout
                    .write_all(Self::command().render_long_version().as_bytes())
                    .expect("failed to write to stdout");
                Ok(())
            }
            Some(Commands::Completions { shell }) => {
                let mut app = Self::command();
                let bin_name = app.get_name().to_string();
                clap_complete::generate(shell, &mut app, bin_name, &mut std::io::stdout());
                Ok(())
            }
            Some(Commands::Check { options, config_file }) => {
                execute(move |_resolver| Box::pin(proxy_checker::run(options, config_file)))
            }
            Some(Commands::Serve { config_file }) => {
                execute(move |resolver| Box::pin(serve::run(resolver, config_file)))
            }
            None => execute(move |resolver| Box::pin(serve::run(resolver, self.config_file))),
        }
    }
}

#[inline]
fn execute<F>(f: F) -> Result<(), Error>
where
    F: FnOnce(Arc<dyn Resolver>) -> Pin<Box<dyn Future<Output = Result<(), Error>>>>,
{
    tunelo_cli::logging::init("info");

    tracing::info!("Starting {}", Cli::command().get_long_version().unwrap_or_default());

    let runtime = tunelo_cli::runtime::build(consts::THREAD_NAME)
        .map_err(|source| Error::InitializeTokioRuntime { source })?;

    let resolver = {
        runtime
            .block_on(async move {
                tracing::info!("Initializing domain name resolver");

                match TrustDnsResolver::from_system_conf() {
                    Ok(resolver) => Ok(resolver),
                    Err(err) => {
                        tracing::warn!(
                            "Failed to initialize domain name resolver from system configuration, \
                             try to initialize with fallback option, error: {err}"
                        );
                        TrustDnsResolver::new_default()
                    }
                }
            })
            .context(error::InitializeDomainNameResolverSnafu)?
    };

    runtime.block_on(f(Arc::new(resolver)))
}
