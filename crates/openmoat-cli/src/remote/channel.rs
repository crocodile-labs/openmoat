//! The contract between the channel-neutral core and a channel (ADR-078,
//! "Channel architecture"): the [`Channel`] trait a channel implements, the
//! [`Spec`] that describes it (its [`Capabilities`], credential and user id
//! shapes, and how to open it), and the [`Registry`] that lists every channel.
//! The core never names a channel; it reads all it needs here.

use std::collections::BTreeMap;
use std::time::Duration;

use anyhow::{Result, bail};
use zeroize::Zeroizing;

/// One secret value (a bot token, an app token), zeroed on drop.
pub type Credential = Zeroizing<String>;

/// A channel's secret fields ([`Field::secret`]) by key, kept owner-only in
/// `<channel>/credential`, never in a signed or readable settings file.
pub type Secrets = BTreeMap<String, Credential>;

/// A channel's other fields by key; signed with the approval key in the
/// channel's own settings.
pub type Options = BTreeMap<String, String>;

/// What a channel can do; the core shapes every message to fit it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Capabilities {
    /// A message can carry buttons, and the channel's server reports a press
    /// with the id of the account that pressed it.
    pub buttons: bool,
    /// The most bytes a button's data may hold. When OpenMoat's button data
    /// does not fit, the core falls back to reply codes, as without buttons.
    pub button_bytes: usize,
    /// The longest message text, in characters. At least [`MIN_TEXT`].
    pub max_text: usize,
    /// The longest a [`Channel::poll`] may wait on the channel's server for
    /// a reply (long polling), returning as soon as one arrives. Zero for a
    /// channel whose poll returns at once: the listener then polls it every
    /// few seconds ([`super::listen::run`]).
    pub poll_wait: std::time::Duration,
}

impl Capabilities {
    /// Whether prompts carry buttons: the channel has them and
    /// [`super::answer::BUTTON_LEN`] bytes fit in one. Otherwise the approver
    /// sends the reply code back as a message.
    pub fn uses_buttons(&self) -> bool {
        self.buttons && self.button_bytes >= super::answer::BUTTON_LEN
    }
}

/// The shortest message text a channel may allow: room for OpenMoat's own
/// framing, both reply codes and enough of the call to judge it.
pub const MIN_TEXT: usize = 1024;

/// One value `connect` takes for a channel, declared as data so one generic
/// prompt, one store and one check serve every channel.
#[derive(Debug, Clone, Copy)]
pub struct Field {
    /// The key it is kept under: lowercase letters, digits and `_`.
    pub key: &'static str,
    /// What the person is asked at the terminal.
    pub ask: &'static str,
    /// A secret: asked at the terminal or read from a file, never taken as a
    /// command-line argument, stored owner-only in [`Secrets`], never shown.
    pub secret: bool,
    /// Whether a value is acceptable; checked at `connect` and every load.
    pub valid: fn(&str) -> bool,
}

/// Everything the core knows about one channel. A channel's folder defines
/// one `pub const SPEC: Spec` and the registry lists it.
pub struct Spec {
    /// The channel's name in commands, settings, records and approver ids:
    /// lowercase letters, digits and `-`.
    pub name: &'static str,
    /// The name people read (`connect`'s output, help).
    pub title: &'static str,
    pub capabilities: Capabilities,
    /// The channel's server takes each held call whole, once, through
    /// [`Channel::relay`] (no prompt text, no buttons, no message per
    /// approver), and gives each answer back as a [`Relayed`] naming the
    /// request and the call's digest (ADR-181). The core checks that
    /// answer against the request it signed instead of a button's tag.
    pub relays: bool,
    /// What `connect` takes, secret or not, in the order it asks.
    pub fields: &'static [Field],
    /// What a user id on this channel looks like, for errors.
    pub user_id: &'static str,
    /// Whether text is a user id on this channel (without the `name:` prefix).
    pub valid_user: fn(&str) -> bool,
    /// The channel, ready to use with its checked secrets and options. No
    /// network I/O happens before a method is called.
    pub open: fn(&Secrets, &Options) -> Result<Box<dyn Channel>>,
    /// What the person does after `connect`, given the channel's account name.
    pub next_steps: fn(&str) -> String,
    /// How to revoke the credential after `disconnect`.
    pub revoke: &'static str,
    /// How many different approvers must approve one call when the channel
    /// is connected, until a person changes it (`openmoat approvals
    /// require`): 1, or 2 for four eyes (ADR-181). A deny from any one
    /// approver denies.
    pub approvals_needed: u8,
}

