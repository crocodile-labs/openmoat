//! The local console's request path (`openmoat-api`, ADR-157): any bytes as
//! a request head to `openmoat serve`.
//!
//! - parsing the head, the query and the route must report errors and never
//!   panic;
//! - a request without the right `Host` is never answered 200, and no API
//!   path is answered 200 without the token;
//! - the whole answer, every endpoint with whatever parameters it accepted,
//!   over an empty machine, never panics and always carries the security
//!   headers.

#![no_main]

use libfuzzer_sys::fuzz_target;
use openmoat_api::facts::{Facts, Source, SourceError};
use openmoat_api::{Api, Route, http, route};
use openmoat_audit::Event;
use openmoat_protocol::OrgKey;

const PORT: u16 = 41_234;
const TOKEN: &str = "abababababababababababababababababababababababababababababababab";

/// A machine with nothing on it.
struct Empty;

impl Source for Empty {
    fn now_ms(&self) -> i64 {
        1_796_385_600_000
    }
    fn facts(&self) -> Result<Facts, SourceError> {
        Ok(Facts::default())
    }
    fn since(&self, _: i64) -> Result<Vec<Event>, SourceError> {
        Ok(Vec::new())
    }
    fn before(&self, _: Option<i64>, _: usize) -> Result<Vec<Event>, SourceError> {
        Ok(Vec::new())
    }
    fn after(&self, _: i64, _: usize) -> Result<Vec<Event>, SourceError> {
        Ok(Vec::new())
    }
}

fuzz_target!(|bytes: &[u8]| {
    if let Ok(text) = std::str::from_utf8(bytes) {
        let _ = http::parse_query(text);
    }
    let Ok(Some(req)) = http::parse(bytes) else {
        return;
    };
    let _ = route::route(&req);
    let api = Api::new(OrgKey::new(&[1; 32]), false);
    let ok = |given: &str| given == TOKEN;
    let response = openmoat_api::respond(&req, PORT, &ok, &api, &Empty);
    let mut wire = Vec::new();
    response.write_to(&mut wire).unwrap();
    let wire = String::from_utf8_lossy(&wire);
    assert!(wire.contains("Content-Security-Policy: default-src 'none'"));
    assert!(!wire.to_ascii_lowercase().contains("access-control-"));
    if response.status == 200 {
        assert!(http::check(&req, PORT).is_ok(), "answered a request the checks refuse");
        if let Ok(Route::Api(_)) = route::route(&req) {
            assert_eq!(req.bearer(), Some(TOKEN), "answered the API without the token");
        }
    }
});
