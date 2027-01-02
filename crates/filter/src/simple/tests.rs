use std::net::{IpAddr, SocketAddr};

use super::SimpleFilter;
use crate::{FilterAction, FilterMode, HostFilter};

#[test]
fn constructors() {
    let _filter = SimpleFilter::default();
    let _filter = SimpleFilter::allow_list();
    let _filter = SimpleFilter::deny_list();

    let port = 10001;
    let ip: IpAddr = "220.181.38.148".parse().unwrap();
    let hostname = "baidu.com";
    let socket = SocketAddr::new("127.0.3.1".parse().unwrap(), 9332);

    let filter = SimpleFilter::new(
        vec![hostname.to_owned()].into_iter().collect(),
        vec![ip].into_iter().collect(),
        vec![(hostname.to_owned(), port)].into_iter().collect(),
        vec![socket].into_iter().collect(),
        vec![port].into_iter().collect(),
        FilterMode::DenyList,
    );

    assert_eq!(filter.filter_port(port), FilterAction::Deny);
    assert_eq!(filter.filter_hostname(hostname), FilterAction::Deny);
    assert_eq!(filter.filter_address(&ip), FilterAction::Deny);
    assert_eq!(filter.filter_socket(&socket), FilterAction::Deny);
    assert_eq!(filter.filter_host(hostname, port), FilterAction::Deny);
}

#[test]
fn filters() {
    let port = 18986;
    let ip: IpAddr = "220.181.38.148".parse().unwrap();
    let hostname = "baidu.com";
    let socket = SocketAddr::new("127.0.3.1".parse().unwrap(), 9332);
    let mut filter = SimpleFilter::default();

    filter.add_port(port);
    filter.add_address(ip);
    filter.add_socket(socket);
    filter.add_hostname(hostname);
    filter.add_host(hostname, port);

    assert_eq!(filter.filter_port(port), FilterAction::Deny);
    assert_eq!(filter.filter_hostname(hostname), FilterAction::Deny);
    assert_eq!(filter.filter_address(&ip), FilterAction::Deny);
    assert_eq!(filter.filter_socket(&socket), FilterAction::Deny);
    assert_eq!(filter.filter_host(hostname, port), FilterAction::Deny);

    filter.set_mode(FilterMode::AllowList);

    assert_eq!(filter.filter_port(port), FilterAction::Allow);
    assert_eq!(filter.filter_hostname(hostname), FilterAction::Allow);
    assert_eq!(filter.filter_address(&ip), FilterAction::Allow);
    assert_eq!(filter.filter_socket(&socket), FilterAction::Allow);
    assert_eq!(filter.filter_host(hostname, port), FilterAction::Allow);
}
