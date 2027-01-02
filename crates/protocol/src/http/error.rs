use snafu::Snafu;

pub type Result<T> = std::result::Result<T, Error>;

#[derive(Clone, Debug, Eq, PartialEq, Snafu)]
#[snafu(visibility(pub))]
pub enum Error {
    #[snafu(display("Could not parse HTTP request: {source}"))]
    ParseRequest { source: httparse::Error },

    #[snafu(display("No HTTP method provided"))]
    NoMethodProvided,

    #[snafu(display("Invalid HTTP method: {method}"))]
    InvalidMethod { method: String },

    #[snafu(display("No path provided"))]
    NoPathProvided,

    #[snafu(display("Could not parse URL: {source}"))]
    ParseUrl { source: url::ParseError },

    #[snafu(display("Invalid header name: {name}"))]
    InvalidHeaderName { name: String },

    #[snafu(display("Invalid header value: {value}"))]
    InvalidHeaderValue { value: String },
}

impl Error {
    #[must_use]
    pub const fn is_malformed_request(&self) -> bool {
        matches!(
            self,
            Self::ParseRequest { .. }
                | Self::NoMethodProvided
                | Self::InvalidMethod { .. }
                | Self::NoPathProvided
                | Self::ParseUrl { .. }
                | Self::InvalidHeaderName { .. }
                | Self::InvalidHeaderValue { .. }
        )
    }
}
