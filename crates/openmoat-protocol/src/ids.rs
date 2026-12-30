//! The identifiers messages carry. Each holds only the characters its shape
//! allows: none takes a path (no `/` or `\`), a command line (no space) or
//! free text. None is filled from what a call names: a rule id is the
//! policy's, written by a person or OpenMoat, [`MachineName`] is the
//! machine's own computer name (enrolment only), and the rest are Cloud's,
//! OpenMoat's or the host specs'.

use crate::ProtocolError;
use crate::shaped::{chars, lower_hex, shaped};

fn id_char(c: char) -> bool {
    c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-'
}

shaped!(
    /// An agent's OpenMoat host id (as `openmoat status` names agents).
    ///
    /// Built only from a `&'static str` ([`AgentId::known`]): the ids of the
    /// host specs, which are fixed when OpenMoat is built. Text read at run
    /// time (a command, a path, a payload's field) is never `'static`, so it
    /// cannot become an agent id.
    AgentId,
    "an agent id: a lowercase letter, then up to 39 lowercase letters, digits or `-`",
    "^[a-z][a-z0-9-]{0,39}$",
    |s| s.starts_with(|c: char| c.is_ascii_lowercase()) && chars(s, 1, 40, id_char)
);

impl AgentId {
    /// The agent id `id`, one of the host specs' (`Host::id()`).
    pub fn known(id: &'static str) -> Result<Self, ProtocolError> {
        Self::checked(id.to_owned())
    }
}

shaped!(
    /// The id of a rule that decided a call: a policy rule's id, a pack's or
    /// team's prefixed one (`team:<team>:<file>:<id>`), or one of OpenMoat's
    /// own (`kernel-self`, `default.net`). Rule ids are written by the
    /// person, their team or OpenMoat, never by an agent.
    RuleId,
    "a rule id: lowercase letters, digits, `-`, `_`, `.` and `:`, 1 to 200",
    "^[a-z0-9][a-z0-9_.:-]{0,199}$",
    |s| {
        s.starts_with(|c: char| c.is_ascii_lowercase() || c.is_ascii_digit())
            && chars(s, 1, 200, |c| id_char(c) || matches!(c, '_' | '.' | ':'))
    }
);

impl RuleId {
    /// The rule id `id`.
    pub fn new(id: &str) -> Result<Self, ProtocolError> {
        Self::checked(id.to_owned())
    }
}