impl std::fmt::Debug for Spec {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Spec")
            .field("name", &self.name)
            .field("capabilities", &self.capabilities)
            .finish_non_exhaustive()
    }
}

/// One choice on a prompt: a button's label and its data.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Choice {
    pub label: &'static str,
    pub data: String,
}

/// A message to an approver, already shaped to the channel's capabilities.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Prompt {
    /// Plain text: no channel renders markup in it. Fits
    /// [`Capabilities::max_text`]; without buttons it ends with the reply codes.
    pub text: String,
    /// The buttons, approve first; empty when the channel takes reply codes.
    pub choices: Vec<Choice>,
}

/// What came back over the channel.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Reply {
    /// The sender's user id on this channel, as the channel's server gives it;
    /// the core qualifies it with the channel's name ([`approver_id`]).
    pub from: String,
    /// The sender's name for the listener's output, as the channel gives it.
    pub name: String,
    /// A pressed button's data; `None` for a message.
    pub button: Option<String>,
    /// A message's text; `None` for a button press.
    pub text: Option<String>,
    /// The channel's handle for answering this reply (a callback id).
    pub handle: String,
    /// On a channel that [relays](Spec::relays), the answer its
    /// server gave; `None` on every other channel.
    pub answer: Option<Relayed>,
}

/// An answer a relaying channel's server gave: which request, which call,
/// and the verdict. Worth nothing until the core finds the request it
/// signed under that id with that very digest.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Relayed {
    pub verdict: openmoat_protocol::approval::Verdict,
    pub id: String,
    pub digest: String,
}

/// A held call as the core hands it to a relaying channel (ADR-181): what
/// the guard signed in its request, and the call's action as the audit log
/// keeps it (masked), from which the channel makes the call's metadata.
#[derive(Debug, Clone, Copy)]
pub struct Held<'a> {
    pub id: &'a str,
    pub digest: &'a str,
    /// The agent's host id.
    pub host: &'a str,
    pub session: &'a str,
    pub rules: &'a [String],
    pub created_ms: i64,
    pub expires_ms: i64,
    /// What an approver is shown of the call, masked and cut by the guard;
    /// a channel sends it only where the machine sends full text.
    pub shown: &'a str,
    pub cut: bool,
    /// Only a deny counts for this call (the request's `deny_only`).
    pub deny_only: bool,
    /// The action, masked as the audit log keeps it; `None` in a request
    /// written before it was kept.
    pub action: Option<&'a serde_json::Value>,
}

/// A way to reach approvers. Only a channel does network I/O; the core
/// decides what is sent and what an answer means. `Send`: `listen` sends
/// from one thread and polls from another, each with its own channel.
pub trait Channel: Send {
    /// The account the credential belongs to (a bot's name), which also
    /// proves the credential works.
    fn account(&mut self) -> Result<String>;
    /// Send `prompt` to the user `to` (an id without the channel prefix).
    fn send(&mut self, to: &str, prompt: &Prompt) -> Result<()>;
    /// Send plain `text`, no buttons, to `to`.
    fn notify(&mut self, to: &str, text: &str) -> Result<()>;
    /// What arrived within `wait`. Until [`Channel::handled`], the next
    /// poll may return the same replies again.
    fn poll(&mut self, wait: Duration) -> Result<Vec<Reply>>;
    /// Every reply of the last poll was handled: the channel may now move
    /// past them on its server. A channel that keeps no such place does
    /// nothing.
    fn handled(&mut self) {}
    /// Tell the sender of `reply` what became of it.
    fn settle(&mut self, reply: &Reply, text: &str) -> Result<()>;
    /// Hand `held` to the channel's server whole, once for every approver:
    /// only on a channel that [relays](Spec::relays).
    fn relay(&mut self, _held: &Held<'_>) -> Result<()> {
        bail!("this channel takes prompts, not whole requests")
    }
}

