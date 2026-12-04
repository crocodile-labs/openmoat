//! `openmoat serve` grammar (ADR-066, ADR-157).

use std::net::SocketAddr;

use clap::Args;

#[derive(Debug, Args)]
pub struct ServeArgs {
    /// Address to listen on: `127.0.0.1:<port>` or `[::1]:<port>`, nothing else, so
    /// no other machine can reach it. Port 0, the default, takes a free one.
    #[arg(long, value_name = "ADDR", default_value = "127.0.0.1:0")]
    pub listen: SocketAddr,
    /// Show each call's text (masked as the audit log records it) and MCP servers'
    /// names. Without it the console shows metadata only, as OpenMoat Cloud does:
    /// each call, session and server as a keyed hash.
    #[arg(long)]
    pub full_text: bool,
    /// Print the link without opening the browser.
    #[arg(long)]
    pub no_open: bool,
}
