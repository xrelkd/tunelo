mod datagram;

use std::{collections::HashSet, convert::TryFrom};

use snafu::ResultExt;
use tokio::io::{AsyncRead, AsyncReadExt};
use tunelo_base::authentication::AuthenticationMethod;

pub use self::datagram::Datagram;
use crate::socks::{Address, AddressType, Error, SocksCommand, SocksVersion, consts, error};

#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub enum Method {
    /// No Authentication
    NoAuthentication,

    /// GSSAPI is gssapi method
    GSSAPI, // MUST support // todo

    /// `UsernamePassword` is username/assword auth method
    UsernamePassword, // SHOULD support

    /// Not acceptable authentication method
    NotAcceptable,
}

impl std::fmt::Display for Method {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::NoAuthentication => write!(f, "No Authentication"),
            Self::GSSAPI => write!(f, "GSSAPI"),
            Self::UsernamePassword => write!(f, "Username/password authentication method"),
            Self::NotAcceptable => write!(f, "Not acceptable authentication method"),
        }
    }
}

impl From<AuthenticationMethod> for Method {
    fn from(method: AuthenticationMethod) -> Self {
        match method {
            AuthenticationMethod::NoAuthentication => Self::NoAuthentication,
            AuthenticationMethod::UsernamePassword => Self::UsernamePassword,
        }
    }
}

impl From<Method> for u8 {
    fn from(val: Method) -> Self {
        match val {
            Method::NoAuthentication => consts::SOCKS5_AUTH_METHOD_NONE,
            Method::GSSAPI => consts::SOCKS5_AUTH_METHOD_GSSAPI,
            Method::UsernamePassword => consts::SOCKS5_AUTH_METHOD_PASSWORD,
            Method::NotAcceptable => consts::SOCKS5_AUTH_METHOD_NOT_ACCEPTABLE,
        }
    }
}

impl From<u8> for Method {
    fn from(method: u8) -> Self {
        match method {
            consts::SOCKS5_AUTH_METHOD_NONE => Self::NoAuthentication,
            consts::SOCKS5_AUTH_METHOD_GSSAPI => Self::GSSAPI,
            consts::SOCKS5_AUTH_METHOD_PASSWORD => Self::UsernamePassword,
            _ => Self::NotAcceptable,
        }
    }
}

impl Method {
    #[inline]
    #[must_use]
    pub const fn serialized_len() -> usize { size_of::<u8>() }

    #[must_use]
    pub const fn is_acceptable(self) -> bool { !matches!(self, Self::NotAcceptable) }
}

#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub enum Command {
    TcpConnect,
    TcpBind,
    UdpAssociate,
}

impl From<SocksCommand> for Command {
    fn from(cmd: SocksCommand) -> Self {
        match cmd {
            SocksCommand::TcpConnect => Self::TcpConnect,
            SocksCommand::TcpBind => Self::TcpBind,
            SocksCommand::UdpAssociate => Self::UdpAssociate,
        }
    }
}

impl TryFrom<u8> for Command {
    type Error = Error;

    fn try_from(cmd: u8) -> Result<Self, Error> {
        match cmd {
            consts::SOCKS5_CMD_TCP_CONNECT => Ok(Self::TcpConnect),
            consts::SOCKS5_CMD_TCP_BIND => Ok(Self::TcpBind),
            consts::SOCKS5_CMD_UDP_ASSOCIATE => Ok(Self::UdpAssociate),
            command => Err(Error::InvalidCommand { command }),
        }
    }
}

impl From<Command> for u8 {
    fn from(val: Command) -> Self {
        match val {
            Command::TcpConnect => consts::SOCKS5_CMD_TCP_CONNECT,
            Command::TcpBind => consts::SOCKS5_CMD_TCP_BIND,
            Command::UdpAssociate => consts::SOCKS5_CMD_UDP_ASSOCIATE,
        }
    }
}

impl Command {
    #[inline]
    #[must_use]
    pub const fn serialized_len() -> usize { size_of::<u8>() }
}

//  +----+----------+----------+
//  |VER | NMETHODS | METHODS  |
//  +----+----------+----------+
//  | 1  |    1     | 1 to 255 |
//  +----+----------+----------+
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct HandshakeRequest {
    methods: HashSet<Method>,
}

