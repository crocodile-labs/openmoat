//! One request as `openmoat serve` reads it, the checks every request
//! passes before anything is read for it, and the response with the headers
//! every one carries (ADR-066, ADR-157):
//!
//! - the `Host` header names this server by a loopback name and port (DNS
//!   rebinding: a rebound page sends its own name);
//! - a browser's `Origin` and `Sec-Fetch-Site` say this site or none
//!   (another page's requests, CSRF);
//! - only `GET`, with no body; a header that decides any of this, or a query
//!   parameter, given twice is refused, so no request reads two ways.
//!
//! The token is checked per route ([`crate::route`]): the console's files
//! are public code and need none; every API path needs it, in
//! `Authorization: Bearer`, never in the address.

use std::io::{self, Write};

use crate::error::ApiError;

/// The longest request head read; a longer one gets 431.
pub const MAX_HEAD: usize = 8 * 1024;

/// The most headers a request may have.
const MAX_HEADERS: usize = 48;

/// A parsed request head.
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct Request {
    pub method: String,
    /// The path, without the query.
    pub path: String,
    /// The query's parameters, percent-decoded, each name once.
    pub query: Vec<(String, String)>,
    host: Option<String>,
    origin: Option<String>,
    fetch_site: Option<String>,
    authorization: Option<String>,
    has_body: bool,
}

impl Request {
    /// The value of query parameter `name`.
    pub fn param(&self, name: &str) -> Option<&str> {
        self.query
            .iter()
            .find(|(n, _)| n == name)
            .map(|(_, v)| v.as_str())
    }

    /// The token in `Authorization: Bearer <token>`, if one was sent.
    pub fn bearer(&self) -> Option<&str> {
        self.authorization
            .as_deref()
            .and_then(|a| a.strip_prefix("Bearer "))
    }
}

/// Parse the request head at the start of `buf`: `Ok(None)` while it is
/// incomplete, an error response when it is malformed.
pub fn parse(buf: &[u8]) -> Result<Option<Request>, Response> {
    let mut headers = [httparse::EMPTY_HEADER; MAX_HEADERS];
    let mut req = httparse::Request::new(&mut headers);
    match req.parse(buf) {
        Ok(httparse::Status::Complete(_)) => {}
        Ok(httparse::Status::Partial) => return Ok(None),
        Err(_) => return Err(Response::error(ApiError::BadRequest, "malformed request")),
    }
    let (Some(method), Some(target)) = (req.method, req.path) else {
        return Err(Response::error(ApiError::BadRequest, "malformed request"));
    };
    let (path, query) = target.split_once('?').unwrap_or((target, ""));
    let mut out = Request {
        method: method.to_owned(),
        path: path.to_owned(),
        query: parse_query(query)
            .ok_or_else(|| Response::error(ApiError::BadRequest, "malformed query"))?,
        ..Request::default()
    };
    for header in req.headers.iter() {
        let value = std::str::from_utf8(header.value)
            .map_err(|_| Response::error(ApiError::BadRequest, "a header that is not UTF-8"))?
            .trim()
            .to_owned();
        let slot = match header.name.to_ascii_lowercase().as_str() {
            "host" => &mut out.host,
            "origin" => &mut out.origin,
            "sec-fetch-site" => &mut out.fetch_site,
            "authorization" => &mut out.authorization,
            "content-length" => {
                out.has_body |= value != "0";
                continue;
            }
            "transfer-encoding" => {
                out.has_body = true;
                continue;
            }
            _ => continue,
        };
        // Two of one of these could be read two ways; refuse instead.
        if slot.replace(value).is_some() {
            return Err(Response::error(
                ApiError::BadRequest,
                "a header given twice",
            ));
        }
    }
    Ok(Some(out))
}

/// The `Host` header values a browser sends for this server: the loopback
/// names with `port`, and without it on port 80, where browsers leave it out.
#[must_use]
pub fn host_names(port: u16) -> Vec<String> {
    let names = ["127.0.0.1", "localhost", "[::1]"];
    let mut out: Vec<String> = names.iter().map(|n| format!("{n}:{port}")).collect();
    if port == 80 {
        out.extend(names.iter().map(|n| (*n).to_owned()));
    }
    out
}

/// Refuse `req` unless it is a `GET` with no body, for this server by a
/// loopback name on `port`, and not from another site.
pub fn check(req: &Request, port: u16) -> Result<(), Response> {
    let names = host_names(port);
    let ours = |host: &str| names.iter().any(|n| n.eq_ignore_ascii_case(host));
    if !req.host.as_deref().is_some_and(ours) {
        return Err(Response::error(
            ApiError::Forbidden,
            "the Host header does not name this server on 127.0.0.1",
        ));
    }
    if let Some(origin) = &req.origin {
        let host = origin.strip_prefix("http://").unwrap_or_default();
        if !ours(host) {
            return Err(Response::error(
                ApiError::Forbidden,
                "a request from another site",
            ));
        }
    }
    if let Some(site) = &req.fetch_site
        && !matches!(site.as_str(), "same-origin" | "none")
    {
        return Err(Response::error(
            ApiError::Forbidden,
            "a request from another site",
        ));
    }
    if req.method != "GET" {
        return Err(Response::error(
            ApiError::MethodNotAllowed,
            "read-only: only GET is served",
        ));
    }
    if req.has_body {
        return Err(Response::error(ApiError::BadRequest, "a GET with a body"));
    }
    Ok(())
}

