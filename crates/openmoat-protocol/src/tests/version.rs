//! Versions (ADR-152 decision 3): the current and the previous minor are
//! read, anything else refused, and a message of another major is refused
//! before its body is read.

use crate::version::{CURRENT, Refusal, Version};

#[test]
fn a_receiver_reads_its_minor_and_the_one_before() {
    let receiver = Version::new(1, 3);
    for (sent, expected) in [
        (Version::new(1, 3), Ok(())),
        (Version::new(1, 2), Ok(())),
        (Version::new(1, 1), Err(Refusal::TooOld)),
        (Version::new(1, 0), Err(Refusal::TooOld)),
        (Version::new(1, 4), Err(Refusal::TooNew)),
        (Version::new(2, 3), Err(Refusal::UnknownMajor)),
        (Version::new(0, 3), Err(Refusal::UnknownMajor)),
    ] {
        assert_eq!(receiver.accepts(sent), expected, "{sent}");
    }
    assert_eq!(Version::new(1, 0).accepts(Version::new(1, 0)), Ok(()));
}

#[test]
fn negotiation_picks_a_version_the_receiver_reads() {
    let receiver = Version::new(1, 3);
    for (sender, expected) in [
        (Version::new(1, 3), Ok(Version::new(1, 3))),
        (Version::new(1, 2), Ok(Version::new(1, 2))),
        (Version::new(1, 4), Ok(Version::new(1, 3))),
        (Version::new(1, 5), Err(Refusal::TooNew)),
        (Version::new(1, 1), Err(Refusal::TooOld)),
        (Version::new(2, 0), Err(Refusal::UnknownMajor)),
    ] {
        let got = sender.negotiate(receiver);
        assert_eq!(got, expected, "{sender}");
        if let Ok(v) = got {
            assert_eq!(receiver.accepts(v), Ok(()));
        }
    }
}

#[test]
fn versions_are_written_major_dot_minor() {
    assert_eq!(CURRENT.to_string(), "1.1");
    assert_eq!(serde_json::to_string(&CURRENT).unwrap(), "\"1.1\"");
    assert_eq!("12.34".parse::<Version>(), Ok(Version::new(12, 34)));
    for bad in [
        "1", "1.", ".1", "1.0.0", "01.0", "1.01", "+1.0", "1.-1", "a.b", "", "70000.0",
    ] {
        assert!(bad.parse::<Version>().is_err(), "{bad}");
    }
}

#[test]
fn a_message_of_another_major_is_refused_before_its_body_is_read() {
    let other = br#"{"v": "2.0", "anything": ["the body is never read"]}"#;
    let error = Version::check_message(other).unwrap_err();
    assert!(error.to_string().contains("major"), "{error}");
    assert_eq!(
        Version::check_message(br#"{"v": "1.0"}"#),
        Ok(Version::new(1, 0))
    );
    assert_eq!(
        Version::check_message(br#"{"v": "1.1"}"#),
        Ok(Version::new(1, 1)),
        "a 1.1 receiver reads 1.0 and 1.1"
    );
    assert!(Version::check_message(br#"{"v": "1.2"}"#).is_err());
    for bad in [
        &br#"{"version": "1.0"}"#[..],
        b"[]",
        b"{\"v\": 1}",
        b"not json",
    ] {
        assert!(Version::check_message(bad).is_err());
    }
}
