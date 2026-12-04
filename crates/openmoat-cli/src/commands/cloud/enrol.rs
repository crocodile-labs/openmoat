//! `openmoat cloud enrol <org>`: the device-code sign-in (RFC 8628, ADR-152
//! decision 6), in three screens:
//!
//! 1. the code: the browser opens the sign-in page, the terminal shows the
//!    code and this computer's name, which the page shows too, so a code
//!    someone else started (phishing) shows another machine;
//! 2. what Cloud receives, asked before anything is kept: metadata only,
//!    full text off, every v1.1 group off;
//! 3. the summary, and `openmoat doctor --accept`, which starts sending.
//!
//! Before any request it checks that `delivery.yaml` can take the sink and
//! reads the organisation key, so a sign-in never ends half done. A person
//! who says no at screen 2 is left as before, and the token Cloud issued is
//! revoked with `machine-leave`.

use std::io::Write as _;
use std::path::Path;

use anyhow::{Context as _, Result, bail};
use openmoat_protocol::enrol::{EnrolStart, EnrolStarted, Enrolled};
use openmoat_protocol::ids::{MachineName, OrgSlug, Platform, ReleaseVersion};
use openmoat_protocol::report::MachineLeave;
use openmoat_protocol::{CURRENT, OrgKey, Share, Version};
use zeroize::Zeroizing;

use crate::cli::CloudEnrolArgs;
use crate::cloud::{
    self, Clock, CloudEndpoint, HttpEndpoint, Outcome, Record, Stored, SystemClock,
};
use crate::exit::Code;
use crate::home::{self, Home};
use crate::render::Deferred;

const COMMAND: &str = "openmoat cloud enrol";

/// Everything a sign-in needs, read and checked before the first request.
pub(super) struct Plan<'a> {
    pub home: &'a Home,
    pub org: OrgSlug,
    /// The API as the person named it, without a trailing `/`.
    pub api: String,
    /// The organisation key, 64 hex digits.
    pub key_hex: Zeroizing<String>,
    /// `delivery.yaml` as it is, `None` when there is none.
    pub current: Option<String>,
    pub browser: bool,
    pub name: Option<MachineName>,
}

pub fn enrol(args: &CloudEnrolArgs) -> Result<Code> {
    super::person(COMMAND)?;
    let home = Home::locate()?;
    home.require_exists()?;
    let org = OrgSlug::new(&args.org).map_err(anyhow::Error::msg)?;
    let endpoint = HttpEndpoint::new(cloud::api(&args.api)?)?;
    let api = args.api.trim_end_matches('/').to_owned();
    let current = read_optional(&home.delivery_config_path())?;
    if Stored::record(&home.delivery_dir())?.is_some() {
        bail!("this machine is enrolled already; `openmoat cloud leave` first");
    }
    // The file must take the sink before anyone signs in.
    cloud::add_sink(&home, current.as_deref(), &api, &org, "pending")?;
    let key_hex = org_key(args.org_key.as_deref())?;
    let plan = Plan {
        home: &home,
        org,
        api,
        key_hex,
        current,
        browser: !args.no_browser,
        name: computer_name(),
    };
    let mut out = Deferred::default();
    let code = run(
        &plan,
        &endpoint,
        &SystemClock::start(),
        &mut out,
        &super::super::edit::answer,
    )?;
    out.finish()?;
    Ok(code)
}

/// How the person's answer is read: from the terminal, or a test's.
pub(super) type Ask = dyn Fn(&mut Deferred, &str) -> Result<String>;

/// The sign-in itself, against any endpoint, clock and terminal (the tests
/// give fakes).
pub(super) fn run(
    plan: &Plan<'_>,
    endpoint: &dyn CloudEndpoint,
    clock: &dyn Clock,
    out: &mut Deferred,
    ask: &Ask,
) -> Result<Code> {
    let start = EnrolStart {
        v: CURRENT,
        org: plan.org.clone(),
        openmoat_version: ReleaseVersion::new(env!("CARGO_PKG_VERSION"))
            .map_err(anyhow::Error::msg)?,
        os: Platform::new(std::env::consts::OS).map_err(anyhow::Error::msg)?,
        arch: Platform::new(std::env::consts::ARCH).map_err(anyhow::Error::msg)?,
        hostname: plan.name.clone(),
    };
    let started = endpoint.start(&start).map_err(|e| {
        anyhow::Error::msg(format!("cannot start the sign-in with {}: {e}", plan.api))
    })?;
    show_code(plan, &started, out)?;
    let (enrolled, protocol) = match cloud::poll(endpoint, clock, &started)? {
        Outcome::Enrolled(enrolled, protocol) => (*enrolled, protocol),
        Outcome::Denied => bail!("the sign-in was refused in the browser; nothing was changed"),
        Outcome::Expired => bail!(
            "the code expired before the sign-in was confirmed; nothing was changed. Run \
             `{COMMAND} {}` again",
            plan.org
        ),
    };
    if enrolled.org != plan.org {
        revoke(endpoint, &enrolled, protocol);
        bail!(
            "Cloud enrolled this machine in `{}`, not `{}`; its token is revoked and nothing \
             was changed",
            enrolled.org,
            plan.org
        );
    }
    if !privacy(plan, out, ask)? {
        revoke(endpoint, &enrolled, protocol);
        writeln!(
            out,
            "Stopped: nothing was kept; this machine stays local only."
        )?;
        return Ok(Code::Ok);
    }
    keep(plan, &enrolled, protocol)?;
    ready(plan, out)?;
    Ok(Code::Ok)
}