impl HandshakeRequest {
    #[must_use]
    pub fn new(methods: Vec<Method>) -> Self {
        let methods = methods.into_iter().fold(HashSet::new(), |mut methods, method| {
            let _unused = methods.insert(method);
            methods
        });
        Self { methods }
    }

    /// Parses a full SOCKS5 negotiation request (including version byte) from
    /// the reader.
    ///
    /// # Errors
    ///
    /// Returns an error if:
    /// - Cannot read from stream ([`Error::ReadStream`])
    /// - Unsupported/invalid SOCKS version ([`Error::InvalidSocksVersion`])
    /// - Bad request ([`Error::BadRequest`])
    pub async fn from_reader<R>(client: &mut R) -> Result<Self, Error>
    where
        R: AsyncRead + Unpin,
    {
        let version =
            SocksVersion::try_from(client.read_u8().await.context(error::ReadStreamSnafu)?)?;
        if version != SocksVersion::V5 {
            return Err(Error::UnsupportedSocksVersion { version });
        }
        Self::from_payload_reader(client).await
    }

    /// Parses a SOCKS5 negotiation request payload from the reader.
    ///
    /// This expects the SOCKS version byte to have already been consumed by the
    /// dispatcher.
    ///
    /// # Errors
    ///
    /// Returns an error if:
    /// - Cannot read from stream ([`Error::ReadStream`])
    /// - Bad request ([`Error::BadRequest`])
    pub async fn from_payload_reader<R>(client: &mut R) -> Result<Self, Error>
    where
        R: AsyncRead + Unpin,
    {
        let nmethods = client.read_u8().await.context(error::ReadStreamSnafu)?;
        if nmethods == 0 {
            return Err(Error::BadRequest);
        }

        let mut buf = vec![0u8; nmethods as usize];
        let _unused = client.read_exact(&mut buf).await.context(error::ReadStreamSnafu)?;

        let methods = buf.into_iter().map(Method::from).collect();
        tracing::debug!(
            "Got NegotiationRequest: {:?} {} {:?}",
            SocksVersion::V5,
            nmethods,
            methods
        );

        Ok(Self { methods })
    }

    #[must_use]
    pub fn contains_method(&self, method: Method) -> bool { self.methods.contains(&method) }

    #[must_use]
    pub fn into_bytes(self) -> Vec<u8> { self.to_bytes() }

    pub fn to_bytes(&self) -> Vec<u8> {
        let mut methods_vec = self.methods.iter().copied().map(Into::into).collect::<Vec<u8>>();
        methods_vec.sort_unstable();
        #[expect(
            clippy::cast_possible_truncation,
            reason = "SOCKS5 protocol limits methods to 255, which fits in u8"
        )]
        let nmethods = methods_vec.len() as u8;

        let mut buf = Vec::with_capacity(self.serialized_len());

        buf.push(SocksVersion::V5.into());
        buf.push(nmethods);
        buf.extend(methods_vec);
        buf
    }

    #[inline]
    #[must_use]
    pub fn serialized_len(&self) -> usize {
        SocksVersion::serialized_len() + size_of::<u8>() + self.methods.len()
    }
}

// +----+--------+
// |VER | METHOD |
// +----+--------+
// | 1  |   1    |
// +----+--------+

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct HandshakeReply {
    pub method: Method,
}

impl HandshakeReply {
    #[must_use]
    pub const fn new(method: Method) -> Self { Self { method } }

    /// Parses a SOCKS5 handshake reply from the reader.
    ///
    /// # Errors
    ///
    /// Returns an error if:
    /// - Cannot read from stream ([`Error::ReadStream`])
    /// - Bad reply ([`Error::BadReply`])
    /// - Unsupported SOCKS version ([`Error::UnsupportedSocksVersion`])
    pub async fn from_reader<R>(rdr: &mut R) -> Result<Self, Error>
    where
        R: AsyncRead + Unpin,
    {
        let mut buf = [0u8; 2];
        let _unused = rdr.read_exact(&mut buf).await.context(error::ReadStreamSnafu)?;

        match SocksVersion::try_from(buf[0]) {
            Ok(SocksVersion::V4) => return Err(Error::BadReply),
            Ok(SocksVersion::V5) => {}
            Err(err) => return Err(err),
        }

        let method = Method::from(buf[1]);
        Ok(Self { method })
    }

