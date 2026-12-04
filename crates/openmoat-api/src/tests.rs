//! The whole request path (`answer`): the checks before anything is read,
//! the token on every API path, the routes and their parameters, and the
//! headers on every response. Named in `docs/THREAT_MODEL.md`'s local console
//! section.

use openmoat_protocol::OrgKey;

use crate::route::{self, Endpoint, Route};
use crate::views::tests::fixture;
use crate::{Api, Response, http};

const PORT: u16 = 41_234;

fn token() -> String {
    "ab".repeat(32)
}

/// The answer to `head`, which must be complete.
fn answer(head: &str) -> Response {
    let api = Api::new(OrgKey::new(&[3; 32]), false);
    let t = token();
    let ok = |given: &str| given == t;
    crate::answer(head.as_bytes(), PORT, &ok, &api, &fixture()).expect("a complete head")
}

fn get(target: &str, headers: &str) -> String {
    format!("GET {target} HTTP/1.1\r\nHost: 127.0.0.1:{PORT}\r\n{headers}\r\n")
}

fn bearer() -> String {
    format!("Authorization: Bearer {}\r\n", token())
}

fn body(response: &Response) -> String {
    String::from_utf8_lossy(&response.body).into_owned()
}

fn wire(response: &Response) -> String {
    let mut out = Vec::new();
    response.write_to(&mut out).unwrap();
    String::from_utf8(out).unwrap()
}

#[test]
fn every_api_path_needs_the_bearer_token() {
    for target in [
        "/api/v1/inbox",
        "/api/v1/decisions",
        "/api/v1/nope",
        "/api/",
        "/api",
    ] {
        assert_eq!(answer(&get(target, "")).status, 401, "{target}");
        let wrong = format!("Authorization: Bearer {}\r\n", "cd".repeat(32));
        assert_eq!(answer(&get(target, &wrong)).status, 401, "{target}");
        let basic = "Authorization: Basic YWI6Y2Q=\r\n";
        assert_eq!(answer(&get(target, basic)).status, 401, "{target}");
    }
    assert_eq!(answer(&get("/api/v1/inbox", &bearer())).status, 200);
}

#[test]
fn a_token_in_the_address_is_refused() {
    let target = format!("/api/v1/inbox?token={}", token());
    let response = answer(&get(&target, &bearer()));
    assert_eq!(response.status, 400);
    assert!(body(&response).contains("Authorization header"));
}

#[test]
fn a_401_names_no_token_and_says_where_it_is() {
    let refused = answer(&get("/api/v1/inbox", ""));
    assert!(!body(&refused).contains(&token()));
    assert!(body(&refused).contains("`openmoat serve` opened"));
    assert!(wire(&refused).contains("WWW-Authenticate: Bearer\r\n"));
}

#[test]
fn the_console_files_need_no_token_but_pass_every_other_check() {
    assert_eq!(answer(&get("/", "")).status, 200);
    assert_eq!(answer(&get("/sessions/abc", "")).status, 200);
    assert!(answer(&get("/", "")).content_type.starts_with("text/html"));
    assert_eq!(answer(&get("/assets/none.js", "")).status, 404);
    let rebound = format!("GET / HTTP/1.1\r\nHost: evil.example:{PORT}\r\n\r\n");
    assert_eq!(answer(&rebound).status, 403);
}

