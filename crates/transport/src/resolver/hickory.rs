use futures::FutureExt;
use hickory_resolver::{
    TokioAsyncResolver,
    config::{ResolverConfig, ResolverOpts},
};
use snafu::ResultExt;

use crate::{
    Error, error,
    resolver::{Resolve, Resolver},
};

#[derive(Clone)]
pub struct HickoryResolver {
    resolver: TokioAsyncResolver,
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
        let resolver = TokioAsyncResolver::tokio(resolver_config, resolver_opts);
        Ok(Self { resolver })
    }

    /// Creates a new `HickoryResolver` with default configuration.
    ///
    /// # Errors
    ///
    /// Returns an error if the resolver cannot be initialized.
    pub fn new_default() -> Result<Self, Error> {
        Self::new(ResolverConfig::default(), ResolverOpts::default())
    }

    /// Creates a new `HickoryResolver` from system configuration.
    ///
    /// # Errors
    ///
    /// Returns an error if the resolver cannot be initialized from system
    /// config.
    pub fn from_system_conf() -> Result<Self, Error> {
        TokioAsyncResolver::tokio_from_system_conf()
            .map(|resolver| Self { resolver })
            .context(error::InitializeHickoryResolverSnafu)
    }
}

impl Resolver for HickoryResolver {
    fn resolve(&self, host: &str) -> Resolve {
        let host = host.to_owned();
        let resolver = self.resolver.clone();

        async move {
            let response =
                resolver.lookup_ip(host).await.context(error::LookupHickoryResolverSnafu)?;

            Ok(response.iter().collect())
        }
        .boxed()
    }
}
