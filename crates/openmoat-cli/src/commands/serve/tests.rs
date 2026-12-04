//! What the binary adds to `openmoat-api`'s request path (whose own tests
//! cover the checks, the token on every API path and the headers): where it
//! may listen, the token, and the link.

use std::net::SocketAddr;

use super::token::Token;
use super::{address, link};

#[test]
fn only_127_0_0_1_and_ipv6_loopback_are_listened_on() {
    for ok in ["127.0.0.1:0", "127.0.0.1:8080", "[::1]:0"] {
        let addr: SocketAddr = ok.parse().unwrap();
        assert_eq!(address::check(addr).unwrap(), addr, "{ok}");
    }
    for refused in [
        "0.0.0.0:0",
        "[::]:0",
        "127.0.0.2:0",
        "192.168.1.10:8080",
        "10.0.0.1:0",
        "[::ffff:127.0.0.1]:0",
        "[fe80::1]:0",
    ] {
        let error = address::check(refused.parse().unwrap()).unwrap_err();
        assert!(
            error.to_string().contains("127.0.0.1 or [::1] only"),
            "{refused}"
        );
    }
}

#[test]
fn a_token_is_32_random_bytes_as_hex_and_matches_only_itself() {
    let a = Token::generate().unwrap();
    let b = Token::generate().unwrap();
    assert_eq!(a.as_str().len(), 64);
    assert!(a.as_str().bytes().all(|c| c.is_ascii_hexdigit()));
    assert_ne!(a.as_str(), b.as_str());
    assert!(a.matches(a.as_str()));
    assert!(!a.matches(b.as_str()));
    assert!(!a.matches(""));
    assert!(!a.matches(&a.as_str()[..63]));
    assert!(!a.matches(&format!("{}0", a.as_str())));
    assert_eq!(format!("{a:?}"), "Token(..)");
}

/// The token travels in the fragment, which a browser never sends to a
/// server, in a `Referer` or to the opener's command line.
#[test]
fn the_link_carries_the_token_in_its_fragment() {
    let token = Token::fixed(&[0xab; 32]);
    let addr: SocketAddr = "127.0.0.1:4100".parse().unwrap();
    assert_eq!(
        link(addr, &token),
        format!("http://127.0.0.1:4100/#token={}", "ab".repeat(32))
    );
}
