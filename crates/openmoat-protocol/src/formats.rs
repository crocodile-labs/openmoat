//! The names of the formats live delivery already sends to a person's own
//! sinks (ADR-081, ADR-119, `docs/DELIVERY.md`), defined once here so every
//! format that leaves a machine is named in this crate. The bodies are built
//! by `openmoat-audit` (`delivery.rs`) and the CLI (`commands/inventory`).

/// The `format` of a webhook body of audit events.
pub const WEBHOOK_FORMAT: &str = "openmoat-delivery-v1";

/// The `format` of a webhook body carrying an inventory's OCSF events.
pub const INVENTORY_DELIVERY_FORMAT: &str = "openmoat-inventory-delivery-v1";

/// The `format` of `openmoat inventory --format json`'s document.
pub const INVENTORY_FORMAT: &str = "openmoat-inventory-v1";

/// The OCSF schema version of the inventory's events.
pub const OCSF_VERSION: &str = "1.3.0";
