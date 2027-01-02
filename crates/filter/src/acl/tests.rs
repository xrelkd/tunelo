use std::net::{IpAddr, Ipv4Addr, Ipv6Addr, SocketAddr};

use tunelo_base::HostAddress;

use super::{AclFilter, AclMatcher, AclRule, IpCidr};
use crate::{FilterAction, HostFilter};

#[test]
fn parse_client_matchers() {
    assert_eq!(
        AclMatcher::parse_client("127.0.0.1").unwrap(),
        AclMatcher::Ip(IpAddr::V4(Ipv4Addr::LOCALHOST))
    );
    assert_eq!(
        AclMatcher::parse_client("192.168.1.0/24").unwrap(),
        AclMatcher::Cidr("192.168.1.0/24".parse::<IpCidr>().unwrap())
    );
    assert_eq!(
        AclMatcher::parse_client("::1/128").unwrap(),
        AclMatcher::Cidr("::1/128".parse::<IpCidr>().unwrap())
    );

    let err = AclMatcher::parse_client("localhost").unwrap_err();
    assert!(err.contains("expected an IP address or CIDR range"));
    let err = AclMatcher::parse_client("port:22").unwrap_err();
    assert!(err.contains("port rules are not allowed"));
}

#[test]
fn parse_destination_matchers() {
    assert_eq!(
        AclMatcher::parse_destination("127.0.0.0/8").unwrap(),
        AclMatcher::Cidr("127.0.0.0/8".parse::<IpCidr>().unwrap())
    );
    assert_eq!(
        AclMatcher::parse_destination("127.0.0.1:8080").unwrap(),
        AclMatcher::Socket(SocketAddr::from(([127, 0, 0, 1], 8080)))
    );
    assert_eq!(AclMatcher::parse_destination("port:443").unwrap(), AclMatcher::Port(443));
    assert_eq!(
        AclMatcher::parse_destination("*.Internal.Example").unwrap(),
        AclMatcher::DomainWildcard("internal.example".to_owned())
    );
    assert_eq!(
        AclMatcher::parse_destination("LOCALHOST").unwrap(),
        AclMatcher::Domain("localhost".to_owned())
    );
}

#[test]
fn cidr_matching_v4_and_v6() {
    let v4: IpCidr = "192.168.1.0/24".parse().unwrap();
    assert!(v4.contains(IpAddr::V4(Ipv4Addr::new(192, 168, 1, 42))));
    assert!(!v4.contains(IpAddr::V4(Ipv4Addr::new(192, 168, 2, 1))));
    assert!(!v4.contains(IpAddr::V6(Ipv6Addr::LOCALHOST)));

    let v6: IpCidr = "2001:db8::/32".parse().unwrap();
    assert!(v6.contains("2001:db8::1".parse::<IpAddr>().unwrap()));
    assert!(!v6.contains("2001:db9::1".parse::<IpAddr>().unwrap()));
}

#[test]
fn ordered_first_match_wins() {
    let filter = AclFilter::new(
        FilterAction::Deny,
        vec![
            AclRule::new(FilterAction::Deny, AclMatcher::parse_client("127.0.0.1").unwrap()),
            AclRule::new(FilterAction::Allow, AclMatcher::parse_client("127.0.0.0/8").unwrap()),
        ],
    );

    // First rule matches localhost => deny, even though second would allow.
    assert_eq!(filter.check_client_ip(IpAddr::V4(Ipv4Addr::LOCALHOST)), FilterAction::Deny);
    // Second rule matches.
    assert_eq!(
        filter.check_client_ip(IpAddr::V4(Ipv4Addr::new(127, 0, 0, 2))),
        FilterAction::Allow
    );
    // No match => default deny.
    assert_eq!(filter.check_client_ip(IpAddr::V4(Ipv4Addr::new(10, 0, 0, 1))), FilterAction::Deny);
}

#[test]
fn default_allow_when_no_rules_match() {
    let filter = AclFilter::new(
        FilterAction::Allow,
        vec![AclRule::new(FilterAction::Deny, AclMatcher::parse_destination("localhost").unwrap())],
    );
    assert_eq!(filter.filter_host("localhost", 80), FilterAction::Deny);
    assert_eq!(filter.filter_host("example.com", 80), FilterAction::Allow);
}

#[test]
fn destination_matches_domain_ip_port_and_socket() {
    let filter = AclFilter::new(
        FilterAction::Allow,
        vec![
            AclRule::new(FilterAction::Deny, AclMatcher::parse_destination("127.0.0.0/8").unwrap()),
            AclRule::new(FilterAction::Deny, AclMatcher::parse_destination("::1/128").unwrap()),
            AclRule::new(FilterAction::Deny, AclMatcher::parse_destination("localhost").unwrap()),
            AclRule::new(
                FilterAction::Deny,
                AclMatcher::parse_destination("*.internal.example").unwrap(),
            ),
            AclRule::new(FilterAction::Deny, AclMatcher::parse_destination("port:25").unwrap()),
            AclRule::new(
                FilterAction::Deny,
                AclMatcher::parse_destination("10.0.0.1:8080").unwrap(),
            ),
        ],
    );

    assert_eq!(filter.filter_hostname("localhost"), FilterAction::Deny);
    assert_eq!(filter.filter_host("api.internal.example", 443), FilterAction::Deny);
    assert_eq!(filter.filter_host("internal.example", 443), FilterAction::Deny);
    assert_eq!(filter.filter_host("example.com", 25), FilterAction::Deny);
    assert_eq!(filter.filter_address(&IpAddr::V4(Ipv4Addr::LOCALHOST)), FilterAction::Deny);
    assert_eq!(filter.filter_socket(&SocketAddr::from(([10, 0, 0, 1], 8080))), FilterAction::Deny);
    assert_eq!(filter.filter_socket(&SocketAddr::from(([10, 0, 0, 1], 8081))), FilterAction::Allow);

    let host_addr = HostAddress::DomainName { host: "ok.example".to_owned(), port: 443 };
    assert_eq!(filter.filter_host_address(&host_addr), FilterAction::Allow);
}
