use super::*;

/// The proxy CA's key and certificate, and the key session credentials are
/// signed with, are never readable by the commands of `openmoat run`: with
/// the CA key a command could sign a leaf for a terminated host, and with the
/// session key a credential for any session. On either disk, in either case.
#[test]
fn the_proxy_keys_are_never_readable() {
    let home = crate::home::Home::at("/Users/me/.moat".into());
    let rule = "; deny kernel-self (fs.read)\n";
    let mut keys = crate::proxy_ca::files(&home);
    keys.push(crate::proxy_session::key_path(&home));
    for insensitive in [false, true] {
        let profile = generated_on(DEFAULT_POLICY, &session(Some(18080)), insensitive).profile;
        for key in &keys {
            let key = key.to_string_lossy();
            assert!(rule_matches(&profile, rule, &key), "{key}: {profile}");
            // the temporary files they are written through, and another case
            let tmp = format!("{key}.123.456.tmp");
            assert!(rule_matches(&profile, rule, &tmp), "{tmp}");
            if insensitive {
                let upper = key.replace("proxy", "PROXY");
                assert!(rule_matches(&profile, rule, &upper), "{upper}");
            }
        }
    }
}
