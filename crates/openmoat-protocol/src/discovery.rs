//! What a Cloud says about itself (ADR-170): `GET <api>/v1/discovery`, asked
//! with no token, answers where its Hosted MCP server is, so `openmoat cloud
//! mcp connect` points the agents at the Cloud the machine is enrolled with,
//! a self-hosted one included, without the person typing its address.
//!
//! Since ADR-173 it also says the newest message version the Cloud reads
//! ([`Discovery::protocol`]), so a machine enrolled while its Cloud read an
//! older version raises the one it writes once the Cloud is upgraded.
//!
//! The document carries its own `version`, a whole number, instead of the
//! messages' `v`: a machine reads it before it knows which protocol the Cloud
//! speaks. Fields a machine does not know are ignored, so a Cloud can say more
//! about itself later without breaking older machines.

use serde::{Deserialize, Serialize};

use crate::{ProtocolError, Version};

/// The [`Discovery::version`] this build reads.
pub const DISCOVERY_VERSION: u32 = 1;

/// A Cloud's discovery document.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(any(test, feature = "schema"), derive(schemars::JsonSchema))]
pub struct Discovery {
    /// The document's version: 1.
    pub version: u32,
    /// The origin of the Cloud's Hosted MCP server
    /// (`https://mcp.openmoat.dev`); `null` when that Cloud runs none. The
    /// machine checks it is an https origin before writing it anywhere.
    #[serde(default)]
    pub mcp: Option<String>,
    /// The newest message version the Cloud reads (`"1.3"`), ADR-173. An
    /// enrolled machine raises the version it writes to this one, never above
    /// its own and never down; absent from a Cloud older than the field, which
    /// changes nothing.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub protocol: Option<Version>,
}

impl Discovery {
    /// The document in `json`, refused unless its version is
    /// [`DISCOVERY_VERSION`]. The error never repeats the body.
    pub fn read(json: &[u8]) -> Result<Self, ProtocolError> {
        let found: Self = serde_json::from_slice(json).map_err(|_| ProtocolError::Invalid {
            what: "discovery document",
            why: "an object with a whole-number `version`, an `mcp` string or null, and an \
                  optional `protocol` of the form `major.minor`",
        })?;
        if found.version != DISCOVERY_VERSION {
            return Err(ProtocolError::Invalid {
                what: "discovery document",
                why: "version 1, the one this build reads",
            });
        }
        Ok(found)
    }
}

#[cfg(test)]
mod tests {
    use super::Discovery;
    use crate::{V1_3, Version};

    #[test]
    fn a_discovery_document_is_read_by_its_version_and_ignores_what_it_does_not_know() {
        let read =
            Discovery::read(br#"{"version":1,"mcp":"https://mcp.acme.example","x":2}"#).unwrap();
        assert_eq!(read.mcp.as_deref(), Some("https://mcp.acme.example"));
        assert_eq!(
            Discovery::read(br#"{"version":1,"mcp":null}"#).unwrap().mcp,
            None
        );
        assert_eq!(Discovery::read(br#"{"version":1}"#).unwrap().mcp, None);
        for bad in [
            &br#"{"version":2,"mcp":"https://mcp.acme.example"}"#[..],
            br#"{"mcp":"https://mcp.acme.example"}"#,
            br#"{"version":1,"mcp":7}"#,
            br#"{"version":1,"protocol":"1.03"}"#,
            br#"{"version":1,"protocol":13}"#,
            b"<html>",
        ] {
            assert!(
                Discovery::read(bad).is_err(),
                "{}",
                String::from_utf8_lossy(bad)
            );
        }
    }

    /// A Cloud older than the field says nothing about its version, and its
    /// document still reads; a newer one names it.
    #[test]
    fn a_document_without_protocol_reads_and_one_with_it_names_the_version() {
        let old = Discovery::read(br#"{"version":1,"mcp":null}"#).unwrap();
        assert_eq!(old.protocol, None);
        assert_eq!(
            serde_json::to_string(&old).unwrap(),
            r#"{"version":1,"mcp":null}"#,
            "an absent version is written as absent"
        );
        let new = Discovery::read(br#"{"version":1,"mcp":null,"protocol":"1.3"}"#).unwrap();
        assert_eq!(new.protocol, Some(V1_3));
        let later = Discovery::read(br#"{"version":1,"protocol":"1.9"}"#).unwrap();
        assert_eq!(later.protocol, Some(Version::new(1, 9)));
    }
}
