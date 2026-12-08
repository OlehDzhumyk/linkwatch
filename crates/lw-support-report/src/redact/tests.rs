//! Tests for the free-text redaction. Only documentation addresses are used: 192.0.2.x,
//! 2001:db8::, and locally administered MACs (02:00:...).

mod matrix;

use super::Redactor;
use crate::RedactionLevel;

fn red(level: RedactionLevel, raw: &str) -> String {
    Redactor::new(level, &[]).text(raw)
}
fn standard(raw: &str) -> String {
    red(RedactionLevel::Standard, raw)
}
fn strict(raw: &str) -> String {
    red(RedactionLevel::Strict, raw)
}

#[test]
fn mac_keeps_vendor_half_and_masks_device_half_in_every_form() {
    assert_eq!(standard("gw 02:00:5e:11:22:33 up"), "gw 02:00:5e:xx:xx:xx up");
    assert_eq!(standard("02-00-5E-AA-BB-CC"), "02-00-5e-xx-xx-xx");
    assert_eq!(standard("mac 02005eaabbcc."), "mac 02005exxxxxx.");
    assert_eq!(standard("0200.5eaa.bbcc"), "0200.5exx.xxxx");
    // Not a MAC: a 12-digit date, a dotted version, a longer hex string.
    assert_eq!(standard("at 202611291234 v1.2.3"), "at 202611291234 v1.2.3");
    assert_eq!(standard("hash 02005eaabbcc00ff"), "hash 02005eaabbcc00ff");
}

#[test]
fn ipv6_addresses_and_prefixes_are_masked_in_strict_only() {
    let text = "wan 2001:db8:abcd:12::5, lan [2001:db8:ffff::7]:443, pd 2001:db8:1234::/56. ll fe80::1ff:fe23:4567:890a%wlo1 end";
    let out = strict(text);
    for leak in ["abcd", "ffff", "1234", "1ff", "890a", "wlo1"] {
        assert!(!out.contains(leak), "{leak} leaked: {out}");
    }
    assert!(out.contains("2001:db8:1::10"), "{out}");
    assert!(out.contains("2001:db8:1::/56"), "{out}");
    assert!(out.contains("2001:db8::10"), "link-local keeps its own class: {out}");
    assert!(out.contains("]:443") && out.ends_with(" end"), "{out}");
    assert_eq!(standard(text), text, "standard keeps addresses");
}

#[test]
fn ipv4_addresses_and_prefixes_are_masked_in_strict_only() {
    for (raw, want) in [
        ("gw 10.1.2.1 up", "gw 192.0.2.1 up"),
        ("host 10.1.2.77, next", "host 192.0.2.10, next"),
        ("net 10.1.2.0/24 ok", "net 192.0.2.0/24 ok"),
        ("wan 203.0.113.9 ok", "wan 198.51.100.1 ok"),
        // A full stop at the end of a sentence does not hide the address.
        ("lost 10.1.2.77.", "lost 192.0.2.10."),
        ("lost 10.1.2.77. Next 203.0.113.9.", "lost 192.0.2.10. Next 198.51.100.1."),
        ("net 10.1.2.0/24.", "net 192.0.2.0/24."),
        ("(10.1.2.77.)", "(192.0.2.10.)"),
        ("dns 10.1.2.77..\n", "dns 192.0.2.10..\n"),
        // Not an address: a version, a longer dotted number, a host name.
        ("v1.2.3.4.5 and 10.1.2.77.example", "v1.2.3.4.5 and 10.1.2.77.example"),
    ] {
        assert_eq!(strict(raw), want, "{raw}");
        assert_eq!(standard(raw), raw, "standard keeps addresses: {raw}");
    }
}

#[test]
fn ipv6_masking_leaves_other_text_alone() {
    let text = "at 12:30:45.123 ::1 and :: in std::vector xcafe::1 done";
    assert_eq!(strict(text), text);
}

