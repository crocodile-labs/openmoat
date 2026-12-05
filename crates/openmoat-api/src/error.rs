//! The API's error codes: one variant per code, with its HTTP status and the
//! console's error kind for that status (ADR-160). `spec/facts/errors.json`
//! is the source; a test checks this table against it, and the console's
//! kinds are tested against the same file.

/// Why a request was refused. The body is `{"error": code, "message": …}`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ApiError {
    /// 400: a malformed request head, query or parameter, or a `GET` with a body.
    BadRequest,
    /// 401: the run's token is missing or wrong.
    Unauthorised,
    /// 403: the `Host`, `Origin` or `Sec-Fetch-Site` header is not this server's.
    Forbidden,
    /// 404: no such endpoint, file or item.
    NotFound,
    /// 405: anything but `GET`; the API is read-only.
    MethodNotAllowed,
    /// 408: the request head did not arrive in time.
    RequestTimeout,
    /// 431: the request head is longer than the API reads.
    HeadTooLarge,
    /// 500: the answer could not be built.
    Server,
}

impl ApiError {
    /// Every code, in the order of `errors.json`.
    pub const ALL: [Self; 8] = [
        Self::BadRequest,
        Self::Unauthorised,
        Self::Forbidden,
        Self::NotFound,
        Self::MethodNotAllowed,
        Self::RequestTimeout,
        Self::HeadTooLarge,
        Self::Server,
    ];

    /// The code a response's `error` field carries.
    #[must_use]
    pub const fn code(self) -> &'static str {
        match self {
            Self::BadRequest => "bad-request",
            Self::Unauthorised => "unauthorised",
            Self::Forbidden => "forbidden",
            Self::NotFound => "not-found",
            Self::MethodNotAllowed => "method-not-allowed",
            Self::RequestTimeout => "request-timeout",
            Self::HeadTooLarge => "head-too-large",
            Self::Server => "server",
        }
    }

    /// The HTTP status.
    #[must_use]
    pub const fn status(self) -> u16 {
        match self {
            Self::BadRequest => 400,
            Self::Unauthorised => 401,
            Self::Forbidden => 403,
            Self::NotFound => 404,
            Self::MethodNotAllowed => 405,
            Self::RequestTimeout => 408,
            Self::HeadTooLarge => 431,
            Self::Server => 500,
        }
    }

    /// The console's error kind for this status (`ConsoleDataErrorKind`).
    #[must_use]
    pub const fn console_kind(self) -> &'static str {
        match self {
            Self::Unauthorised => "unauthorised",
            Self::Forbidden => "forbidden",
            Self::NotFound => "not-found",
            Self::BadRequest
            | Self::MethodNotAllowed
            | Self::RequestTimeout
            | Self::HeadTooLarge
            | Self::Server => "server",
        }
    }

    /// Whether the same request may succeed when sent again unchanged.
    #[must_use]
    pub const fn retryable(self) -> bool {
        matches!(self, Self::RequestTimeout | Self::Server)
    }
}

#[cfg(test)]
mod tests {
    use super::ApiError;

    fn registry() -> serde_json::Value {
        let path = concat!(env!("CARGO_MANIFEST_DIR"), "/../../spec/facts/errors.json");
        serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap()
    }

    #[test]
    fn the_codes_are_exactly_the_registry_s() {
        let facts = registry();
        let listed: Vec<serde_json::Value> = ApiError::ALL
            .iter()
            .map(|e| {
                serde_json::json!({
                    "code": e.code(),
                    "status": e.status(),
                    "console_kind": e.console_kind(),
                    "retryable": e.retryable(),
                })
            })
            .collect();
        assert_eq!(
            facts["codes"].as_array().unwrap(),
            &listed,
            "spec/facts/errors.json and ApiError differ; change both together (ADR-160)"
        );
    }

    #[test]
    fn every_console_kind_is_one_the_console_handles() {
        let facts = registry();
        let kinds = facts["console_kinds"].as_array().unwrap();
        for e in ApiError::ALL {
            assert!(kinds.iter().any(|k| k == e.console_kind()), "{e:?}");
        }
    }

    #[test]
    fn codes_and_statuses_are_unique() {
        for (i, a) in ApiError::ALL.iter().enumerate() {
            for b in &ApiError::ALL[i + 1..] {
                assert_ne!(a.code(), b.code());
                assert_ne!(a.status(), b.status());
            }
        }
    }
}
