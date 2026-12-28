//! Enrolment (ADR-152 decision 6): `openmoat cloud enrol <org>`, run by a
//! person at a terminal, signs the machine in with the OAuth 2.0 Device
//! Authorization Grant (RFC 8628).
//!
//! 1. The machine sends [`EnrolStart`]; Cloud answers [`EnrolStarted`]: a
//!    device code the machine keeps, and a short user code and a URL the
//!    command prints.
//! 2. The person opens the URL on any device, signs in and enters the code.
//! 3. Meanwhile the machine sends [`EnrolPoll`] every `interval` seconds and
//!    reads an [`EnrolPollResult`]: pending, slow down, denied, expired, or
//!    enrolled with the machine's id and its token.
//!
//! Started from Cloud's onboarding page (ADR-163), the person runs the
//! command the page shows, `openmoat cloud enrol <org> --pair <code>`: the
//! machine sends the [`PairCode`] in [`EnrolStart`], the command and the page
//! both show the user code, and the person compares them and approves on that
//! page (ADR-174). The polling is the same.
//!
//! The token is the machine's alone, revocable from the console, and stored
//! owner-only under `~/.moat/delivery/` where agents can neither read nor
//! write it. Enrolment adds the Cloud sink to `delivery.yaml`; nothing is sent
//! until a person accepts it: with `openmoat doctor --accept`, or, enrolled
//! with a pairing code, by approving on the onboarding page.

use serde::{Deserialize, Serialize};

use crate::ids::{MachineId, MachineName, OrgSlug, Platform, ReleaseVersion};
use crate::shaped::{chars, shaped};
use crate::version::Version;

fn token_char(c: char) -> bool {
    c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.' | '~')
}

shaped!(
    secret
    /// The device code (RFC 8628 3.2): the machine's proof, while it polls,
    /// that it started this sign-in. Never shown; `Debug` hides it.
    DeviceCode,
    "a device code: 16 to 256 letters, digits, `-`, `_`, `.` or `~`",
    "^[A-Za-z0-9._~-]{16,256}$",
    |s| chars(s, 16, 256, token_char)
);

shaped!(
    secret
    /// The per-machine token Cloud issues at enrolment: it authenticates the
    /// machine's messages. Never shown; `Debug` hides it.
    MachineToken,
    "a machine token: 32 to 512 letters, digits, `-`, `_`, `.` or `~`",
    "^[A-Za-z0-9._~-]{32,512}$",
    |s| chars(s, 32, 512, token_char)
);

shaped!(
    /// The short code the person enters (RFC 8628 6.1: `WDJB-MJHT`).
    UserCode,
    "a user code: 4 to 16 uppercase letters, digits or `-`",
    "^[A-Z0-9-]{4,16}$",
    |s| chars(s, 4, 16, |c| c.is_ascii_uppercase() || c.is_ascii_digit() || c == '-')
);

shaped!(
    secret
    /// A pairing code (`7KQM-4TXD`): made by a signed-in Cloud page (the
    /// onboarding screen) and pasted into `openmoat cloud enrol <org> --pair
    /// <code>`. It ties this sign-in to that page, which then asks its person
    /// to approve; it works once, for a few minutes. `Debug` hides it.
    PairCode,
    "a pairing code: 4 to 16 uppercase letters, digits or `-`",
    "^[A-Z0-9-]{4,16}$",
    |s| chars(s, 4, 16, |c| c.is_ascii_uppercase() || c.is_ascii_digit() || c == '-')
);

impl PairCode {
    /// The pairing code `code`, as the onboarding page shows it.
    pub fn new(code: &str) -> Result<Self, crate::ProtocolError> {
        Self::checked(code.to_owned())
    }
}

/// A URL character: printable ASCII other than space, quotes, `<`, `>` and `\`.
fn url_char(c: char) -> bool {
    c.is_ascii_graphic() && !matches!(c, '"' | '<' | '>' | '\\')
}

/// The hosts a plain-http URL may name: this machine, for an OpenMoat Cloud run
/// on it while developing.
const LOOPBACK_HOSTS: [&str; 3] = ["localhost", "127.0.0.1", "[::1]"];

/// `http://` to this machine: a loopback host, an optional port of 1 to 5
/// digits, then nothing, or `/`, `?` or `#` and up to 2000 URL characters.
/// Nothing after the host but the port and the path can name another host
/// (`localhost.example`, `localhost@example` are refused).
fn loopback_http(s: &str) -> bool {
    let Some(rest) = s.strip_prefix("http://") else {
        return false;
    };
    let Some(rest) = LOOPBACK_HOSTS
        .iter()
        .find_map(|host| rest.strip_prefix(host))
    else {
        return false;
    };
    let rest = match rest.strip_prefix(':') {
        Some(port) => {
            let digits = port.chars().take_while(char::is_ascii_digit).count();
            if !(1..=5).contains(&digits) {
                return false;
            }
            &port[digits..]
        }
        None => rest,
    };
    rest.is_empty() || (rest.starts_with(['/', '?', '#']) && chars(&rest[1..], 0, 2000, url_char))
}

