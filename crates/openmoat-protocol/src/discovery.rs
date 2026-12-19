//! What a Cloud says about itself (ADR-170): `GET <api>/v1/discovery`, asked
//! with no token, answers where its Hosted MCP server is, so `openmoat cloud
//! mcp connect` points the agents at the Cloud the machine is enrolled with,
//! a self-hosted one included, without the person typing its address.
//!
//! The document carries its own `version`, a whole number, instead of the
//! messages' `v`: a machine reads it before it knows which protocol the Cloud
//! speaks. Fields a machine does not know are ignored, so a Cloud can say more
//! about itself later without breaking older machines.

use serde::{Deserialize, Serialize};

use crate::ProtocolError;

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
}

impl Discovery {
    /// The document in `json`, refused unless its version is
    /// [`DISCOVERY_VERSION`]. The error never repeats the body.
    pub fn read(json: &[u8]) -> Result<Self, ProtocolError> {
        let found: Self = serde_json::from_slice(json).map_err(|_| ProtocolError::Invalid {
            what: "discovery document",
            why: "an object with a whole-number `version` and an `mcp` string or null",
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
            b"<html>",
        ] {
            assert!(
                Discovery::read(bad).is_err(),
                "{}",
                String::from_utf8_lossy(bad)
            );
        }
    }
}
