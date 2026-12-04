//! The `OpenAPI` 3.1 document of the API, generated from the Rust types: each
//! endpoint's path, parameters and answer schema (`schemars`, JSON Schema
//! 2020-12, which `OpenAPI` 3.1 uses as is). The committed
//! `crates/openmoat-api/openapi.json` must equal it; regenerate with
//! `OPENMOAT_WRITE_OPENAPI=1 cargo test -p openmoat-api openapi`.

use schemars::{JsonSchema, SchemaGenerator, generate::SchemaSettings};
use serde_json::{Map, Value, json};

use crate::model;

/// One endpoint: its path, what it says, its query parameters (name, what
/// it takes) and the answer's type.
struct Op {
    path: &'static str,
    summary: &'static str,
    params: &'static [(&'static str, &'static str)],
    answer: fn(&mut SchemaGenerator) -> schemars::Schema,
}

fn of<T: JsonSchema>(g: &mut SchemaGenerator) -> schemars::Schema {
    g.subschema_for::<T>()
}

const RANGE: (&str, &str) = ("range", "24h, 7d (the default), 30d or 90d");

const PATHS: &[Op] = &[
    Op {
        path: "/shell",
        summary: "The sidebar's badges.",
        params: &[],
        answer: of::<model::ShellInfo>,
    },
    Op {
        path: "/inbox",
        summary: "What needs a person now, and this week's numbers.",
        params: &[],
        answer: of::<model::Inbox>,
    },
    Op {
        path: "/findings",
        summary: "Denied and held calls of the last 30 days.",
        params: &[
            ("view", "needs-review (the default), reviewed or all"),
            (
                "type",
                "all, secrets, supply-chain, injected-input, mcp or integrity",
            ),
        ],
        answer: of::<model::FindingsPage>,
    },
    Op {
        path: "/analytics",
        summary: "Calls checked, denied and held over a range.",
        params: &[RANGE],
        answer: of::<model::Analytics>,
    },
    Op {
        path: "/usage",
        summary: "Model and token usage; not reported by any agent here.",
        params: &[RANGE],
        answer: of::<model::UsageReport>,
    },
    Op {
        path: "/machines",
        summary: "This machine.",
        params: &[
            ("search", "text in the machine's name"),
            (
                "protection",
                "all, hook-and-os-sandbox, openmoat-run, hook-only or none",
            ),
        ],
        answer: of::<model::MachinesPage>,
    },
    Op {
        path: "/machines/{id}",
        summary: "This machine's detail; its id is `local`.",
        params: &[],
        answer: of::<model::MachineDetail>,
    },
    Op {
        path: "/fleet",
        summary: "This machine's issues that one command fixes.",
        params: &[],
        answer: of::<model::FleetHealth>,
    },
    Op {
        path: "/inventory",
        summary: "The agents on this machine and their protection.",
        params: &[],
        answer: of::<model::InventoryPage>,
    },
    Op {
        path: "/sessions",
        summary: "Agent sessions over a range, newest first.",
        params: &[RANGE],
        answer: of::<model::SessionsPage>,
    },
    Op {
        path: "/sessions/{id}",
        summary: "One session by its keyed hash, with its calls.",
        params: &[],
        answer: of::<model::SessionDetail>,
    },
    Op {
        path: "/decisions",
        summary: "A page of decisions, newest first; or, with `after`, the decisions newer than an event, oldest first.",
        params: &[
            ("verdicts", "comma-separated: allow, defer, review, deny"),
            ("tools", "all, shell, file, fetch or mcp"),
            ("cursor", "the `next` of the page before"),
            ("limit", "1 to 200; 50 by default"),
            ("after", "an event id; alone with verdicts and tools"),
        ],
        answer: of::<model::DecisionsPage>,
    },
    Op {
        path: "/live-summary",
        summary: "Today's verdicts and calls per minute.",
        params: &[],
        answer: of::<model::LiveSummary>,
    },
    Op {
        path: "/approvals",
        summary: "Calls held for an answer from another device.",
        params: &[],
        answer: of::<model::ApprovalsPage>,
    },
    Op {
        path: "/policies",
        summary: "The policy's deny and review rules, with their hits this week.",
        params: &[],
        answer: of::<model::Policies>,
    },
    Op {
        path: "/mcp-servers",
        summary: "MCP servers the agents read, and their pins.",
        params: &[],
        answer: of::<model::McpPage>,
    },
    Op {
        path: "/prompt-checks",
        summary: "Prompt checks (ADR-154): planned.",
        params: &[],
        answer: of::<model::PromptCheckStatus>,
    },
    Op {
        path: "/secrets",
        summary: "Brokered secrets the policy names (never their values).",
        params: &[],
        answer: of::<model::SecretsPage>,
    },
    Op {
        path: "/search",
        summary: "Machines, rules and sessions matching a text.",
        params: &[("q", "the text, up to 200 characters")],
        answer: of::<Vec<model::SearchHit>>,
    },
    Op {
        path: "/enrolment",
        summary: "How a machine is enrolled in Cloud.",
        params: &[],
        answer: of::<model::Enrolment>,
    },
];