/// `a=1&b=x%20y` as name and value pairs, `+` as a space; `None` on bad
/// percent-encoding, text that is not UTF-8, or a name given twice.
#[must_use]
pub fn parse_query(query: &str) -> Option<Vec<(String, String)>> {
    let mut out: Vec<(String, String)> = Vec::new();
    for pair in query.split('&').filter(|p| !p.is_empty()) {
        let (name, value) = pair.split_once('=').unwrap_or((pair, ""));
        let (name, value) = (decode(name)?, decode(value)?);
        if out.iter().any(|(n, _)| *n == name) {
            return None;
        }
        out.push((name, value));
    }
    Some(out)
}

fn decode(text: &str) -> Option<String> {
    let bytes = text.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while let Some(&b) = bytes.get(i) {
        match b {
            b'+' => out.push(b' '),
            b'%' => {
                let &[high, low] = bytes.get(i + 1..i + 3)? else {
                    return None;
                };
                let [high, low] = [high, low].map(|c| char::from(c).to_digit(16));
                out.push(u8::try_from(high? * 16 + low?).ok()?);
                i += 2;
            }
            _ => out.push(b),
        }
        i += 1;
    }
    String::from_utf8(out).ok()
}

/// Every response's security headers. The page may run only its own
/// scripts, load only its own styles and fonts, and talk only to this
/// server; no other site may frame it, read its responses (no CORS header
/// is ever sent) or receive its address (no referrer). No cookie is set.
pub const HEADERS: &str = "Cache-Control: no-store\r\n\
    Content-Security-Policy: default-src 'none'; script-src 'self'; style-src 'self'; \
    font-src 'self'; img-src 'self'; connect-src 'self'; base-uri 'none'; \
    form-action 'none'; frame-ancestors 'none'\r\n\
    X-Content-Type-Options: nosniff\r\n\
    Referrer-Policy: no-referrer\r\n\
    X-Frame-Options: DENY\r\n\
    Cross-Origin-Opener-Policy: same-origin\r\n\
    Cross-Origin-Resource-Policy: same-origin\r\n\
    Connection: close\r\n";

/// One response.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Response {
    pub status: u16,
    pub content_type: &'static str,
    pub body: Vec<u8>,
}

impl Response {
    #[must_use]
    pub fn new(status: u16, content_type: &'static str, body: impl Into<Vec<u8>>) -> Self {
        Self {
            status,
            content_type,
            body: body.into(),
        }
    }

    /// A JSON body.
    #[must_use]
    pub fn json(status: u16, value: &impl serde::Serialize) -> Self {
        match serde_json::to_vec(value) {
            Ok(body) => Self::new(status, "application/json", body),
            Err(_) => Self::error(ApiError::Server, "encoding the answer"),
        }
    }

    /// An error, as `{"error": code, "message": message}`, with the code's status.
    #[must_use]
    pub fn error(error: ApiError, message: &str) -> Self {
        let body = crate::model::ErrorBody {
            error: error.code().to_owned(),
            message: message.to_owned(),
        };
        let text = serde_json::to_vec(&body).unwrap_or_default();
        Self::new(error.status(), "application/json", text)
    }

    /// 401: the token is missing or wrong. Says nothing about what is there.
    #[must_use]
    pub fn unauthorized() -> Self {
        Self::error(
            ApiError::Unauthorised,
            "this needs the token from the link `openmoat serve` opened",
        )
    }

    pub fn write_to(&self, out: &mut impl Write) -> io::Result<()> {
        let extra = match self.status {
            401 => "WWW-Authenticate: Bearer\r\n",
            405 => "Allow: GET\r\n",
            _ => "",
        };
        write!(
            out,
            "HTTP/1.1 {} {}\r\nContent-Type: {}\r\nContent-Length: {}\r\n{HEADERS}{extra}\r\n",
            self.status,
            reason(self.status),
            self.content_type,
            self.body.len(),
        )?;
        out.write_all(&self.body)?;
        out.flush()
    }
}

fn reason(status: u16) -> &'static str {
    match status {
        200 => "OK",
        400 => "Bad Request",
        401 => "Unauthorized",
        403 => "Forbidden",
        404 => "Not Found",
        405 => "Method Not Allowed",
        408 => "Request Timeout",
        431 => "Request Header Fields Too Large",
        _ => "Internal Server Error",
    }
}
