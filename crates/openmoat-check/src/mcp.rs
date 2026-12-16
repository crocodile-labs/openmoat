//! The program an MCP server definition starts, seen through OpenMoat's own
//! wrap: a definition `openmoat mcp wrap` rewrote starts the proxy, and the
//! command after its `--` is the server's.

use std::path::Path;

use openmoat_hosts::McpCommandForm;
use openmoat_hosts::read::command_parts;
use serde_json::Value;

/// The original command and arguments of a wrapped definition that starts
/// `command` with `args`; `None` when it is not wrapped.
#[must_use]
pub fn unwrapped(command: &str, args: &[String]) -> Option<(String, Vec<String>)> {
    let program = Path::new(command).file_stem()?.to_str()?;
    // `moat` is the name a wrap made before the rename wrote.
    if !matches!(program, "openmoat" | "moat") || args.get(..2)? != ["mcp", "proxy"] {
        return None;
    }
    let split = args.iter().position(|a| a == "--")?;
    let (first, rest) = args.get(split + 1..)?.split_first()?;
    Some((first.clone(), rest.to_vec()))
}

/// The command line `entry`, a definition in `form`, starts its server with:
/// the original one of a wrapped definition. `None` when it starts no local
/// program.
#[must_use]
pub fn server_command(entry: &Value, form: McpCommandForm) -> Option<Vec<String>> {
    let (command, args) = command_parts(entry, form)?;
    let (program, rest) = unwrapped(&command, &args).unwrap_or((command, args));
    Some(std::iter::once(program).chain(rest).collect())
}
