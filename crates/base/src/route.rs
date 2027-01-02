use std::fmt;

use serde::{Deserialize, Serialize};
use snafu::Snafu;

use crate::ProxyEndpoint;

/// A proxy route describing how to reach a target through one or more proxies.
#[derive(Clone, Debug, Eq, Hash, PartialEq, Serialize, Deserialize)]
#[serde(try_from = "Vec<ProxyEndpoint>", into = "Vec<ProxyEndpoint>")]
pub struct Route {
    hops: Vec<ProxyEndpoint>,
}

#[derive(Debug, Snafu)]
pub enum RouteError {
    #[snafu(display("Proxy route must contain at least one endpoint"))]
    Empty,
}

impl Route {
    /// Creates a route with a single proxy endpoint.
    #[must_use]
    pub fn single(endpoint: ProxyEndpoint) -> Self { Self { hops: vec![endpoint] } }

    /// Creates a route from an ordered list of proxy endpoints.
    ///
    /// # Errors
    ///
    /// Returns [`RouteError::Empty`] when `endpoints` is empty.
    pub fn try_new(endpoints: Vec<ProxyEndpoint>) -> Result<Self, RouteError> {
        if endpoints.is_empty() {
            return Err(RouteError::Empty);
        }
        Ok(Self { hops: endpoints })
    }

    /// Returns the endpoints in this route in connection order.
    #[must_use]
    pub fn hops(&self) -> &[ProxyEndpoint] { &self.hops }

    /// Returns the first endpoint in the route.
    ///
    /// # Panics
    ///
    /// Never panics because a [`Route`] always contains at least one endpoint.
    #[must_use]
    pub fn first(&self) -> &ProxyEndpoint {
        self.hops.first().expect("route invariant: at least one endpoint")
    }

    /// Returns the last endpoint in the route.
    ///
    /// # Panics
    ///
    /// Never panics because a [`Route`] always contains at least one endpoint.
    #[must_use]
    pub fn last(&self) -> &ProxyEndpoint {
        self.hops.last().expect("route invariant: at least one endpoint")
    }

    /// Returns `true` when the route contains exactly one endpoint.
    #[must_use]
    pub const fn is_single(&self) -> bool { self.hops.len() == 1 }

    /// Returns the number of endpoints in the route.
    #[must_use]
    pub const fn len(&self) -> usize { self.hops.len() }

    /// Returns `true` if the route contains no endpoints.
    ///
    /// This is normally `false` because [`Route`] enforces a non-empty
    /// invariant.
    #[must_use]
    pub const fn is_empty(&self) -> bool { self.hops.is_empty() }
}

impl From<ProxyEndpoint> for Route {
    fn from(endpoint: ProxyEndpoint) -> Self { Self::single(endpoint) }
}

impl TryFrom<Vec<ProxyEndpoint>> for Route {
    type Error = RouteError;

    fn try_from(endpoints: Vec<ProxyEndpoint>) -> Result<Self, Self::Error> {
        Self::try_new(endpoints)
    }
}

impl From<Route> for Vec<ProxyEndpoint> {
    fn from(route: Route) -> Self { route.hops }
}

impl fmt::Display for Route {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self.hops.as_slice() {
            [single] => write!(f, "{single}"),
            hops => {
                let text = hops.iter().map(ToString::to_string).collect::<Vec<_>>().join(" ➔ ");
                write!(f, "[{text}]")
            }
        }
    }
}
