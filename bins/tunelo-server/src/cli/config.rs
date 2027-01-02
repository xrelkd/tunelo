use std::{io::Write, path::Path};

use tunelo_cli_common::config as common_config;

use crate::{
    cli::{Cli, ConfigCommand},
    config as app_config,
    config::Config,
    error::Error,
};

pub fn handle(command: ConfigCommand, explicit: Option<&Path>, cli: &Cli) -> Result<(), Error> {
    let path = app_config::resolve_config_path(explicit);
    match command {
        ConfigCommand::Default => {
            std::io::stdout()
                .write_all(app_config::DEFAULT_SERVER_YAML)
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
            let mut cfg = load_or_default(&path, explicit.is_some())?;
            cli.apply_log_overrides(&mut cfg);
            let y = common_config::to_yaml(&cfg).map_err(|source| Error::Config { source })?;
            print!("{y}");
        }
        ConfigCommand::Check => {
            let mut cfg = load(&path)?;
            cli.apply_log_overrides(&mut cfg);
            cfg.validate().map_err(|reason| Error::InvalidConfig { reason })?;
            println!("OK: {}", path.display());
        }
        ConfigCommand::Init { force } => {
            common_config::init_config_file(&path, app_config::DEFAULT_SERVER_YAML, force)
                .map_err(|source| Error::Config { source })?;
            println!("Wrote default server config to {}", path.display());
        }
    }
    Ok(())
}

#[inline]
pub fn load(path: &Path) -> Result<Config, Error> {
    Config::load(path).map_err(|source| Error::Config { source })
}

#[inline]
pub fn load_or_default(path: &Path, explicit: bool) -> Result<Config, Error> {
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