    #[inline]
    #[must_use]
    pub const fn serialized_len() -> usize {
        SocksVersion::serialized_len() + Method::serialized_len()
    }

    #[inline]
    #[must_use]
    pub fn to_bytes(&self) -> Vec<u8> { Vec::from([SocksVersion::V5.into(), self.method.into()]) }

    #[inline]
    #[must_use]
    pub fn into_bytes(self) -> Vec<u8> { self.to_bytes() }
}

// UserPassNegotiationRequest is the negotiation username/password request
// packet
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct UserPasswordHandshakeRequest {
    pub version: UserPasswordVersion,
    pub user_name: Vec<u8>,
    pub password: Vec<u8>,
}

impl UserPasswordHandshakeRequest {
    /// Creates a username/password subnegotiation request.
    ///
    /// # Errors
    ///
    /// Returns [`Error::CredentialTooLong`] when username or password exceeds
    /// 255 bytes.
    /// Returns [`Error::BadRequest`] when username or password is empty.
    pub fn new(user_name: Vec<u8>, password: Vec<u8>) -> Result<Self, Error> {
        if user_name.is_empty() || password.is_empty() {
            return Err(Error::BadRequest);
        }
        if user_name.len() > u8::MAX as usize {
            return Err(Error::CredentialTooLong { field: "username", len: user_name.len() });
        }
        if password.len() > u8::MAX as usize {
            return Err(Error::CredentialTooLong { field: "password", len: password.len() });
        }
        Ok(Self { version: UserPasswordVersion::V1, user_name, password })
    }

    #[inline]
    #[must_use]
    pub const fn serialized_len(&self) -> usize {
        UserPasswordVersion::serialized_len() + 1 + self.user_name.len() + 1 + self.password.len()
    }

    #[inline]
    #[must_use]
    pub fn to_bytes(&self) -> Vec<u8> {
        let mut buf = Vec::with_capacity(self.serialized_len());
        buf.push(self.version.into());
        #[expect(
            clippy::cast_possible_truncation,
            reason = "SOCKS5 username/password protocol limits each field to 255 bytes"
        )]
        let user_name_len = self.user_name.len() as u8;
        #[expect(
            clippy::cast_possible_truncation,
            reason = "SOCKS5 username/password protocol limits each field to 255 bytes"
        )]
        let password_len = self.password.len() as u8;
        buf.push(user_name_len);
        buf.extend(&self.user_name);
        buf.push(password_len);
        buf.extend(&self.password);
        buf
    }

    #[inline]
    #[must_use]
    pub fn into_bytes(self) -> Vec<u8> { self.to_bytes() }

    /// Parses a SOCKS5 user/password handshake request from the reader.
    ///
    /// # Errors
    ///
    /// Returns an error if:
    /// - Cannot read from stream ([`Error::ReadStream`])
    /// - Bad request ([`Error::BadRequest`])
    /// - Invalid version ([`Error::InvalidUserPasswordVersion`])
    pub async fn from_reader<R>(client: &mut R) -> Result<Self, Error>
    where
        R: AsyncRead + Unpin,
    {
        let mut buf = [0u8; 2];
        let _unused = client.read_exact(&mut buf).await.context(error::ReadStreamSnafu)?;

        let user_len = buf[1] as usize;
        if user_len == 0 {
            return Err(Error::BadRequest);
        }

        let version = UserPasswordVersion::try_from(buf[0])?;
        if version != UserPasswordVersion::V1 {
            return Err(Error::InvalidUserPasswordVersion { version: buf[0] });
        }

        let mut user_name = vec![0u8; user_len];
        let _unused = client.read_exact(&mut user_name).await.context(error::ReadStreamSnafu)?;

        let password = {
            let password_len = client.read_u8().await.context(error::ReadStreamSnafu)? as usize;
            if password_len == 0 {
                return Err(Error::BadRequest);
            }

            let mut password = vec![0u8; password_len];
            let _unused = client.read_exact(&mut password).await.context(error::ReadStreamSnafu)?;
            password
        };

        Ok(Self { version: UserPasswordVersion::V1, user_name, password })
    }
}

// UserPasswordHandshakeReply is the username/password reply packet
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct UserPasswordHandshakeReply {
    pub version: UserPasswordVersion,
    pub status: UserPasswordStatus,
}