shaped!(
    /// A URL the command prints or calls: `https://`, or plain `http://` to
    /// this machine (`localhost`, `127.0.0.1`, `[::1]`) for an OpenMoat Cloud
    /// a developer runs locally. A receiver still decides whether to call a
    /// plain-http one (the CLI only does in a debug build).
    HttpsUrl,
    "an https URL (`https://`, then up to 2040 printable ASCII characters other than space, quotes, `<`, `>` and `\\`), or `http://` to localhost, 127.0.0.1 or [::1] with an optional port, then optionally `/`, `?` or `#` and up to 2000 such characters",
    "^(https://[!#-;=?-\\[\\]-~]{1,2040}|http://(localhost|127\\.0\\.0\\.1|\\[::1\\])(:[0-9]{1,5})?([/?#][!#-;=?-\\[\\]-~]{0,2000})?)$",
    |s| s.strip_prefix("https://").is_some_and(|rest| chars(rest, 1, 2040, url_char))
        || loopback_http(s)
);

impl HttpsUrl {
    /// Whether it is plain `http://` to this machine.
    #[must_use]
    pub fn is_loopback_http(&self) -> bool {
        self.as_str().starts_with("http://")
    }
}

shaped!(
    secret
    /// The organisation key Cloud sends a machine of a `cloud_held`
    /// organisation (ADR-156): 32 bytes as 64 lowercase hex digits. Never
    /// shown; `Debug` hides it.
    OrgKeyHex,
    "an organisation key: 64 lowercase hex digits",
    "^[0-9a-f]{64}$",
    |s| chars(s, 64, 64, crate::shaped::lower_hex)
);

impl OrgKeyHex {
    /// The key itself.
    pub fn key(&self) -> Result<crate::OrgKey, crate::ProtocolError> {
        crate::OrgKey::from_hex(self.as_str())
    }
}

fn email_local(c: char) -> bool {
    c.is_ascii_alphanumeric() || matches!(c, '.' | '_' | '%' | '+' | '-')
}

shaped!(
    /// The address of the person who signed in, as Cloud names them, for the
    /// terminal to show (ADR-156 decision 5). Sent from Cloud to the machine
    /// only.
    AccountEmail,
    "an e-mail address: 1 to 64 letters, digits, `.`, `_`, `%`, `+` or `-`, `@`, then 1 to 190 letters, digits, `.` or `-`",
    "^[A-Za-z0-9._%+-]{1,64}@[A-Za-z0-9.-]{1,190}$",
    |s| s.split_once('@').is_some_and(|(local, domain)| {
        chars(local, 1, 64, email_local)
            && chars(domain, 1, 190, |c| c.is_ascii_alphanumeric() || matches!(c, '.' | '-'))
    })
);

shaped!(
    /// The organisation's name as people read it (`Acme Labs`), for the
    /// terminal to show; no control character, so it cannot move the
    /// cursor or change the terminal.
    OrgName,
    "an organisation's name: 1 to 100 characters, none a control character",
    "^[^\\x00-\\x1f\\x7f-\\x9f]{1,100}$",
    |s| chars(s, 1, 100, |c| !c.is_control())
);

/// Who holds an organisation's key (ADR-156).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(any(test, feature = "schema"), derive(schemars::JsonSchema))]
#[serde(rename_all = "snake_case")]
pub enum KeyMode {
    /// Personal and Teams: Cloud made it, keeps it encrypted and never uses
    /// it, and sends it in the enrolment answer.
    CloudHeld,
    /// Business and Enterprise: the organisation keeps it; Cloud never has
    /// it, and the machine reads it from its own files.
    CustomerHeld,
}

/// The machine starts a sign-in for `org`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(any(test, feature = "schema"), derive(schemars::JsonSchema))]
#[serde(deny_unknown_fields)]
pub struct EnrolStart {
    /// The protocol version.
    pub v: Version,
    /// The organisation the person named.
    pub org: OrgSlug,
    /// The `openmoat` release enrolling.
    pub openmoat_version: ReleaseVersion,
    /// The operating system.
    pub os: Platform,
    /// The architecture.
    pub arch: Platform,
    /// The machine's own computer name, which the consent page shows so the
    /// person can tell their machine's sign-in from one someone else
    /// started. The one host name that leaves the machine, and only here; a
    /// rename is sent again by a later enrolment (a rename message: later).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub hostname: Option<MachineName>,
    /// The pairing code from the onboarding page (`--pair`), when the person
    /// copied the command from there. Cloud then shows the approval on that
    /// page instead of a separate one; absent, the usual device flow.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pair_code: Option<PairCode>,
}

