#[allow(unused_macros)]
macro_rules! merge_option_field {
    ($config:ident, $opt:ident) => {
        let _ = $opt.take().map(|opt| $config.$opt = opt);
    };
}

macro_rules! impl_config_load {
    ($config:ident) => {
        pub fn load<P: AsRef<std::path::Path>>(path: P) -> Result<$config, crate::error::Error> {
            tunelo_cli::config::load_toml(path).map_err(Into::into)
        }

        #[allow(dead_code)]
        pub fn from_toml(content: &str) -> Result<$config, crate::error::Error> {
            snafu::ResultExt::context(
                toml::from_str(content),
                crate::error::ParseConfigFromTomlSnafu,
            )
        }
    };
}
