use std::{
    convert::TryFrom,
    net::{Ipv4Addr, SocketAddr, SocketAddrV4},
};

use snafu::ResultExt;
use tokio::io::{AsyncRead, AsyncReadExt};
use tunelo_base::HostAddress;

use crate::socks::{Address, Error, SocksVersion, consts, error};

#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub enum Command {
    TcpConnect,
    TcpBind,
}

impl From<Command> for u8 {
    fn from(val: Command) -> Self {
        match val {
            Command::TcpConnect => consts::SOCKS4_CMD_TCP_CONNECT,
            Command::TcpBind => consts::SOCKS4_CMD_TCP_BIND,
        }
    }
}

impl TryFrom<u8> for Command {
    type Error = Error;

    fn try_from(cmd: u8) -> Result<Self, Self::Error> {
        match cmd {
            consts::SOCKS4_CMD_TCP_CONNECT => Ok(Self::TcpConnect),
            consts::SOCKS4_CMD_TCP_BIND => Ok(Self::TcpBind),
            command => Err(Error::InvalidCommand { command }),
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ReplyField {
    Granted,
    Rejected,
    Unreachable,
    InvalidId,
}

impl From<ReplyField> for u8 {
    fn from(val: ReplyField) -> Self {
        match val {
            ReplyField::Granted => consts::SOCKS4_REPLY_GRANTED,
            ReplyField::Rejected => consts::SOCKS4_REPLY_REJECTED,
            ReplyField::Unreachable => consts::SOCKS4_REPLY_UNREACHABLE,
            ReplyField::InvalidId => consts::SOCKS4_REPLY_INVALID_ID,
        }
    }
}

impl TryFrom<u8> for ReplyField {
    type Error = Error;

    fn try_from(reply: u8) -> Result<Self, Self::Error> {
        match reply {
            consts::SOCKS4_REPLY_GRANTED => Ok(Self::Granted),
            consts::SOCKS4_REPLY_REJECTED => Ok(Self::Rejected),
            consts::SOCKS4_REPLY_UNREACHABLE => Ok(Self::Unreachable),
            consts::SOCKS4_REPLY_INVALID_ID => Ok(Self::InvalidId),
            _ => Err(Error::BadReply),
        }
    }
}

#[derive(Clone, Debug)]
pub struct Request {
    pub command: Command,
    pub destination_socket: Address,
    pub id: Vec<u8>,
}

async fn read_cstring<R>(rdr: &mut R) -> Result<Vec<u8>, Error>
where
    R: AsyncRead + Unpin,
{
    let mut out = Vec::new();
    loop {
        let b = rdr.read_u8().await.context(error::ReadStreamSnafu)?;
        if b == 0x00 {
            break;
        }
        out.push(b);
        if out.len() > 1024 {
            return Err(Error::BadRequest);
        }
    }
    Ok(out)
}

impl Request {
    /// Parses a full SOCKS4 request (including version byte) from the reader.
    ///
    /// # Errors
    ///
    /// Returns an error if:
    /// - Cannot read from stream ([`Error::ReadStream`])
    /// - Invalid/unsupported SOCKS version ([`Error::InvalidSocksVersion`])
    /// - Invalid command byte ([`Error::InvalidCommand`])
    /// - Request payload is malformed ([`Error::BadRequest`])
    pub async fn from_reader<R>(rdr: &mut R) -> Result<Self, Error>
    where
        R: AsyncRead + Unpin,
    {
        let version = rdr.read_u8().await.context(error::ReadStreamSnafu)?;
        if version != consts::SOCKS4_VERSION {
            return Err(Error::InvalidSocksVersion { version });
        }
        Self::from_payload_reader(rdr).await
    }

    /// Parses a SOCKS4 request payload from the reader.
    ///
    /// This expects the SOCKS version byte to have already been consumed by the
    /// dispatcher.
    ///
    /// # Errors
    ///
    /// Returns an error if:
    /// - Cannot read from stream ([`Error::ReadStream`])
    /// - Invalid command byte ([`Error::InvalidCommand`])
    /// - Request payload is malformed ([`Error::BadRequest`])
    pub async fn from_payload_reader<R>(rdr: &mut R) -> Result<Self, Error>
    where
        R: AsyncRead + Unpin,
    {
        let command = Command::try_from(rdr.read_u8().await.context(error::ReadStreamSnafu)?)?;
        let port = rdr.read_u16().await.context(error::ReadStreamSnafu)?;
        let mut ip_buf = [0u8; 4];
        let _unused = rdr.read_exact(&mut ip_buf).await.context(error::ReadStreamSnafu)?;

        let id = read_cstring(rdr).await?;
        let has_domain_name =
            ip_buf[0] == 0x00 && ip_buf[1] == 0x00 && ip_buf[2] == 0x00 && ip_buf[3] != 0x00;
        let destination_socket = if has_domain_name {
            let host = read_cstring(rdr).await?;
            Address::new_domain(&host, port)
        } else {
            Address::from(SocketAddrV4::new(Ipv4Addr::from(ip_buf), port))
        };

        Ok(Self { command, destination_socket, id })
    }

    #[inline]
    #[must_use]
    pub fn into_bytes(self) -> Vec<u8> { self.to_bytes() }

    #[must_use]
    pub fn to_bytes(&self) -> Vec<u8> {
        // +----+----+----+----+----+----+----+----+----+----+....+----+
        // | VN | CD | DSTPORT |      DSTIP        | USERID       |NULL|
        // +----+----+----+----+----+----+----+----+----+----+....+----+
        //   1    1      2              4           variable       1
        //
        use byteorder::{BigEndian, WriteBytesExt};

        let mut buf = Vec::with_capacity(128);

        // version
        buf.push(SocksVersion::V4.into());

        // command
        buf.push(self.command.into());

        // port
        let _unused = buf.write_u16::<BigEndian>(self.destination_socket.port());

        // IP and user ID
        match self.destination_socket.as_ref() {
            HostAddress::Socket(socket) => match socket {
                SocketAddr::V4(socket) => {
                    buf.extend(&socket.ip().octets());
                    // user ID
                    buf.extend(&self.id);
                    buf.push(0x00);
                }
                SocketAddr::V6(_) => unreachable!(),
            },
            HostAddress::DomainName { host, .. } => {
                buf.extend(&[0x00, 0x00, 0x00, 0x07]);

                // user ID
                buf.extend(&self.id);
                buf.push(0x00);

                // host
                buf.extend(host.as_bytes());
                buf.push(0x00);
            }
        }

        buf
    }
}

// +----+----+----+----+----+----+----+----+
// | VN | CD | DSTPORT |      DSTIP        |
// +----+----+----+----+----+----+----+----+
// | 1  | 1  |    2    |         4         |
// +---+-----+---------+----+----+----+----+

#[derive(Clone, Debug)]
pub struct Reply {
    pub reply: ReplyField,
    pub destination_socket: SocketAddrV4,
}

impl Reply {
    /// Parses a SOCKS4 reply from the reader.
    ///
    /// # Errors
    ///
    /// Returns an error if:
    /// - Cannot read from stream ([`Error::ReadStream`])
    /// - Bad reply format ([`Error::BadReply`])
    /// - Invalid reply field ([`Error::InvalidCommand`])
    pub async fn from_reader<R>(rdr: &mut R) -> Result<Self, Error>
    where
        R: AsyncRead + Unpin,
    {
        if rdr.read_u8().await.context(error::ReadStreamSnafu)? != 0x00 {
            return Err(Error::BadReply);
        }

        let reply = ReplyField::try_from(rdr.read_u8().await.context(error::ReadStreamSnafu)?)?;
        let destination_socket = {
            let port = rdr.read_u16().await.context(error::ReadStreamSnafu)?;
            let mut ip = [0u8; 4];
            let _unused = rdr.read_exact(&mut ip).await.context(error::ReadStreamSnafu)?;
            SocketAddrV4::new(Ipv4Addr::from(ip), port)
        };

        Ok(Self { reply, destination_socket })
    }

    #[must_use]
    pub const fn granted(destination_socket: SocketAddrV4) -> Self {
        Self { reply: ReplyField::Granted, destination_socket }
    }

    #[must_use]
    pub const fn rejected(destination_socket: SocketAddrV4) -> Self {
        Self { reply: ReplyField::Rejected, destination_socket }
    }

    #[must_use]
    pub const fn unreachable(destination_socket: SocketAddrV4) -> Self {
        Self { reply: ReplyField::Unreachable, destination_socket }
    }

    #[must_use]
    pub const fn invalid_id(destination_socket: SocketAddrV4) -> Self {
        Self { reply: ReplyField::InvalidId, destination_socket }
    }

    #[must_use]
    pub fn into_bytes(self) -> Vec<u8> { self.to_bytes() }

    /// Converts the reply to a byte vector.
    ///
    /// # Panics
    ///
    /// Panics if writing to the buffer fails.
    #[must_use]
    pub fn to_bytes(&self) -> Vec<u8> {
        use byteorder::{BigEndian, WriteBytesExt};

        let mut buf = Vec::with_capacity(8);

        // version
        buf.push(0x00);

        // result code
        buf.push(self.reply.into());

        // port
        buf.write_u16::<BigEndian>(self.destination_socket.port()).unwrap();

        // destination IP
        buf.extend(&self.destination_socket.ip().octets());

        buf
    }
}

#[cfg(test)]
mod tests {
    use std::net::{Ipv4Addr, SocketAddrV4};

    use super::{Address, Command, Request};

    #[tokio::test]
    async fn request_round_trip_ipv4() {
        let request = Request {
            command: Command::TcpConnect,
            destination_socket: Address::from(SocketAddrV4::new(Ipv4Addr::LOCALHOST, 8080)),
            id: b"user".to_vec(),
        };

        let mut cursor = std::io::Cursor::new(request.clone().into_bytes());
        let parsed = Request::from_reader(&mut cursor).await.unwrap();

        assert_eq!(parsed.command, Command::TcpConnect);
        assert_eq!(parsed.destination_socket.port(), 8080);
        assert_eq!(parsed.id, b"user");
        assert_eq!(parsed.destination_socket.as_ref(), request.destination_socket.as_ref());
    }

    #[tokio::test]
    async fn request_round_trip_domain_socks4a() {
        let request = Request {
            command: Command::TcpConnect,
            destination_socket: Address::new_domain(b"example.com", 443),
            id: b"".to_vec(),
        };

        let mut cursor = std::io::Cursor::new(request.to_bytes());
        let parsed = Request::from_reader(&mut cursor).await.unwrap();

        assert_eq!(parsed.command, Command::TcpConnect);
        assert_eq!(parsed.destination_socket.port(), 443);
        assert_eq!(parsed.destination_socket.as_ref().to_string(), "example.com:443");
    }
}
