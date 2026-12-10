use super::name_from;

fn named(text: &str) -> Option<String> {
    name_from(text).map(|name| name.as_str().to_owned())
}

#[test]
fn a_network_name_is_its_first_label_lower_cased() {
    assert_eq!(
        named("Dhanasekarans-MacBook-Air\n").as_deref(),
        Some("dhanasekarans-macbook-air")
    );
    assert_eq!(named("Maya-MBP.local").as_deref(), Some("maya-mbp"));
    assert_eq!(
        named("build-01.ci.example.com").as_deref(),
        Some("build-01")
    );
}

#[test]
fn an_address_is_never_a_name() {
    // `hostname` on a Mac whose network handed out the address: the first label
    // `192` would read "Approve 192 for Kai?".
    assert_eq!(named("192.168.0.57\n"), None);
    assert_eq!(named("10"), None);
    assert_eq!(named("fe80::1"), None);
    assert_eq!(named("192.example.com"), None);
}

#[test]
fn nothing_cloud_cannot_take_is_sent() {
    assert_eq!(named(""), None);
    assert_eq!(named("  \n"), None);
    assert_eq!(named("Maya's MacBook"), None);
    assert_eq!(named(&"a".repeat(64)), None);
}