/// DNS rebinding: a page on `evil.example` that makes its name resolve to
/// 127.0.0.1 sends its own name as the `Host`.
#[test]
fn a_host_header_that_is_not_a_loopback_name_of_this_port_is_refused() {
    let b = bearer();
    for host in [
        format!("evil.example:{PORT}"),
        "evil.example".to_owned(),
        "127.0.0.1".to_owned(),
        format!("127.0.0.1:{}", PORT + 1),
        format!("127.0.0.2:{PORT}"),
        format!("localhost.evil.example:{PORT}"),
        format!("0.0.0.0:{PORT}"),
    ] {
        let head = format!("GET /api/v1/inbox HTTP/1.1\r\nHost: {host}\r\n{b}\r\n");
        assert_eq!(answer(&head).status, 403, "{host}");
    }
    let none = format!("GET /api/v1/inbox HTTP/1.1\r\n{b}\r\n");
    assert_eq!(answer(&none).status, 403);
    for host in [
        format!("127.0.0.1:{PORT}"),
        format!("localhost:{PORT}"),
        format!("LocalHost:{PORT}"),
        format!("[::1]:{PORT}"),
    ] {
        let head = format!("GET /api/v1/inbox HTTP/1.1\r\nHost: {host}\r\n{b}\r\n");
        assert_eq!(answer(&head).status, 200, "{host}");
    }
    let twice = format!(
        "GET /api/v1/inbox HTTP/1.1\r\nHost: 127.0.0.1:{PORT}\r\nHost: evil.example\r\n{b}\r\n"
    );
    assert_eq!(answer(&twice).status, 400);
}

#[test]
fn port_80_also_takes_the_bare_names() {
    assert!(http::host_names(80).contains(&"localhost".to_owned()));
    assert!(!http::host_names(8080).contains(&"localhost".to_owned()));
}

/// CSRF and a malicious page in another tab: refused by `Origin` and
/// `Sec-Fetch-Site`, even with the token.
#[test]
fn a_request_from_another_site_is_refused_even_with_the_token() {
    let b = bearer();
    for header in [
        "Origin: http://evil.example\r\n".to_owned(),
        "Origin: null\r\n".to_owned(),
        format!("Origin: https://127.0.0.1:{PORT}\r\n"),
        format!("Origin: http://127.0.0.1:{}\r\n", PORT + 1),
        "Sec-Fetch-Site: cross-site\r\n".to_owned(),
        "Sec-Fetch-Site: same-site\r\n".to_owned(),
    ] {
        let head = get("/api/v1/inbox", &format!("{header}{b}"));
        assert_eq!(answer(&head).status, 403, "{header}");
    }
    for header in [
        format!("Origin: http://127.0.0.1:{PORT}\r\n"),
        "Sec-Fetch-Site: same-origin\r\n".to_owned(),
        "Sec-Fetch-Site: none\r\n".to_owned(),
    ] {
        let head = get("/api/v1/inbox", &format!("{header}{b}"));
        assert_eq!(answer(&head).status, 200, "{header}");
    }
}

#[test]
fn only_a_get_without_a_body_is_served() {
    let b = bearer();
    for method in ["POST", "PUT", "DELETE", "PATCH", "OPTIONS", "HEAD"] {
        let head =
            format!("{method} /api/v1/approvals HTTP/1.1\r\nHost: 127.0.0.1:{PORT}\r\n{b}\r\n");
        let refused = answer(&head);
        assert_eq!(refused.status, 405, "{method}");
        assert!(wire(&refused).contains("Allow: GET\r\n"));
    }
    let with_body = get("/api/v1/inbox", &format!("Content-Length: 4\r\n{b}"));
    assert_eq!(answer(&with_body).status, 400);
    let chunked = get(
        "/api/v1/inbox",
        &format!("Transfer-Encoding: chunked\r\n{b}"),
    );
    assert_eq!(answer(&chunked).status, 400);
}

#[test]
fn a_malformed_or_partial_head_is_refused_or_waited_for() {
    let api = Api::new(OrgKey::new(&[3; 32]), false);
    let partial = crate::answer(
        b"GET / HTTP/1.1\r\nHost: 127",
        PORT,
        &|_| true,
        &api,
        &fixture(),
    );
    assert!(partial.is_none());
    assert_eq!(answer("GET\x01 / HTTP/1.1\r\n\r\n").status, 400);
    for query in ["a=%zz", "a=%2", "a=%+1", "a=1&a=2", "a=%ff%fe"] {
        let head = get(&format!("/api/v1/inbox?{query}"), &bearer());
        assert_eq!(answer(&head).status, 400, "{query}");
    }
    let twice = get("/api/v1/inbox", &format!("{}{}", bearer(), bearer()));
    assert_eq!(answer(&twice).status, 400);
}

