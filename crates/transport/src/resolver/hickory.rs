use futures::FutureExt;
use hickory_resolver::{
    TokioResolver,
    config::{GOOGLE, ResolverConfig, ResolverOpts},
    net::runtime::TokioRuntimeProvider,
};
use snafu::ResultExt;

use crate::{
    Error, error,
    resolver::{Resolve, Resolver},
};

#[derive(Clone)]
pub struct HickoryResolver {
    resolver: TokioResolver,
}

impl HickoryResolver {
    /// Creates a new `HickoryResolver` with custom configuration.
    ///
    /// # Errors
    ///
    /// Returns an error if the resolver cannot be initialized.
    pub fn new(
        resolver_config: ResolverConfig,
        resolver_opts: ResolverOpts,
    ) -> Result<Self, Error> {
        let mut builder =
            TokioResolver::builder_with_config(resolver_config, TokioRuntimeProvider::default());
        *builder.options_mut() = resolver_opts;
        let resolver =
            builder.build().map_err(Box::new).context(error::InitializeHickoryResolverSnafu)?;
        Ok(Self { resolver })
    }

    /// Creates a new `HickoryResolver` with default configuration.
    ///
    /// # Errors
    ///
    /// Returns an error if the resolver cannot be initialized.
    pub fn new_default() -> Result<Self, Error> {
        let resolver = TokioResolver::builder_with_config(
            ResolverConfig::udp_and_tcp(&GOOGLE),
            TokioRuntimeProvider::default(),
        )
        .build()
        .map_err(Box::new)
        .context(error::InitializeHickoryResolverSnafu)?;
        Ok(Self { resolver })
    }

    /// Creates a new `HickoryResolver` from system configuration.
    ///
    /// # Errors
    ///
    /// Returns an error if the resolver cannot be initialized from system
    /// config.
    pub fn from_system_conf() -> Result<Self, Error> {
        let resolver = TokioResolver::builder_tokio()
            .map_err(Box::new)
            .context(error::InitializeHickoryResolverSnafu)?
            .build()
            .map_err(Box::new)
            .context(error::InitializeHickoryResolverSnafu)?;
        Ok(Self { resolver })
    }
}

impl Resolver for HickoryResolver {
    fn resolve(&self, host: &str) -> Resolve {
        let host = host.to_owned();
        let resolver = self.resolver.clone();

        async move {
            let response = resolver
                .lookup_ip(host)
                .await
                .map_err(Box::new)
                .context(error::LookupHickoryResolverSnafu)?;

            Ok(response.iter().collect())
        }
        .boxed()
    }
}