impl UserPasswordHandshakeReply {
    /// Parses a SOCKS5 user/password handshake reply from the reader.
    ///
    /// # Errors
    ///
    /// Returns an error if:
    /// - Cannot read from stream ([`Error::ReadStream`])
    /// - Invalid version ([`Error::InvalidUserPasswordVersion`])
    pub async fn from_reader<R>(reader: &mut R) -> Result<Self, Error>
    where
        R: AsyncRead + Unpin,
    {
        let mut buf = [0u8; 2];
        let _unused = reader.read_exact(&mut buf).await.context(error::ReadStreamSnafu)?;
        let version = UserPasswordVersion::try_from(buf[0])?;
        let status = UserPasswordStatus::from(buf[1]);
        Ok(Self { version, status })
    }

    #[must_use]
    pub const fn success() -> Self {
        Self { version: UserPasswordVersion::V1, status: UserPasswordStatus::Success }
    }

    #[must_use]
    pub const fn failure() -> Self {
        Self { version: UserPasswordVersion::V1, status: UserPasswordStatus::Failure }
    }

    #[inline]
    #[must_use]
    pub const fn serialized_len() -> usize {
        UserPasswordVersion::serialized_len() + UserPasswordStatus::serialized_len()
    }

    #[inline]
    #[must_use]
    pub fn to_bytes(&self) -> Vec<u8> { vec![self.version.into(), self.status.into()] }

    #[inline]
    #[must_use]
    pub fn into_bytes(self) -> Vec<u8> { self.to_bytes() }
}

// Request is the request packet
#[derive(Debug)]
pub struct Request {
    pub command: Command,
    pub destination_socket: Address,
}

impl Request {
    /// Parses a SOCKS5 request from the reader.
    ///
    /// # Errors
    ///
    /// Returns an error if:
    /// - Cannot read from stream ([`Error::ReadStream`])
    /// - Unsupported SOCKS version ([`Error::UnsupportedSocksVersion`])
    /// - Invalid command ([`Error::InvalidCommand`])
    pub async fn from_reader<R>(client: &mut R) -> Result<Self, Error>
    where
        R: AsyncRead + Unpin,
    {
        let mut buf = [0u8; 3];
        let _n = client.read_exact(&mut buf).await.context(error::ReadStreamSnafu)?;
        #[expect(
            clippy::no_effect_underscore_binding,
            reason = "Reserved field in SOCKS5 response; read for protocol correctness"
        )]
        let _rsv = buf[2];

        match SocksVersion::try_from(buf[0]) {
            Err(err) => return Err(err),
            Ok(version) if version != SocksVersion::V5 => {
                return Err(Error::UnsupportedSocksVersion { version });
            }
            Ok(_) => {}
        }

        let command = Command::try_from(buf[1])?;
        let destination_socket = Address::from_reader(client).await?;

        let req = Self { command, destination_socket };
        tracing::debug!("Got Request: {:?}", req);

        Ok(req)
    }

    #[inline]
    #[must_use]
    pub const fn address_type(&self) -> AddressType { self.destination_socket.address_type() }

    #[inline]
    #[must_use]
    pub const fn serialized_len(&self) -> usize {
        SocksVersion::serialized_len()
            + Command::serialized_len()
            + size_of::<u8>()
            + self.destination_socket.serialized_len(SocksVersion::V5)
    }

    #[inline]
    #[must_use]
    pub fn to_bytes(&self) -> Vec<u8> {
        let socket_vec = self.destination_socket.to_bytes(SocksVersion::V5);
        let mut buf = Vec::with_capacity(self.serialized_len());
        buf.push(SocksVersion::V5.into());
        buf.push(self.command.into());
        buf.push(0x00);
        buf.extend(socket_vec);
        buf
    }

    #[inline]
    #[must_use]
    pub fn into_bytes(self) -> Vec<u8> { self.to_bytes() }
}

// Reply is the reply packet
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Reply {
    pub reply: ReplyField,
    pub bind_socket: Address,
}