/// Cloud's answer to [`EnrolStart`] (RFC 8628 3.2).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(any(test, feature = "schema"), derive(schemars::JsonSchema))]
#[serde(deny_unknown_fields)]
pub struct EnrolStarted {
    /// The protocol version.
    pub v: Version,
    /// What the machine polls with.
    pub device_code: DeviceCode,
    /// What the person enters; in a sign-in with a pairing code, what the
    /// command and the onboarding page both show, for the person to compare
    /// before approving there (ADR-174).
    pub user_code: UserCode,
    /// Where the person enters it.
    pub verification_uri: HttpsUrl,
    /// Seconds until the codes expire.
    pub expires_in: u32,
    /// Seconds to wait between polls.
    pub interval: u32,
}

/// The machine asks whether the person finished.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(any(test, feature = "schema"), derive(schemars::JsonSchema))]
#[serde(deny_unknown_fields)]
pub struct EnrolPoll {
    /// The protocol version.
    pub v: Version,
    /// From [`EnrolStarted`].
    pub device_code: DeviceCode,
}

/// A finished enrolment.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(any(test, feature = "schema"), derive(schemars::JsonSchema))]
#[serde(deny_unknown_fields)]
pub struct Enrolled {
    /// The organisation.
    pub org: OrgSlug,
    /// The machine's id from now on.
    pub machine: MachineId,
    /// The machine's token.
    pub token: MachineToken,
    /// Where the machine sends from now on (api.openmoat.dev).
    pub api: HttpsUrl,
    /// v1.1 (ADR-156): who holds the organisation key; absent from a Cloud
    /// at 1.0, which means `customer_held`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub key_mode: Option<KeyMode>,
    /// v1.1: the organisation key, for `cloud_held` only.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub org_key: Option<OrgKeyHex>,
    /// v1.1: the address of the person who signed in.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub account_email: Option<AccountEmail>,
    /// v1.1: the organisation's name as people read it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub org_name: Option<OrgName>,
}

impl Enrolled {
    /// Who holds the organisation key: `customer_held` when Cloud does not
    /// say (ADR-152's rule).
    #[must_use]
    pub fn key_mode(&self) -> KeyMode {
        self.key_mode.unwrap_or(KeyMode::CustomerHeld)
    }
}

/// Where a sign-in stands (RFC 8628 3.5).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(any(test, feature = "schema"), derive(schemars::JsonSchema))]
#[serde(rename_all = "snake_case")]
pub enum EnrolStatus {
    /// The person has not finished (`authorization_pending`).
    Pending,
    /// Poll less often: wait `interval` seconds (`slow_down`).
    SlowDown {
        /// The new wait, in seconds.
        interval: u32,
    },
    /// The person refused (`access_denied`).
    Denied,
    /// The codes expired (`expired_token`); start again.
    Expired,
    /// Done.
    Enrolled(Enrolled),
}

/// Cloud's answer to [`EnrolPoll`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(any(test, feature = "schema"), derive(schemars::JsonSchema))]
#[serde(deny_unknown_fields)]
pub struct EnrolPollResult {
    /// The protocol version.
    pub v: Version,
    /// Where the sign-in stands.
    pub status: EnrolStatus,
}

#[cfg(test)]
pub(crate) fn checks() -> Vec<crate::shaped::Check> {
    vec![
        ("DeviceCode", DeviceCode::PATTERN, |s| {
            DeviceCode::checked(s.to_owned()).is_ok()
        }),
        ("MachineToken", MachineToken::PATTERN, |s| {
            MachineToken::checked(s.to_owned()).is_ok()
        }),
        ("UserCode", UserCode::PATTERN, |s| {
            UserCode::checked(s.to_owned()).is_ok()
        }),
        ("PairCode", PairCode::PATTERN, |s| {
            PairCode::checked(s.to_owned()).is_ok()
        }),
        ("HttpsUrl", HttpsUrl::PATTERN, |s| {
            HttpsUrl::checked(s.to_owned()).is_ok()
        }),
        ("OrgKeyHex", OrgKeyHex::PATTERN, |s| {
            OrgKeyHex::checked(s.to_owned()).is_ok()
        }),
        ("AccountEmail", AccountEmail::PATTERN, |s| {
            AccountEmail::checked(s.to_owned()).is_ok()
        }),
        ("OrgName", OrgName::PATTERN, |s| {
            OrgName::checked(s.to_owned()).is_ok()
        }),
    ]
}
