//! The calls held for a remote answer, as the local web page lists them
//! (ADR-157): only requests signed with this machine's approval key, as
//! `openmoat approvals listen` sends only those. Reading changes nothing:
//! an unsigned or unreadable request is left for the listener to remove.

use super::{Settings, Store};
use crate::home::Home;
use crate::proxy_session::Key;

/// One held call.
#[derive(Debug, Clone)]
pub struct Pending {
    pub id: String,
    pub digest: String,
    pub host: String,
    pub session: String,
    pub tool: String,
    pub rules: Vec<String>,
    pub shown: String,
    pub cut: bool,
    pub redacted: bool,
    pub created_ms: i64,
    pub expires_ms: i64,
}

/// The connected channel's name and the signed requests on file; nothing
/// when no channel is connected or its settings do not verify.
pub fn pending(home: &Home) -> (Option<String>, Vec<Pending>) {
    let store = Store::of(home);
    if !store.connected() {
        return (None, Vec::new());
    }
    let Ok(key) = Key::load(&store.key_path()) else {
        return (None, Vec::new());
    };
    let Ok(settings) = Settings::load(&store.settings_path(), &key) else {
        return (None, Vec::new());
    };
    let held = store
        .requests()
        .unwrap_or_default()
        .into_iter()
        .filter_map(Result::ok)
        .filter(|r| r.verified(&key))
        .map(|r| Pending {
            id: r.id,
            digest: r.digest,
            host: r.host,
            session: r.session,
            tool: r.tool,
            rules: r.rules,
            shown: r.shown,
            cut: r.cut,
            redacted: r.redacted,
            created_ms: r.created_ms,
            expires_ms: r.expires_ms,
        })
        .collect();
    (Some(settings.channel), held)
}