shaped!(
    /// The id Cloud gave a machine at enrolment. The machine's host name is
    /// never sent.
    MachineId,
    "a machine id: 1 to 64 letters, digits, `-` or `_`",
    "^[A-Za-z0-9_-]{1,64}$",
    |s| chars(s, 1, 64, |c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_'))
);

impl MachineId {
    /// The machine id `id`.
    pub fn new(id: &str) -> Result<Self, ProtocolError> {
        Self::checked(id.to_owned())
    }
}

shaped!(
    /// The machine's own computer name, sent only at enrolment so the person
    /// can compare it with the one the browser's consent page shows: a
    /// device code someone else started (phishing) names another machine.
    /// It is never a host an agent connects to.
    MachineName,
    "a computer name: 1 to 63 lowercase letters, digits, `-` or `.`",
    "^[a-z0-9.-]{1,63}$",
    |s| chars(s, 1, 63, |c| id_char(c) || c == '.')
);

impl MachineName {
    /// The computer name `name`, lower-cased.
    pub fn new(name: &str) -> Result<Self, ProtocolError> {
        Self::checked(name.to_ascii_lowercase())
    }
}

shaped!(
    /// An organisation's short name in Cloud (`openmoat cloud enrol <org>`).
    OrgSlug,
    "an organisation: a lowercase letter or digit, then up to 62 lowercase letters, digits or `-`",
    "^[a-z0-9][a-z0-9-]{0,62}$",
    |s| s.starts_with(|c: char| c != '-') && chars(s, 1, 63, id_char)
);

impl OrgSlug {
    /// The organisation `slug`.
    pub fn new(slug: &str) -> Result<Self, ProtocolError> {
        Self::checked(slug.to_owned())
    }
}

shaped!(
    /// An event's id in the sending machine's audit log, lowercase hex, as
    /// `openmoat show <id>` takes it.
    EventId,
    "an audit event id: 1 to 16 lowercase hex digits, no leading zero",
    "^[1-9a-f][0-9a-f]{0,15}$",
    |s| !s.starts_with('0') && chars(s, 1, 16, lower_hex)
);

impl EventId {
    /// The event of row `row` (row ids start at 1).
    pub fn new(row: u64) -> Result<Self, ProtocolError> {
        Self::checked(format!("{row:x}"))
    }
}

shaped!(
    /// A held call's request id: 128 random bits, hex (ADR-078). An approval
    /// is used under it once.
    RequestId,
    "a request id: 32 lowercase hex digits",
    "^[0-9a-f]{32}$",
    |s| chars(s, 32, 32, lower_hex)
);

impl RequestId {
    /// The request id `id`.
    pub fn new(id: &str) -> Result<Self, ProtocolError> {
        Self::checked(id.to_owned())
    }
}

shaped!(
    /// A held call's digest (ADR-078 1.2): SHA-256 over everything OpenMoat
    /// decides the call on. Two calls with one digest are the same call.
    CallDigest,
    "a call digest: 64 lowercase hex digits",
    "^[0-9a-f]{64}$",
    |s| chars(s, 64, 64, lower_hex)
);

impl CallDigest {
    /// The digest `hex`.
    pub fn new(hex: &str) -> Result<Self, ProtocolError> {
        Self::checked(hex.to_owned())
    }
}

shaped!(
    /// A SHA-256, lowercase hex: of a policy file or a bundle's manifest.
    Sha256Hex,
    "a SHA-256: 64 lowercase hex digits",
    "^[0-9a-f]{64}$",
    |s| chars(s, 64, 64, lower_hex)
);

impl Sha256Hex {
    /// The digest `hex`.
    pub fn new(hex: &str) -> Result<Self, ProtocolError> {
        Self::checked(hex.to_owned())
    }
}

shaped!(
    /// Who answered an approval: `<channel>:<user id>`, as ADR-078 qualifies
    /// approvers (`cloud:u_12ab`).
    ApproverId,
    "an approver: a channel of lowercase letters, digits or `-`, `:`, then 1 to 128 letters, digits, `-` or `_`",
    "^[a-z0-9-]{1,32}:[A-Za-z0-9_-]{1,128}$",
    |s| s.split_once(':').is_some_and(|(channel, user)| {
        chars(channel, 1, 32, id_char)
            && chars(user, 1, 128, |c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_'))
    })
);

impl ApproverId {
    /// The approver `id`.
    pub fn new(id: &str) -> Result<Self, ProtocolError> {
        Self::checked(id.to_owned())
    }
}

shaped!(
    /// A release's version (`0.32.0`, `1.0.0-rc.1`): of OpenMoat, or what an
    /// agent's program reports, reduced to its version number.
    ReleaseVersion,
    "a version: a digit, then up to 31 letters, digits, `.`, `-` or `+`",
    "^[0-9][0-9A-Za-z.+-]{0,31}$",
    |s| {
        s.starts_with(|c: char| c.is_ascii_digit())
            && chars(s, 1, 32, |c| c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | '+'))
    }
);

impl ReleaseVersion {
    /// The version `text`.
    pub fn new(text: &str) -> Result<Self, ProtocolError> {
        Self::checked(text.to_owned())
    }
}

shaped!(
    /// An operating system or architecture as Rust names it
    /// (`std::env::consts::OS`, `ARCH`): `macos`, `linux`, `aarch64`.
    Platform,
    "a platform name: 1 to 16 lowercase letters, digits or `_`",
    "^[a-z0-9_]{1,16}$",
    |s| chars(s, 1, 16, |c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_')
);

impl Platform {
    /// The platform `name`.
    pub fn new(name: &str) -> Result<Self, ProtocolError> {
        Self::checked(name.to_owned())
    }
}

shaped!(
    /// A team's or pack's name: lowercase letters, digits, `-` and `_` (the
    /// names `openmoat team` and `openmoat policy install` accept).
    PackName,
    "a team or pack name: 1 to 64 lowercase letters, digits, `-` or `_`",
    "^[a-z0-9_-]{1,64}$",
    |s| chars(s, 1, 64, |c| id_char(c) || c == '_')
);

impl PackName {
    /// The name `name`.
    pub fn new(name: &str) -> Result<Self, ProtocolError> {
        Self::checked(name.to_owned())
    }
}

shaped!(
    /// The model an agent used, as its host names it (ADR-153 decision 5),
    /// lower-cased by the machine. The one text a host chooses that the
    /// `usage` group sends, so it is shaped and short: a name with any other
    /// character is left out, never cut or escaped.
    ModelName,
    "a model name: 1 to 64 lowercase letters, digits, `.`, `_`, `:`, `/` or `-`",
    "^[a-z0-9._:/-]{1,64}$",
    |s| chars(s, 1, 64, |c| id_char(c) || matches!(c, '.' | '_' | ':' | '/'))
);

impl ModelName {
    /// The model `name`, lower-cased; refused when it has another character
    /// or more than 64.
    pub fn new(name: &str) -> Result<Self, ProtocolError> {
        Self::checked(name.to_ascii_lowercase())
    }
}

fn file_char(c: char) -> bool {
    c.is_ascii_alphanumeric() || matches!(c, '.' | '_' | '-')
}

shaped!(
    /// The base name of a file a host spec names for an agent
    /// (`settings.json`, `.claude.json`, `config.toml`), v1.3 (ADR-172).
    ///
    /// Built only from a `&'static str` ([`SpecFileName::known`]): the file
    /// names written in the host specs when OpenMoat is built. A path read at
    /// run time is never `'static`, so no directory, user name or client name
    /// can become one; and the shape has no `/` or `\`, and is never `.` or
    /// `..`, so a receiver refuses a path too.
    SpecFileName,
    "a file's base name: an optional `.`, then a letter, digit, `_` or `-`, then up to 62 letters, digits, `.`, `_` or `-`",
    "^\\.?[A-Za-z0-9_-][A-Za-z0-9._-]{0,62}$",
    |s| {
        let rest = s.strip_prefix('.').unwrap_or(s);
        rest.starts_with(|c: char| c != '.') && chars(rest, 1, 63, file_char)
    }
);

impl SpecFileName {
    /// The file name `name`, a host spec's constant.
    pub fn known(name: &'static str) -> Result<Self, ProtocolError> {
        Self::checked(name.to_owned())
    }
}

/// Every shaped type's check, for the tests that hold each to its pattern.
#[cfg(test)]
pub(crate) fn checks() -> Vec<crate::shaped::Check> {
    macro_rules! check {
        ($($t:ty),*) => {
            vec![$((
                stringify!($t),
                <$t>::PATTERN,
                (|s: &str| <$t>::checked(s.to_owned()).is_ok()) as fn(&str) -> bool,
            )),*]
        };
    }
    let mut all: Vec<crate::shaped::Check> = check!(
        AgentId,
        RuleId,
        MachineId,
        MachineName,
        OrgSlug,
        EventId,
        RequestId,
        CallDigest,
        Sha256Hex,
        ApproverId,
        ReleaseVersion,
        Platform,
        PackName,
        ModelName,
        SpecFileName
    );
    all.extend(crate::enrol::checks());
    all.extend(crate::keyed::checks());
    all.extend(crate::repository::checks());
    all.extend(crate::team::checks());
    all.extend(crate::witness::checks());
    all
}
