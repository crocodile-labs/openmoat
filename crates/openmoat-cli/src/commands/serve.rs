//! `openmoat serve` (ADR-066, ADR-157): the local console, this machine's
//! decisions, sessions, agents, approvals and policy, in a browser on this
//! machine.
//!
//! It listens on 127.0.0.1 or `::1` only ([`address`]), makes a token for the
//! run ([`token`]) and opens the console with it ([`open`]). Each request is
//! answered by `openmoat-api`: the console's files, embedded in the binary,
//! need no token; every API path needs it, after the `Host`, `Origin` and
//! `Sec-Fetch-Site` checks. The data is read from this machine ([`source`]):
//! the audit log opened read-only, and the readers `openmoat inventory`
//! uses. Metadata only unless the person passes `--full-text`; no path
//! changes anything. A person starts it at a terminal: an agent is refused
//! here, as for the other person-only commands, and denied by the policy
//! before it runs (`kernel-self`).

mod address;
mod open;
mod source;
mod token;

#[cfg(test)]
mod tests;

use std::io::{self, Read as _, Write as _};
use std::net::{SocketAddr, TcpListener, TcpStream};
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::Duration;

use anyhow::{Context as _, Result, bail};
use openmoat_api::{Api, ApiError, MAX_HEAD, Response};
use openmoat_protocol::OrgKey;

use self::source::LocalSource;
use self::token::Token;
use crate::cli::ServeArgs;
use crate::exit::Code;
use crate::home::Home;

/// How long one connection may take to send its request and read the answer.
const TIMEOUT: Duration = Duration::from_secs(5);

/// The most connections answered at once; more are closed unanswered.
const MAX_CONNECTIONS: usize = 8;

/// One run's server state.
struct Server {
    token: Token,
    port: u16,
    open: AtomicUsize,
    api: Api,
    source: LocalSource,
}

pub fn run(args: &ServeArgs) -> Result<Code> {
    crate::terminal::refuse_agent("openmoat serve")?;
    if !crate::terminal::interactive() {
        bail!(
            "`openmoat serve` must be run by a person in a terminal, not from a hook or \
             script: its link opens the audit log to whoever holds it"
        );
    }
    let listen = address::check(args.listen)?;
    let home = Home::locate()?;
    // Refuse to start where there is nothing to show.
    home.open_audit()?;
    let binary = crate::install::hook_binary()?;
    let token = Token::generate()?;
    let api = Api::new(run_key()?, args.full_text);
    let listener = TcpListener::bind(listen).with_context(|| format!("listening on {listen}"))?;
    let addr = listener
        .local_addr()
        .context("reading the listening address")?;
    open::sweep(&home);
    let link = link(addr, &token);
    // The redirect file's name is on the opener's command line, which every
    // user can read: its own random name, nothing of the token.
    let opened = !args.no_open && open::open(&home, &link, Token::generate()?.as_str());
    let server = Arc::new(Server {
        token,
        port: addr.port(),
        open: AtomicUsize::new(0),
        api,
        source: LocalSource::new(home, binary),
    });
    let mut stdout = io::stdout().lock();
    writeln!(
        stdout,
        "openmoat serve: the local console, on this machine only{}. {}\n  {link}\n\
         The link works until this stops (Ctrl-C). Anyone holding it can read this \
         machine's decisions{}; do not share it.{}",
        if args.full_text {
            ", with each call's text"
        } else {
            ", metadata only"
        },
        if opened {
            "Opened in your browser:"
        } else {
            "Open"
        },
        if args.full_text {
            " and what each call did"
        } else {
            ""
        },
        if openmoat_api::assets::embedded() {
            ""
        } else {
            "\nThis build has no console files; the link shows how to build them."
        },
    )?;
    stdout.flush()?;
    drop(stdout);
    for stream in listener.incoming() {
        match stream {
            Ok(stream) => accept(&server, stream),
            Err(error) => eprintln!("openmoat serve: accepting a connection: {error}"),
        }
    }
    Ok(Code::Ok)
}

/// The key this run's keyed hashes are made under: random, held only in
/// memory, so a hash the console shows means nothing after the run.
fn run_key() -> Result<OrgKey> {
    let mut raw = zeroize::Zeroizing::new([0u8; OrgKey::LEN]);
    getrandom::fill(raw.as_mut_slice())
        .map_err(|e| anyhow::Error::msg(e.to_string()))
        .context("reading random bytes for the console's hash key")?;
    Ok(OrgKey::new(&raw))
}

/// The link printed at start: the token in the fragment, which the browser
/// keeps to itself.
fn link(addr: SocketAddr, token: &Token) -> String {
    format!("http://{addr}/#token={}", token.as_str())
}

/// Answer `stream` on a thread of its own, unless [`MAX_CONNECTIONS`] are
/// open already or the peer is not on loopback.
fn accept(server: &Arc<Server>, stream: TcpStream) {
    let local = stream.peer_addr().is_ok_and(|peer| peer.ip().is_loopback());
    if !local || server.open.fetch_add(1, Ordering::SeqCst) >= MAX_CONNECTIONS {
        if local {
            server.open.fetch_sub(1, Ordering::SeqCst);
        }
        return;
    }
    let server = Arc::clone(server);
    std::thread::spawn(move || {
        if let Err(error) = server.connection(stream) {
            eprintln!("openmoat serve: {error:#}");
        }
        server.open.fetch_sub(1, Ordering::SeqCst);
    });
}

impl Server {
    /// Read one request from `stream` and write its answer.
    fn connection(&self, mut stream: TcpStream) -> Result<()> {
        stream.set_read_timeout(Some(TIMEOUT))?;
        stream.set_write_timeout(Some(TIMEOUT))?;
        let mut head = Vec::with_capacity(1024);
        let mut chunk = [0u8; 1024];
        let response = loop {
            let n = match stream.read(&mut chunk) {
                Ok(0) => return Ok(()),
                Ok(n) => n,
                Err(e)
                    if matches!(
                        e.kind(),
                        io::ErrorKind::WouldBlock | io::ErrorKind::TimedOut
                    ) =>
                {
                    break Response::error(ApiError::RequestTimeout, "the request took too long");
                }
                Err(e) => return Err(e).context("reading a request"),
            };
            head.extend_from_slice(chunk.get(..n).unwrap_or_default());
            if let Some(response) = self.answer(&head) {
                break response;
            }
            if head.len() >= MAX_HEAD {
                break Response::error(ApiError::HeadTooLarge, "the request head is too long");
            }
        };
        if matches!(response.status, 401 | 403) {
            eprintln!(
                "openmoat serve: refused a request ({}): {}",
                response.status,
                String::from_utf8_lossy(&response.body).trim()
            );
        }
        response.write_to(&mut stream).context("writing a response")
    }

    /// The answer to the request head in `head`; `None` while it is
    /// incomplete.
    fn answer(&self, head: &[u8]) -> Option<Response> {
        let token_ok = |given: &str| self.token.matches(given);
        openmoat_api::answer(head, self.port, &token_ok, &self.api, &self.source)
    }
}
