//! Strings with a fixed shape: each is a newtype that holds only text its
//! check accepts, read back through the same check when deserialised, and
//! described in the JSON Schema by the same shape as a pattern. The crate's
//! tests hold each check and its pattern to the same samples.

/// Defines `$name`, a string `$check` accepts, `$pattern` in the schema. With
/// `secret` first, its `Debug` shows no part of the value.
macro_rules! shaped {
    (secret $(#[$doc:meta])* $name:ident, $why:literal, $pattern:literal, $check:expr) => {
        $crate::shaped::shaped!(@body $(#[$doc])* $name, $why, $pattern, $check);

        impl std::fmt::Debug for $name {
            fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
                f.write_str(concat!(stringify!($name), "(..)"))
            }
        }
    };
    ($(#[$doc:meta])* $name:ident, $why:literal, $pattern:literal, $check:expr) => {
        $crate::shaped::shaped!(@body $(#[$doc])* $name, $why, $pattern, $check);

        impl std::fmt::Debug for $name {
            fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
                f.debug_tuple(stringify!($name)).field(&self.0).finish()
            }
        }

        impl std::fmt::Display for $name {
            fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
                f.write_str(&self.0)
            }
        }
    };
    (@body $(#[$doc:meta])* $name:ident, $why:literal, $pattern:literal, $check:expr) => {
        $(#[$doc])*
        #[derive(Clone, PartialEq, Eq, Hash, PartialOrd, Ord)]
        pub struct $name(String);

        impl $name {
            /// The pattern every value matches, as the JSON Schema states it.
            pub const PATTERN: &'static str = $pattern;

            /// `text` when it has the shape.
            fn checked(text: String) -> Result<Self, $crate::ProtocolError> {
                let check: fn(&str) -> bool = $check;
                if check(&text) {
                    Ok(Self(text))
                } else {
                    Err($crate::ProtocolError::Invalid {
                        what: stringify!($name),
                        why: $why,
                    })
                }
            }

            /// The text.
            #[must_use]
            pub fn as_str(&self) -> &str {
                &self.0
            }
        }

        impl serde::Serialize for $name {
            fn serialize<S: serde::Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
                s.serialize_str(&self.0)
            }
        }

        impl<'de> serde::Deserialize<'de> for $name {
            fn deserialize<D: serde::Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
                let text = <String as serde::Deserialize>::deserialize(d)?;
                Self::checked(text).map_err(serde::de::Error::custom)
            }
        }

        #[cfg(any(test, feature = "schema"))]
        impl schemars::JsonSchema for $name {
            fn schema_name() -> std::borrow::Cow<'static, str> {
                stringify!($name).into()
            }

            fn json_schema(_: &mut schemars::SchemaGenerator) -> schemars::Schema {
                schemars::json_schema!({
                    "description": $why,
                    "type": "string",
                    "pattern": $pattern,
                })
            }
        }
    };
}

pub(crate) use shaped;

/// A shaped type's name, its pattern and its check, for the tests.
#[cfg(test)]
pub(crate) type Check = (&'static str, &'static str, fn(&str) -> bool);

/// Whether `text` is `min..=max` characters, each one `allowed` accepts.
pub(crate) fn chars(text: &str, min: usize, max: usize, allowed: fn(char) -> bool) -> bool {
    (min..=max).contains(&text.chars().count()) && text.chars().all(allowed)
}

/// Lowercase hexadecimal digits.
pub(crate) fn lower_hex(c: char) -> bool {
    c.is_ascii_digit() || ('a'..='f').contains(&c)
}

/// The `N` bytes `text` writes as `2 * N` hex digits, either case.
pub(crate) fn unhex<const N: usize>(text: &str) -> Option<[u8; N]> {
    let digits = text.as_bytes();
    if digits.len() != 2 * N || !digits.iter().all(u8::is_ascii_hexdigit) {
        return None;
    }
    // Built from the digits alone, with no placeholder bytes to fill in.
    let (pairs, _) = digits.as_chunks::<2>();
    let bytes = pairs
        .iter()
        .map(|pair| u8::from_str_radix(std::str::from_utf8(pair).ok()?, 16).ok())
        .collect::<Option<Vec<u8>>>()?;
    bytes.try_into().ok()
}

/// `text` as lowercase hexadecimal.
pub(crate) fn hex(bytes: &[u8]) -> String {
    use std::fmt::Write as _;
    bytes.iter().fold(String::new(), |mut out, b| {
        let _ = write!(out, "{b:02x}");
        out
    })
}