/// Screen 1: the page to open, the code, and the computer's name.
fn show_code(plan: &Plan<'_>, started: &EnrolStarted, out: &mut Deferred) -> Result<()> {
    let page = started
        .verification_uri
        .as_str()
        .trim_start_matches("https://");
    let opened = plan.browser && cloud::open_browser(&started.verification_uri);
    if opened {
        writeln!(out, "Opening {page} in your browser…\n")?;
    } else {
        writeln!(out, "Open {page} in a browser on any device.\n")?;
    }
    writeln!(out, "Your code   {}", started.user_code)?;
    match &plan.name {
        Some(name) => writeln!(
            out,
            "Check that the browser shows the same code and this computer, {name}."
        )?,
        None => writeln!(out, "Check that the browser shows the same code.")?,
    }
    writeln!(out, "\nWaiting for you to confirm in the browser…\n")?;
    if opened {
        writeln!(out, "Browser did not open? Visit {page} and type the code.")?;
    }
    out.flush()?;
    Ok(())
}

/// Screen 2: what Cloud receives; the person's yes before anything is kept.
fn privacy(plan: &Plan<'_>, out: &mut Deferred, ask: &Ask) -> Result<bool> {
    writeln!(out, "\n✓ Signed in · organisation {}\n", plan.org)?;
    writeln!(out, "What Cloud receives\n")?;
    writeln!(out, "  Metadata only (default)")?;
    writeln!(
        out,
        "    agent, tool kind, verdict, rule ids, time, keyed hashes\n"
    )?;
    writeln!(out, "  Full text: off")?;
    writeln!(out, "    turn on per machine in delivery.yaml\n")?;
    writeln!(out, "  Protocol v1.1 extras: off")?;
    writeln!(
        out,
        "    model and tokens, taint steps as rule id + kind, session times; opt in per machine\n"
    )?;
    let answer = ask(out, "Continue? [Y/n] ")?;
    Ok(!matches!(answer.as_str(), "n" | "no"))
}

/// Keep the token, the key and the record, and write the sink.
fn keep(plan: &Plan<'_>, enrolled: &Enrolled, protocol: Version) -> Result<()> {
    let text = cloud::add_sink(
        plan.home,
        plan.current.as_deref(),
        &plan.api,
        &plan.org,
        enrolled.machine.as_str(),
    )?;
    let stored = Stored {
        record: Record {
            org: plan.org.clone(),
            machine: enrolled.machine.clone(),
            api: plan.api.clone(),
            name: plan.name.clone(),
            protocol,
            enrolled_ms: crate::time::now_ms(),
        },
        token: enrolled.token.clone(),
    };
    stored.save(&plan.home.delivery_dir(), &plan.key_hex)?;
    home::write_private(&plan.home.delivery_config_path(), text.as_bytes())
}

/// Screen 3: what was set up, and how to start.
fn ready(plan: &Plan<'_>, out: &mut Deferred) -> Result<()> {
    let who = plan
        .name
        .as_ref()
        .map_or("This machine", MachineName::as_str);
    writeln!(out, "\n✓ {who} is enrolled in {}\n", plan.org)?;
    writeln!(out, "  Organisation    {}", plan.org)?;
    writeln!(
        out,
        "  Sends           {}",
        cloud::sends(&Share::none(), false)
    )?;
    writeln!(out, "  Approvals       answered on this machine, as before")?;
    writeln!(out, "  Stop any time   openmoat cloud leave\n")?;
    writeln!(out, "Run `openmoat doctor --accept` to start sending.")?;
    writeln!(
        out,
        "Until you do, agents' calls are blocked: delivery.yaml changed, and OpenMoat holds \
         every call until a person accepts it."
    )?;
    Ok(())
}

/// Tell Cloud to revoke the token it just issued; best effort.
fn revoke(endpoint: &dyn CloudEndpoint, enrolled: &Enrolled, protocol: Version) {
    if !Share::none().sends::<MachineLeave>(protocol) {
        return;
    }
    let leave = MachineLeave {
        v: CURRENT,
        machine: enrolled.machine.clone(),
        ts_ms: crate::time::now_ms(),
    };
    let _ = endpoint.leave(&enrolled.token, &leave);
}

/// The organisation key from `file`, or typed at the terminal unseen.
fn org_key(file: Option<&Path>) -> Result<Zeroizing<String>> {
    let text = match file {
        Some(path) => Zeroizing::new(
            std::fs::read_to_string(path).with_context(|| format!("reading {}", path.display()))?,
        ),
        None => crate::terminal::read_secret(
            "Organisation key (64 hex digits, from your console; not shown): ",
        )?,
    };
    let hex = Zeroizing::new(text.trim().to_ascii_lowercase());
    OrgKey::from_hex(&hex)
        .map_err(anyhow::Error::msg)
        .context("the organisation key")?;
    Ok(hex)
}

/// This computer's own name, its first label lower-cased (`maya-mbp`); none
/// when it has no name of the shape Cloud takes.
fn computer_name() -> Option<MachineName> {
    let output = std::process::Command::new("hostname")
        .stdin(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .output()
        .ok()?;
    let text = String::from_utf8(output.stdout).ok()?;
    let first = text.trim().split('.').next()?.to_owned();
    MachineName::new(&first).ok()
}

/// `path`'s text, `None` when there is no file.
pub(super) fn read_optional(path: &Path) -> Result<Option<String>> {
    match std::fs::read_to_string(path) {
        Ok(text) => Ok(Some(text)),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
        Err(e) => Err(e).with_context(|| format!("reading {}", path.display())),
    }
}
