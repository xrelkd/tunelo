use std::{
    net::{IpAddr, SocketAddr},
    sync::Arc,
};

use super::ComposerFilter;
use crate::{FilterAction, FilterMode, HostFilter, SimpleFilter};

#[test]
fn construct() {
    let port = 10001;
    let ip: IpAddr = "220.181.38.148".parse().unwrap();
    let hostname = "baidu.com";
    let socket = SocketAddr::new("127.0.3.1".parse().unwrap(), 9332);

    let simple_filter = SimpleFilter::new(
        vec![hostname.to_owned()].into_iter().collect(),
        vec![ip].into_iter().collect(),
        vec![(hostname.to_owned(), port)].into_iter().collect(),
        vec![socket].into_iter().collect(),
        vec![port].into_iter().collect(),
        FilterMode::DenyList,
    );

    let mut composer = ComposerFilter::new();
    composer.add_filter(Arc::new(simple_filter));
    composer.add_filter(Arc::new(ComposerFilter::new()));
}

#[test]
fn filters() {
    let port = 18986;
    let ip: IpAddr = "220.181.38.148".parse().unwrap();
    let hostname = "baidu.com";
    let socket = SocketAddr::new("127.0.3.1".parse().unwrap(), 9332);
    let mut simple = SimpleFilter::default();

    simple.add_port(port);
    simple.add_address(ip);
    simple.add_socket(socket);
    simple.add_hostname(hostname);
    simple.add_host(hostname, port);

    let mut composer = ComposerFilter::new();
    composer.add_filter(Arc::new(simple));

    assert_eq!(composer.filter_port(port), FilterAction::Deny);
    assert_eq!(composer.filter_hostname(hostname), FilterAction::Deny);
    assert_eq!(composer.filter_address(&ip), FilterAction::Deny);
    assert_eq!(composer.filter_socket(&socket), FilterAction::Deny);
    assert_eq!(composer.filter_host(hostname, port), FilterAction::Deny);

    assert_eq!(composer.filter_port(port + 1), FilterAction::Allow);
}