#[test]
fn ssid_forms_are_masked() {
    for raw in [
        r#"{"ssid":"HomeNet","signal":-50}"#,
        "ssid=HomeNet signal=-50",
        "SSID Home Network, signal -50",
        "SSID: Home Network (5 GHz)",
        r#"Ssid "Home Network" ok"#,
        "the SSID is HomeNet",
        "SSID\tHomeNet",
        "ssid=My Home WiFi signal=-50",
        "ssid=My Home WiFi",
        "ssid=Home Net\tfreq=5180",
        "ssid=Home Net, ok",
    ] {
        let out = strict(raw);
        assert!(!out.contains("Home"), "{raw} -> {out}");
        assert!(out.contains("[hidden-ssid]"), "{raw} -> {out}");
    }
    assert!(strict("ssid=HomeNet signal=-50").contains("signal=-50"));
    assert_eq!(strict("ssid=My Home WiFi signal=-50 bssid=02:00:5e:11:22:33"), "ssid=[hidden-ssid] signal=-50 bssid=02:00:5e:xx:xx:xx");
    assert_eq!(strict("ssid=My Home WiFi"), "ssid=[hidden-ssid]");
    assert!(strict("SSID Home Network, signal -50").contains(", signal -50"));
    assert!(strict("SSID Home Net\nline two").contains("\nline two"));
    // Standard keeps names; other words with `ssid` inside are not SSID mentions.
    assert_eq!(standard("SSID HomeNet"), "SSID HomeNet");
    assert_eq!(strict("bssid is 02:00:5e:11:22:33; SSIDs"), "bssid is 02:00:5e:xx:xx:xx; SSIDs");
}