/// The document.
pub fn document() -> Value {
    let mut generator = SchemaSettings::draft2020_12()
        .with(|s| s.definitions_path = "/components/schemas".into())
        .into_generator();
    let error = generator.subschema_for::<model::ErrorBody>();
    let mut paths = Map::new();
    for p in PATHS {
        let mut params: Vec<Value> = p
            .params
            .iter()
            .map(|(name, what)| {
                json!({ "name": name, "in": "query", "required": false,
                        "description": what, "schema": { "type": "string" } })
            })
            .collect();
        if p.path.ends_with("{id}") {
            params.push(json!({ "name": "id", "in": "path", "required": true,
                                "schema": { "type": "string" } }));
        }
        let answer = (p.answer)(&mut generator);
        let err = |what: &str| {
            json!({ "description": what,
            "content": { "application/json": { "schema": error.clone() } } })
        };
        paths.insert(
            format!("/api/v1{}", p.path),
            json!({ "get": {
                "summary": p.summary,
                "parameters": params,
                "responses": {
                    "200": { "description": "OK",
                             "content": { "application/json": { "schema": answer } } },
                    "400": err("A parameter the endpoint does not take, or out of range."),
                    "401": err("No token, or another."),
                    "403": err("Another site, or a Host that is not this server."),
                    "404": err("No such endpoint, or nothing by that id."),
                },
            }}),
        );
    }
    let schemas = generator.take_definitions(true);
    json!({
        "openapi": "3.1.0",
        "info": {
            "title": "OpenMoat local console API",
            "version": "1",
            "description": "What `openmoat serve` answers on 127.0.0.1 (ADR-157). Every request needs the run's token as `Authorization: Bearer <token>`; only GET is served.",
        },
        "servers": [{ "url": "http://127.0.0.1:{port}", "variables": { "port": { "default": "0" } } }],
        "security": [{ "token": [] }],
        "paths": paths,
        "components": {
            "schemas": schemas,
            "securitySchemes": { "token": { "type": "http", "scheme": "bearer" } },
        },
    })
}

#[test]
fn the_committed_openapi_document_is_generated_from_the_types() {
    let path = concat!(env!("CARGO_MANIFEST_DIR"), "/openapi.json");
    let mut text = serde_json::to_string_pretty(&document()).unwrap();
    text.push('\n');
    if std::env::var_os("OPENMOAT_WRITE_OPENAPI").is_some() {
        std::fs::write(path, &text).unwrap();
    }
    let committed = std::fs::read_to_string(path).unwrap_or_default();
    assert!(
        committed == text,
        "crates/openmoat-api/openapi.json differs from the types; regenerate it with \
         OPENMOAT_WRITE_OPENAPI=1 cargo test -p openmoat-api openapi"
    );
}

#[test]
fn every_routed_endpoint_is_in_the_document() {
    let doc = document();
    let paths = doc["paths"].as_object().unwrap();
    assert_eq!(paths.len(), PATHS.len());
    for p in PATHS {
        let name = p.path.trim_start_matches('/').split('/').next().unwrap();
        let head = format!(
            "GET /api/v1/{name}{} HTTP/1.1\r\nHost: 127.0.0.1:1\r\n\r\n",
            if p.path.ends_with("{id}") {
                if name == "machines" {
                    "/local".to_owned()
                } else {
                    format!("/{}", "a".repeat(64))
                }
            } else {
                String::new()
            }
        );
        let req = crate::http::parse(head.as_bytes()).unwrap().unwrap();
        assert!(
            matches!(crate::route::route(&req), Ok(crate::Route::Api(_))),
            "{}",
            p.path
        );
    }
}
