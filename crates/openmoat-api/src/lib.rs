//! `openmoat-api`: the local console's HTTP API (ADR-157), what `openmoat
//! serve` answers on 127.0.0.1 for this machine.
//!
//! - [`http`]: the request head, the checks every request passes before
//!   anything is read (`Host` against DNS rebinding, `Origin` and
//!   `Sec-Fetch-Site` against other sites, `GET` only), and the response
//!   with its headers (a strict Content Security Policy, no CORS, no cookie).
//! - [`route`]: the console's files, or one endpoint under `/api/v1/` with
//!   its parameters read and checked.
//! - [`views`]: each endpoint's answer, in the shapes of the console's
//!   `ConsoleData` ([`model`]), built from a [`facts::Source`] the caller
//!   fills from this machine's audit log, inventory, approvals, policy and
//!   MCP pins.
//! - [`assets`]: the console's files, embedded at build time.
//!
//! **Metadata only by default**, as Cloud: a call, a session and an MCP
//! server are keyed hashes of `openmoat-protocol`'s shape under a key made
//! for the run; the call's masked text and the servers' names only when the
//! person ran `openmoat serve --full-text`. **Read-only**: no endpoint
//! changes anything; answering a held call from the browser is not offered.
//!
//! This crate opens no file and no socket, and prints nothing; the
//! `openmoat` binary does that (`commands/serve.rs`).

#![warn(clippy::print_stdout, clippy::print_stderr)]

pub mod assets;
pub mod error;
pub mod facts;
pub mod http;
pub mod model;
pub mod route;
pub mod views;

#[cfg(test)]
mod openapi;
#[cfg(test)]
mod tests;

pub use error::ApiError;
pub use facts::{Facts, Source, SourceError};
pub use http::{MAX_HEAD, Request, Response};
pub use route::{Endpoint, Route};
pub use views::Api;

/// The answer to the request head in `head` for a server on `port`;
/// `None` while the head is incomplete. Nothing is read for a request
/// before it passes [`http::check`], and nothing under `/api/` before
/// `token_ok` accepts its bearer token.
pub fn answer(
    head: &[u8],
    port: u16,
    token_ok: &dyn Fn(&str) -> bool,
    api: &Api,
    source: &dyn Source,
) -> Option<Response> {
    let req = match http::parse(head) {
        Ok(Some(req)) => req,
        Ok(None) => return None,
        Err(response) => return Some(response),
    };
    Some(respond(&req, port, token_ok, api, source))
}

/// The answer to one parsed request.
pub fn respond(
    req: &Request,
    port: u16,
    token_ok: &dyn Fn(&str) -> bool,
    api: &Api,
    source: &dyn Source,
) -> Response {
    if let Err(response) = http::check(req, port) {
        return response;
    }
    // Every API path needs the token before anything about it is said.
    let api_path = req.path == "/api" || req.path.starts_with("/api/");
    if api_path && !req.bearer().is_some_and(token_ok) {
        return Response::unauthorized();
    }
    match route::route(req) {
        Err(response) => response,
        Ok(Route::Asset(path)) => assets::file(&path),
        Ok(Route::Api(endpoint)) => api.answer(&endpoint, source),
    }
}