/// Task 0442: `meta.json` stores the target of each path. Where its text reaches a pack, Strict
/// hides the network name and the device half of the gateway MAC; Standard keeps the name.
#[test]
fn a_target_network_loses_its_name_at_strict_only() {
    let target = lw_model::PathTarget {
        iface: "wlo1".into(),
        role: lw_model::IfaceRole::Wifi,
        gateway_ip: "192.0.2.1".parse().ok(),
        gateway_mac: Some("02:00:00:00:00:01".into()),
        subnet: Some("192.0.2.0/24".into()),
        ssid: Some("TestNet".into()),
    };
    let raw = serde_json::to_string(&target).unwrap();
    let (hidden, kept) = (strict(&raw), standard(&raw));
    assert!(hidden.contains(r#""ssid":"[hidden-ssid]""#) && !hidden.contains("TestNet"), "{hidden}");
    assert!(kept.contains(r#""ssid":"TestNet""#), "{kept}");
    for out in [hidden, kept] {
        assert!(out.contains("02:00:00:xx:xx:xx") && !out.contains("00:00:01"), "{out}");
    }
}

#[test]
fn query_secrets_bearer_and_password_are_removed() {
    for (raw, secret) in [
        ("GET /x?a=1&token=s3cr3t&b=2", "s3cr3t"),
        ("Authorization: Bearer abc.def.ghi", "abc.def.ghi"),
        ("GET /cgi Authorization: Basic dXNlcjpodW50ZXIy", "dXNlcjpodW50ZXIy"),
        ("authorization: basic dXNlcjpodW50ZXIy ok", "dXNlcjpodW50ZXIy"),
        ("Proxy-Authorization: BASIC dXNlcjpodW50ZXIy", "dXNlcjpodW50ZXIy"),
        ("Authorization: Digest dXNlcjpodW50ZXIy", "dXNlcjpodW50ZXIy"),
        (r#"{"Authorization": "Basic dXNlcjpodW50ZXIy"}"#, "dXNlcjpodW50ZXIy"),
        (r#"{"Authorization": Basic dXNlcjpodW50ZXIy}"#, "dXNlcjpodW50ZXIy"),
        // `Proxy-Authorization` and a quoted key take the same separators as `Authorization`.
        ("Proxy-Authorization= Basic dXNlcjpodW50ZXIy", "dXNlcjpodW50ZXIy"),
        ("Proxy-Authorization : Basic dXNlcjpodW50ZXIy", "dXNlcjpodW50ZXIy"),
        ("Proxy-Authorization :Bearer abc.def.ghi", "abc.def.ghi"),
        (r#""Authorization"=Basic dXNlcjpodW50ZXIy"#, "dXNlcjpodW50ZXIy"),
        (r#""Authorization":Basic dXNlcjpodW50ZXIy"#, "dXNlcjpodW50ZXIy"),
        (r#""Authorization" =Basic dXNlcjpodW50ZXIy"#, "dXNlcjpodW50ZXIy"),
        ("login password=hunter2 failed", "hunter2"),
        ("wifi password: hunter2 ok", "hunter2"),
        (r#"{"password":"hunter2","a":1}"#, "hunter2"),
        (r#"password="two words" next"#, "words"),
        ("api_key=zzz&x=1", "zzz"),
        // The separator is a token of its own.
        ("login password = hunter2 failed", "hunter2"),
        ("wifi psk : hunter2 ok", "hunter2"),
        (r#"{"password" : "hunter2", "a": 1}"#, "hunter2"),
        ("x=1 token\t=\ts3cr3t", "s3cr3t"),
        // The separator is glued to the value, not to the key.
        ("login password =hunter2 failed", "hunter2"),
        ("wifi psk :hunter2 ok", "hunter2"),
        (r#"{"password" :"hunter2"}"#, "hunter2"),
        ("x-api-key =zzz", "zzz"),
        ("x=1 token\t=s3cr3t", "s3cr3t"),
        ("login password= hunter2 failed", "hunter2"),
        ("wifi psk:\thunter2 ok", "hunter2"),
        (r#"password =" two words" next"#, "words"),
        // Compound keys and quoted keys: the value is the next token.
        ("api_key: zzz ok", "zzz"),
        ("x-api-key: zzz ok", "zzz"),
        ("API_KEY = zzz ok", "zzz"),
        (r#"{"auth": "zzz", "a": 1}"#, "zzz"),
        (r#"{"auth" : "zzz"}"#, "zzz"),
        (r#"{"key": "zzz"}"#, "zzz"),
        // User and password in a URL.
        ("fetch https://admin:hunter2@192.0.2.1/cfg now", "hunter2"),
        ("ftp://u:p%40ss@example.com:21/x", "p%40ss"),
        ("(see http://bob:hunter2@host.example/a?b=1)", "hunter2"),
        ("mqtt://bob:p@ss@192.0.2.1", "p@ss"),
        (r#"u="https://token123@example.com""#, "token123"),
    ] {
        for out in [standard(raw), strict(raw)] {
            assert!(!out.contains(secret), "{raw} -> {out}");
            assert!(out.contains("[redacted-token]"), "{raw} -> {out}");
        }
    }
    assert_eq!(standard("get https://admin:hunter2@example.com/x ok"), "get https://[redacted-token]@example.com/x ok");
    // No user information: an @ in the path or the query is not a user.
    let plain = "see https://example.com/a@b and http://192.0.2.1:8080/x?mail=a@b.example done";
    assert_eq!(standard(plain), plain);
    assert_eq!(standard("GET /x?a=1&token=s3cr3t&b=2"), "GET /x?a=1&token=[redacted-token]&b=2");
    assert_eq!(standard(r#"password="two words" next"#), r#"password="[redacted-token]" next"#);
    assert_eq!(standard("tokens=5 keyboard=us"), "tokens=5 keyboard=us");
    // The scheme word stays; only a word after `Authorization:` triggers the mask.
    assert_eq!(standard("Authorization: Basic dXNlcjpodW50ZXIy"), "Authorization: Basic [redacted-token]");
    assert_eq!(standard("basic setup done"), "basic setup done");
    // Key, separator and scheme word without a space: the credential is the next token.
    assert_eq!(standard("Authorization:Basic dXNlcjpodW50ZXIy ok"), "Authorization:Basic [redacted-token] ok");
    assert_eq!(standard("Authorization=Basic dXNlcjpodW50ZXIy ok"), "Authorization=Basic [redacted-token] ok");
    assert_eq!(standard("Proxy-Authorization:Bearer abc.def ok"), "Proxy-Authorization:Bearer [redacted-token] ok");
    // After `Digest` the whole header value is one secret (`response` allows an offline guess).
    let digest =
        r#"Authorization: Digest username="admin", realm="my realm", nonce="n", uri="/", response="6629fae49393a05397450978507c4ef1""#;
    assert_eq!(standard(digest), "Authorization: Digest [redacted-token]");
    assert_eq!(standard(&format!("{digest}\r\nHost: x.test\nnext")), "Authorization: Digest [redacted-token]\r\nHost: x.test\nnext");
    assert_eq!(standard("Authorization:Digest username=\"a\", cnonce=\"c\"\nok"), "Authorization:Digest [redacted-token]\nok");
    assert_eq!(standard("Authorization: Digest\nok"), "Authorization: Digest\nok");
    // The mask of a `Digest` value ends with its line, also after a key that asks for a value.
    let proxy = standard("Proxy-Authorization: Digest username=a\nnext line");
    assert!(!proxy.contains("username") && proxy.ends_with("\nnext line"), "{proxy}");
    // Task 0156 item 1: the separator glued to the key.
    assert_eq!(standard("Authorization= Basic dXNlcjpwYXNz"), "Authorization= Basic [redacted-token]");
    assert_eq!(standard("the digest basic check is done"), "the digest basic check is done");
    // Plain words stay: `key`, `auth` and `pass` in a sentence are not keys.
    assert_eq!(standard("the key: is here, auth: ok, pass: 3 keys"), "the key: is here, auth: ok, pass: 3 keys");
    assert_eq!(standard("password = hunter2 ok"), "password = [redacted-token] ok");
    assert_eq!(standard("login password =hunter2 failed"), "login password =[redacted-token] failed");
    assert_eq!(standard("psk :hunter2&x=1 ok"), "psk :[redacted-token]&x=1 ok");
    assert_eq!(standard(r#"{"password" :"hunter2"}"#), r#"{"password" :"[redacted-token]"}"#);
    assert_eq!(standard(r#"password =" two words" next"#), r#"password ="[redacted-token]" next"#);
    // A weak word or a non-key word with a glued separator is a plain sentence.
    assert_eq!(standard("the key =5 here, tokens =5"), "the key =5 here, tokens =5");
    assert_eq!(standard("password then =5 and psk is :ok"), "password then =5 and psk is :ok");
    assert_eq!(standard(r#"{"password" : "hunter2"}"#), r#"{"password" : "[redacted-token]"}"#);
}

#[test]
fn more_path_forms_are_removed_after_any_white_space() {
    for (raw, secret) in [
        ("see file:/home/alice/x.log now", "alice"),
        ("url file:///Users/name/x", "name"),
        ("key at /root/.ssh/id", "ssh"),
        ("data in /srv/linkwatch/db", "linkwatch"),
        ("config ~/notes/wifi.txt", "notes"),
        ("one\t/home/alice/a\n/var/lib/b\r\n/etc/c", "alice"),
        ("path=/home/alice/a,next", "alice"),
        ("(see /tmp/alice/a)", "alice"),
        ("C:\\Users\\alice\\a", "alice"),
    ] {
        let out = standard(raw);
        assert!(!out.contains(secret), "{raw} -> {out}");
        assert!(out.contains("[path]"), "{raw} -> {out}");
    }
    assert_eq!(standard("one\t/home/alice/a\n/var/lib/b"), "one\t[path]\n[path]");
    assert_eq!(standard("(see /tmp/alice/a)."), "(see [path]).");
    assert_eq!(standard("see https://example.com/var/x and 3/4 of /dev/null"), "see https://example.com/var/x and 3/4 of /dev/null");
}

#[test]
#[expect(clippy::disallowed_methods, reason = "the test thread bounds the time of a quadratic search; product code starts none")]
fn host_name_replacement_is_whole_word_and_linear_in_the_text() {
    use super::replace_case_insensitive as rep;
    assert_eq!(rep("Host-1 and xhost-1 and HOST-1.", "host-1", "[host]"), "[host] and xhost-1 and [host].");
    assert_eq!(rep("ünï host-1", "host-1", "[host]"), "ünï [host]", "non-ASCII text before the match");
    // A long run before a non-word match and a word match after it. A search that steps one
    // character at a time through the gap reads the gap again at every step: about 5*10^11 byte
    // compares for this input (minutes). The linear search needs a few milliseconds. The test runs
    // it in a thread and waits a fixed time, so a quadratic version fails after that time and
    // does not hang the run. The wait is 1000 times the linear time: a busy host cannot fail it.
    let hay = format!("{}xhost-1 host-1", "-".repeat(1_000_000));
    let (tx, rx) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        let _ = tx.send(rep(&hay, "host-1", "[host]"));
    });
    let out = rx.recv_timeout(std::time::Duration::from_secs(10)).expect("the replacement is not linear in the text");
    assert!(out.ends_with("xhost-1 [host]"));
}
