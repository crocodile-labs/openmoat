use super::super::macos_system_link;

/// macOS's fixed links (`/etc`, `/tmp`, `/var` into `/private`) are followed
/// the same on every machine, so the profile reads the same wherever it is made.
#[test]
fn macos_system_links_are_followed_on_every_platform() {
    assert_eq!(
        macos_system_link("/etc/openmoat/**").as_deref(),
        Some("/private/etc/openmoat/**")
    );
    assert_eq!(macos_system_link("/tmp").as_deref(), Some("/private/tmp"));
    assert_eq!(macos_system_link("/etcetera/x"), None);
    assert_eq!(macos_system_link("/Library/x"), None);
}
