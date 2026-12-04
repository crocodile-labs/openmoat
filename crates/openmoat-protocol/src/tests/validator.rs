//! A JSON Schema validator for exactly the keywords the generated schemas
//! use, so the examples and the client's messages are checked against the
//! schemas themselves, not only against the types. [`unknown_keywords`]
//! fails the suite when a schema starts using a keyword this file does not
//! implement, so a schema can never say more than the test checks.

use regex::Regex;
use serde_json::Value;

/// Keywords [`Validator::validate`] implements.
const IMPLEMENTED: &[&str] = &[
    "$ref",
    "$defs",
    "type",
    "properties",
    "required",
    "additionalProperties",
    "items",
    "enum",
    "const",
    "minimum",
    "maximum",
    "pattern",
    "maxLength",
    "anyOf",
    "oneOf",
];

/// Keywords that only describe and never change whether a document is valid.
const ANNOTATIONS: &[&str] = &[
    "$schema",
    "$id",
    "title",
    "description",
    "format",
    "default",
];

/// Validates documents against one root schema.
pub struct Validator<'a> {
    root: &'a Value,
}

impl<'a> Validator<'a> {
    pub fn new(root: &'a Value) -> Self {
        Self { root }
    }

    /// Every way `instance` breaks the root schema, each with its path.
    pub fn validate(&self, instance: &Value) -> Vec<String> {
        let mut out = Vec::new();
        self.check(self.root, instance, "", &mut out);
        out
    }

    fn resolve(&self, reference: &str) -> &'a Value {
        let pointer = reference.strip_prefix('#').unwrap();
        self.root
            .pointer(pointer)
            .unwrap_or_else(|| panic!("no {reference}"))
    }

    fn passes(&self, schema: &Value, v: &Value) -> bool {
        let mut out = Vec::new();
        self.check(schema, v, "", &mut out);
        out.is_empty()
    }

    fn check(&self, schema: &Value, v: &Value, at: &str, out: &mut Vec<String>) {
        match schema {
            Value::Bool(true) => return,
            Value::Bool(false) => return out.push(format!("{at}: nothing is allowed here")),
            _ => {}
        }
        if let Some(r) = schema.get("$ref").and_then(Value::as_str) {
            self.check(self.resolve(r), v, at, out);
        }
        if let Some(t) = schema.get("type") {
            let names: Vec<&str> = match t {
                Value::Array(list) => list.iter().filter_map(Value::as_str).collect(),
                other => vec![other.as_str().unwrap()],
            };
            if !names.iter().any(|n| has_type(v, n)) {
                return out.push(format!("{at}: {v} is not of type {t}"));
            }
        }
        if let Some(Value::Array(values)) = schema.get("enum")
            && !values.contains(v)
        {
            out.push(format!("{at}: {v} is not one of {values:?}"));
        }
        if let Some(c) = schema.get("const")
            && c != v
        {
            out.push(format!("{at}: {v} is not {c}"));
        }
        if let Some(n) = v.as_f64() {
            let min = schema.get("minimum").and_then(Value::as_f64);
            let max = schema.get("maximum").and_then(Value::as_f64);
            if min.is_some_and(|m| n < m) || max.is_some_and(|m| n > m) {
                out.push(format!("{at}: {n} is out of range"));
            }
        }
        if let (Some(p), Some(text)) = (schema.get("pattern").and_then(Value::as_str), v.as_str())
            && !Regex::new(p).unwrap().is_match(text)
        {
            out.push(format!("{at}: `{text}` does not match {p}"));
        }
        if let (Some(max), Some(text)) =
            (schema.get("maxLength").and_then(Value::as_u64), v.as_str())
            && text.chars().count() as u64 > max
        {
            out.push(format!("{at}: `{text}` is longer than {max}"));
        }
        if let Some(object) = v.as_object() {
            let properties = schema.get("properties").and_then(Value::as_object);
            for name in schema
                .get("required")
                .and_then(Value::as_array)
                .into_iter()
                .flatten()
                .filter_map(Value::as_str)
            {
                if !object.contains_key(name) {
                    out.push(format!("{at}: missing `{name}`"));
                }
            }
            for (key, value) in object {
                let here = format!("{at}.{key}");
                match (
                    properties.and_then(|p| p.get(key)),
                    schema.get("additionalProperties"),
                ) {
                    (Some(sub), _) => self.check(sub, value, &here, out),
                    (None, Some(Value::Bool(false))) => out.push(format!("{here}: not allowed")),
                    (None, Some(sub)) if sub.is_object() => self.check(sub, value, &here, out),
                    _ => {}
                }
            }
        }
        if let (Some(items), Some(list)) = (schema.get("items"), v.as_array()) {
            for (i, item) in list.iter().enumerate() {
                self.check(items, item, &format!("{at}[{i}]"), out);
            }
        }
        if let Some(Value::Array(any)) = schema.get("anyOf")
            && !any.iter().any(|s| self.passes(s, v))
        {
            out.push(format!("{at}: {v} matches no anyOf branch"));
        }
        if let Some(Value::Array(one)) = schema.get("oneOf") {
            let matched = one.iter().filter(|s| self.passes(s, v)).count();
            if matched != 1 {
                out.push(format!(
                    "{at}: {v} matches {matched} oneOf branches, not one"
                ));
            }
        }
    }
}

fn has_type(v: &Value, name: &str) -> bool {
    match name {
        "object" => v.is_object(),
        "array" => v.is_array(),
        "string" => v.is_string(),
        "boolean" => v.is_boolean(),
        "null" => v.is_null(),
        "integer" => v.is_i64() || v.is_u64(),
        "number" => v.is_number(),
        other => panic!("unknown type {other}"),
    }
}

/// Every keyword of `schema` this validator neither implements nor knows to
/// be an annotation, with where it is.
pub fn unknown_keywords(schema: &Value, at: &str, out: &mut Vec<String>) {
    let object = match schema {
        Value::Bool(_) => return,
        Value::Object(object) => object,
        _ => {
            return out.push(format!(
                "{at}: a schema that is neither an object nor a boolean"
            ));
        }
    };
    for (key, value) in object {
        let here = format!("{at}/{key}");
        match key.as_str() {
            "properties" | "$defs" => {
                for (name, sub) in value.as_object().into_iter().flatten() {
                    unknown_keywords(sub, &format!("{here}/{name}"), out);
                }
            }
            "anyOf" | "oneOf" => {
                for (i, sub) in value.as_array().into_iter().flatten().enumerate() {
                    unknown_keywords(sub, &format!("{here}/{i}"), out);
                }
            }
            "items" | "additionalProperties" => unknown_keywords(value, &here, out),
            k if IMPLEMENTED.contains(&k) || ANNOTATIONS.contains(&k) => {}
            k => out.push(format!(
                "{here}: keyword `{k}` is not implemented by the test"
            )),
        }
    }
}