impl Reply {
    /// Parses a SOCKS5 reply from the reader.
    ///
    /// # Errors
    ///
    /// Returns an error if:
    /// - Cannot read from stream ([`Error::ReadStream`])
    /// - Bad reply ([`Error::BadReply`])
    /// - Unsupported SOCKS version ([`Error::UnsupportedSocksVersion`])
    pub async fn from_reader<R>(reader: &mut R) -> Result<Self, Error>
    where
        R: AsyncRead + Unpin,
    {
        let mut buf = [0u8; 3];
        let _n = reader.read_exact(&mut buf).await.context(error::ReadStreamSnafu)?;
        #[expect(
            clippy::no_effect_underscore_binding,
            reason = "Reserved field in SOCKS5 reply; read for protocol correctness"
        )]
        let _rsv = buf[2];

        match SocksVersion::try_from(buf[0]) {
            Ok(SocksVersion::V4) => return Err(Error::BadReply),
            Ok(SocksVersion::V5) => {}
            Err(err) => return Err(err),
        }

        let reply = ReplyField::from(buf[1]);
        let bind_socket = Address::from_reader(reader).await?;

        Ok(Self { reply, bind_socket })
    }

    #[inline]
    #[must_use]
    pub const fn serialized_len(&self) -> usize {
        SocksVersion::serialized_len()
            + ReplyField::serialized_len()
            + size_of::<u8>()
            + self.bind_socket.serialized_len(SocksVersion::V5)
    }

    #[must_use]
    pub fn to_bytes(&self) -> Vec<u8> {
        let socket_vec = self.bind_socket.to_bytes(SocksVersion::V5);
        let mut buf = Vec::with_capacity(self.serialized_len());
        buf.push(SocksVersion::V5.into());
        buf.push(self.reply.into());
        buf.push(0x00);
        buf.extend(socket_vec);
        buf
    }

    #[must_use]
    pub fn into_bytes(self) -> Vec<u8> { self.to_bytes() }

    #[must_use]
    pub const fn success(bind_socket: Address) -> Self {
        Self { reply: ReplyField::Success, bind_socket }
    }

    #[must_use]
    pub fn unreachable(address_type: AddressType) -> Self {
        Self { reply: ReplyField::HostUnreachable, bind_socket: Self::empty_socket(address_type) }
    }

    #[must_use]
    pub fn not_supported(address_type: AddressType) -> Self {
        Self {
            reply: ReplyField::CommandNotSupported,
            bind_socket: Self::empty_socket(address_type),
        }
    }

    #[inline]
    fn empty_socket(address_type: AddressType) -> Address {
        match address_type {
            AddressType::Ipv4 | AddressType::Domain => Address::empty_ipv4(),
            AddressType::Ipv6 => Address::empty_ipv6(),
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ReplyField {
    // RepSuccess means that success for replying
    Success,

    // RepServerFailure means the server failure
    ServerFailure,

    // RepNotAllowed means the request not allowed
    NotAllowed,

    // RepNetworkUnreachable means the network unreachable
    NetworkUnreachable,

    // RepHostUnreachable means the host unreachable
    HostUnreachable,

    // RepConnectionRefused means the connection refused
    ConnectionRefused,

    // RepTTLExpired means the TTL expired
    TTLExpired,

    // RepCommandNotSupported means the request command not supported
    CommandNotSupported,

    // RepAddressNotSupported means the request address not supported
    AddressNotSupported,

    Unknown,
}

impl From<ReplyField> for u8 {
    fn from(val: ReplyField) -> Self {
        match val {
            ReplyField::Success => consts::SOCKS5_REPLY_SUCCEEDED,
            ReplyField::ServerFailure => consts::SOCKS5_REPLY_GENERAL_FAILURE,
            ReplyField::NotAllowed => consts::SOCKS5_REPLY_CONNECTION_NOT_ALLOWED,
            ReplyField::NetworkUnreachable => consts::SOCKS5_REPLY_NETWORK_UNREACHABLE,
            ReplyField::HostUnreachable => consts::SOCKS5_REPLY_HOST_UNREACHABLE,
            ReplyField::ConnectionRefused => consts::SOCKS5_REPLY_CONNECTION_REFUSED,
            ReplyField::TTLExpired => consts::SOCKS5_REPLY_TTL_EXPIRED,
            ReplyField::CommandNotSupported => consts::SOCKS5_REPLY_COMMAND_NOT_SUPPORTED,
            ReplyField::AddressNotSupported => consts::SOCKS5_REPLY_ADDRESS_TYPE_NOT_SUPPORTED,
            ReplyField::Unknown => consts::SOCKS5_REPLY_UNKNOWN,
        }
    }
}

impl From<u8> for ReplyField {
    fn from(v: u8) -> Self {
        match v {
            consts::SOCKS5_REPLY_SUCCEEDED => Self::Success,
            consts::SOCKS5_REPLY_GENERAL_FAILURE => Self::ServerFailure,
            consts::SOCKS5_REPLY_CONNECTION_NOT_ALLOWED => Self::NotAllowed,
            consts::SOCKS5_REPLY_NETWORK_UNREACHABLE => Self::NetworkUnreachable,
            consts::SOCKS5_REPLY_HOST_UNREACHABLE => Self::HostUnreachable,
            consts::SOCKS5_REPLY_CONNECTION_REFUSED => Self::ConnectionRefused,
            consts::SOCKS5_REPLY_TTL_EXPIRED => Self::TTLExpired,
            consts::SOCKS5_REPLY_COMMAND_NOT_SUPPORTED => Self::CommandNotSupported,
            consts::SOCKS5_REPLY_ADDRESS_TYPE_NOT_SUPPORTED => Self::AddressNotSupported,
            _ => Self::Unknown,
        }
    }
}

impl ReplyField {
    #[inline]
    #[must_use]
    pub const fn serialized_len() -> usize { size_of::<u8>() }

    #[must_use]
    pub const fn is_success(self) -> bool { matches!(self, Self::Success) }

    #[must_use]
    pub const fn is_known(self) -> bool { !matches!(self, Self::Unknown) }
}

#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub enum UserPasswordVersion {
    V1,
}

impl UserPasswordVersion {
    #[inline]
    #[must_use]
    pub const fn serialized_len() -> usize { size_of::<u8>() }
}

impl TryFrom<u8> for UserPasswordVersion {
    type Error = Error;

    fn try_from(cmd: u8) -> Result<Self, Error> {
        match cmd {
            0x01 => Ok(Self::V1),
            version => Err(Error::InvalidUserPasswordVersion { version }),
        }
    }
}

impl From<UserPasswordVersion> for u8 {
    fn from(val: UserPasswordVersion) -> Self {
        match val {
            UserPasswordVersion::V1 => 0x01,
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub enum UserPasswordStatus {
    Success,
    Failure,
}

impl From<u8> for UserPasswordStatus {
    fn from(cmd: u8) -> Self {
        match cmd {
            0x00 => Self::Success,
            _n => Self::Failure,
        }
    }
}

impl From<UserPasswordStatus> for u8 {
    fn from(val: UserPasswordStatus) -> Self {
        match val {
            UserPasswordStatus::Success => 0x00,
            UserPasswordStatus::Failure => 0x01,
        }
    }
}

impl UserPasswordStatus {
    #[inline]
    #[must_use]
    pub const fn serialized_len() -> usize { size_of::<u8>() }

    #[must_use]
    pub const fn is_success(self) -> bool { matches!(self, Self::Success) }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn user_password_handshake_request_to_bytes_includes_lengths() {
        let request = UserPasswordHandshakeRequest {
            version: UserPasswordVersion::V1,
            user_name: b"alice".to_vec(),
            password: b"secret".to_vec(),
        };

        assert_eq!(
            request.to_bytes(),
            vec![
                0x01, // version
                0x05, // username length
                b'a', b'l', b'i', b'c', b'e', // username
                0x06, // password length
                b's', b'e', b'c', b'r', b'e', b't', // password
            ]
        );
        assert_eq!(request.serialized_len(), request.to_bytes().len());
    }

    #[test]
    fn user_password_handshake_reply_round_trip_bytes() {
        let reply = UserPasswordHandshakeReply::success();
        assert_eq!(reply.to_bytes(), vec![0x01, 0x00]);
        assert_eq!(UserPasswordHandshakeReply::serialized_len(), 2);

        let failure = UserPasswordHandshakeReply::failure();
        assert_eq!(failure.to_bytes(), vec![0x01, 0x01]);
    }

    #[tokio::test]
    async fn user_password_handshake_request_round_trip() {
        let request = UserPasswordHandshakeRequest {
            version: UserPasswordVersion::V1,
            user_name: b"alice".to_vec(),
            password: b"secret".to_vec(),
        };

        let mut cursor = std::io::Cursor::new(request.to_bytes());
        let parsed = UserPasswordHandshakeRequest::from_reader(&mut cursor).await.unwrap();

        assert_eq!(parsed, request);
    }
}