/// The most different approvers one call may need (ADR-181): four eyes is
/// two; more would wait on people a held call cannot wait for.
pub const MAX_APPROVALS_NEEDED: u8 = 3;

/// Names a channel folder may not take: the store's own folders.
const RESERVED: &[&str] = &["requests", "answers", "used"];

/// Every channel this build knows, in one list ([`super::channels::REGISTRY`]).
#[derive(Debug, Clone, Copy)]
pub struct Registry(pub &'static [&'static Spec]);

impl Registry {
    /// The channel called `name`; refused, for every name, when the list
    /// breaks a rule of [`Registry::check`].
    pub fn find(&self, name: &str) -> Result<&'static Spec> {
        self.check()?;
        match self.0.iter().find(|spec| spec.name == name) {
            Some(spec) => Ok(spec),
            None => bail!(
                "this release does not know the channel `{}`; it knows: {}",
                crate::render::clean(name),
                self.names().join(", ")
            ),
        }
    }

    pub fn names(&self) -> Vec<&'static str> {
        self.0.iter().map(|spec| spec.name).collect()
    }

    /// Every rule a listed channel must meet: a plain unique name that is not
    /// one of the store's folders, and room for a prompt.
    pub fn check(&self) -> Result<()> {
        let mut seen = std::collections::BTreeSet::new();
        for spec in self.0 {
            let name = spec.name;
            if name.is_empty()
                || name.len() > 32
                || !name
                    .bytes()
                    .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
                || RESERVED.contains(&name)
            {
                bail!("`{name}` cannot name a channel");
            }
            if !seen.insert(name) {
                bail!("`{name}` is listed twice");
            }
            if spec.capabilities.max_text < MIN_TEXT {
                bail!("{name}: messages under {MIN_TEXT} characters cannot hold a prompt");
            }
            if !(1..=MAX_APPROVALS_NEEDED).contains(&spec.approvals_needed) {
                bail!("{name}: a call needs 1 to {MAX_APPROVALS_NEEDED} approvers");
            }
            if spec.relays && spec.capabilities.buttons {
                bail!("{name}: a channel that relays whole requests shows no buttons");
            }
            let keys: std::collections::BTreeSet<_> = spec.fields.iter().map(|f| f.key).collect();
            if keys.len() != spec.fields.len() {
                bail!("{name}: two fields share a key");
            }
            if let Some(field) = spec.fields.iter().find(|f| {
                f.key.is_empty()
                    || !f
                        .key
                        .bytes()
                        .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'_')
            }) {
                bail!("{name}: `{}` cannot name a field", field.key);
            }
        }
        Ok(())
    }

    /// The qualified approver id `given` names: `name:id` for a listed
    /// channel, or a bare id on `connected`. Refused when it is not a user id
    /// of that channel, or names another channel than the connected one.
    pub fn approver(&self, connected: &'static Spec, given: &str) -> Result<String> {
        let (spec, local) = match given.split_once(':') {
            Some((prefix, local)) if self.0.iter().any(|s| s.name == prefix) => {
                (self.find(prefix)?, local)
            }
            _ => (connected, given),
        };
        if spec.name != connected.name {
            bail!(
                "`{}` is a {} id, but the connected channel is {}",
                crate::render::clean(given),
                spec.title,
                connected.title
            );
        }
        if !(spec.valid_user)(local) {
            bail!("`{}` is not {}", crate::render::clean(local), spec.user_id);
        }
        Ok(approver_id(spec.name, local))
    }
}

/// The approver id of user `local` on channel `name`: `name:local`. Every
/// allowlist entry and every answer carries this form, so ids of two
/// channels never collide.
pub fn approver_id(name: &str, local: &str) -> String {
    format!("{name}:{local}")
}

/// The channel's own part of an approver id (`123` of `<name>:123`), when
/// it belongs to channel `name`.
pub fn local_id<'a>(name: &str, approver: &'a str) -> Option<&'a str> {
    approver
        .strip_prefix(name)
        .and_then(|rest| rest.strip_prefix(':'))
}
