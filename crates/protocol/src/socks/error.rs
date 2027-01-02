use snafu::Snafu;

use crate::socks::SocksVersion;

pub type Result<T> = std::result::Result<T, Error>;

#[derive(Debug, Snafu)]
#[snafu(visibility(pub))]
pub enum Error {
    #[snafu(display("Could not read stream: {source}"))]
    ReadStream { source: std::io::Error },

    #[snafu(display("Could not write stream: {source}"))]
    WriteStream { source: std::io::Error },

    #[snafu(display("Could not bind UDP socket: {source}"))]
    BindUdpSocket { source: std::io::Error },

    #[snafu(display("Unsupported SOCKS version: {version}"))]
    UnsupportedSocksVersion { version: SocksVersion },

    #[snafu(display("Invalid SOCKS version: {version}"))]
    InvalidSocksVersion { version: u8 },

    #[snafu(display("Invalid address type: {ty}"))]
    InvalidAddressType { ty: u8 },

    #[snafu(display("Invalid command: {command}"))]
    InvalidCommand { command: u8 },

    #[snafu(display("Invalid user/password auth version: {version}"))]
    InvalidUserPasswordVersion { version: u8 },

    #[snafu(display("Bad request"))]
    BadRequest,

    #[snafu(display("Bad reply"))]
    BadReply,

    #[snafu(display("Domain name is too long: {len} (max 255)"))]
    DomainNameTooLong { len: usize },

    #[snafu(display("{field} is too long: {len} (max 255)"))]
    CredentialTooLong { field: &'static str, len: usize },
}

impl Error {
    #[must_use]
    pub const fn is_io(&self) -> bool {
        matches!(
            self,
            Self::ReadStream { .. } | Self::WriteStream { .. } | Self::BindUdpSocket { .. }
        )
    }

    #[must_use]
    pub const fn is_malformed_message(&self) -> bool {
        matches!(
            self,
            Self::InvalidSocksVersion { .. }
                | Self::UnsupportedSocksVersion { .. }
                | Self::InvalidAddressType { .. }
                | Self::InvalidCommand { .. }
                | Self::InvalidUserPasswordVersion { .. }
                | Self::BadRequest
                | Self::BadReply
                | Self::DomainNameTooLong { .. }
                | Self::CredentialTooLong { .. }
        )
    }
}