#[test]
fn unknown_paths_and_parameters_are_refused_before_anything_is_read() {
    let b = bearer();
    for target in [
        "/api/v1/admin",
        "/api/v1/",
        "/api/v2/inbox",
        "/api/status",
        "/api/v1/machines/Local",
        "/api/v1/sessions/xyz",
        "/api/v1/inbox/1",
        "/../etc/passwd.txt",
        "/assets/.hidden.js",
    ] {
        assert_eq!(answer(&get(target, &b)).status, 404, "{target}");
    }
    for target in [
        "/api/v1/inbox?x=1",
        "/api/v1/analytics?range=1y",
        "/api/v1/findings?view=mine",
        "/api/v1/findings?type=x",
        "/api/v1/machines?protection=x",
        "/api/v1/decisions?verdicts=maybe",
        "/api/v1/decisions?tools=x",
        "/api/v1/decisions?limit=0",
        "/api/v1/decisions?limit=201",
        "/api/v1/decisions?cursor=-1",
        "/api/v1/decisions?after=1&limit=5",
    ] {
        let response = answer(&get(target, &b));
        assert_eq!(response.status, 400, "{target}: {}", body(&response));
    }
    let long = format!("/api/v1/search?q={}", "a".repeat(201));
    assert_eq!(answer(&get(&long, &b)).status, 400);
}

#[test]
fn endpoints_take_their_parameters() {
    let parse = |target: &str| {
        let head = get(target, "");
        let req = http::parse(head.as_bytes()).unwrap().unwrap();
        route::route(&req).unwrap()
    };
    let Route::Api(Endpoint::Decisions {
        filter,
        cursor,
        limit,
    }) = parse("/api/v1/decisions?verdicts=deny,review,deny&tools=file&cursor=9&limit=5")
    else {
        panic!("not decisions");
    };
    assert_eq!(filter.verdicts.len(), 2);
    assert_eq!(filter.tools, route::ToolFilter::File);
    assert_eq!((cursor, limit), (Some(9), 5));
    assert!(matches!(
        parse("/api/v1/decisions?after=3"),
        Route::Api(Endpoint::DecisionsAfter { after: 3, .. })
    ));
    assert!(matches!(
        parse("/api/v1/search?q=a%20b"),
        Route::Api(Endpoint::Search(q)) if q == "a b"
    ));
    assert_eq!(
        parse("/machines/local"),
        Route::Asset("index.html".to_owned())
    );
    assert_eq!(
        parse("/assets/index-1a2b.js"),
        Route::Asset("assets/index-1a2b.js".to_owned())
    );
}

#[test]
fn an_unknown_id_is_404() {
    let b = bearer();
    assert_eq!(answer(&get("/api/v1/machines/other", &b)).status, 404);
    let session = format!("/api/v1/sessions/{}", "0".repeat(64));
    assert_eq!(answer(&get(&session, &b)).status, 404);
}

#[test]
fn every_response_carries_the_strict_headers_and_no_cookie_or_cors() {
    for response in [
        answer(&get("/", "")),
        answer(&get("/api/v1/inbox", &bearer())),
        answer(&get("/api/v1/inbox", "")),
    ] {
        let text = wire(&response);
        for header in [
            "Content-Security-Policy: default-src 'none'; script-src 'self'; style-src 'self'; \
             font-src 'self'; img-src 'self'; connect-src 'self'; base-uri 'none'; \
             form-action 'none'; frame-ancestors 'none'\r\n",
            "Cache-Control: no-store\r\n",
            "Referrer-Policy: no-referrer\r\n",
            "X-Content-Type-Options: nosniff\r\n",
            "X-Frame-Options: DENY\r\n",
            "Cross-Origin-Resource-Policy: same-origin\r\n",
            "Connection: close\r\n",
        ] {
            assert!(text.contains(header), "{header}");
        }
        let lower = text.to_ascii_lowercase();
        assert!(!lower.contains("set-cookie"));
        assert!(!lower.contains("access-control-"));
    }
}
