//! The spellings of a secret: every key with every separator and quote, at every level that
//! redacts (task 0171). A new spelling is a new entry of one of these lists. The secret is a made-up
//! value (`user:pass` in base64).

use super::red;
use crate::RedactionLevel;

/// A key, and what stands between its separator and the secret (the scheme of a header value).
const KEYS: [(&str, &str); 15] = [
    ("password", ""),
    ("passwd", ""),
    ("secret", ""),
    ("token", ""),
    ("api_key", ""),
    ("x-api-key", ""),
    ("psk", ""),
    // A key and a scheme word at once: spaces around `=` or `:` leaked (task 0260).
    ("bearer", ""),
    ("Authorization", "Bearer "),
    ("Authorization", "Basic "),
    // The secret is not in the first word of a `Digest` value.
    ("Authorization", "Digest nonce=n, response="),
    // No scheme and a scheme that no list knows (task 0247).
    ("Authorization", ""),
    ("Authorization", "Token "),
    ("Proxy-Authorization", ""),
    ("Proxy-Authorization", "Token "),
];
/// Each strong key also takes each scheme word before its secret (`token=Bearer x`).
const STRONG: [&str; 11] =
    ["password", "passwd", "passphrase", "pwd", "secret", "token", "psk", "apikey", "api_key", "x-api-key", "proxy_auth"];
const SCHEMES: [&str; 3] = ["Bearer ", "Basic ", "Digest nonce=n, response="];
/// With no space, glued to the key (`= `), glued to the value (` =`) and on its own (` = `).
const SEPARATORS: [&str; 8] = ["=", ":", "= ", ": ", " =", " :", " = ", " : "];
/// Around the whole value.
const QUOTES: [&str; 3] = ["", "\"", "'"];
const LEVELS: [RedactionLevel; 2] = [RedactionLevel::Standard, RedactionLevel::Strict];
const SECRET: &str = "dXNlcjpwYXNz";

fn keys() -> impl Iterator<Item = (&'static str, &'static str)> {
    KEYS.into_iter().chain(STRONG.into_iter().flat_map(|key| SCHEMES.map(|scheme| (key, scheme))))
}

/// Why the output of one spelling is wrong, or `None`.
fn fault(out: &str, key: &str, prefix: &str, quote: &str) -> Option<&'static str> {
    // A `Digest` value takes the rest of its line. So does an unquoted `Authorization` value with
    // no scheme or an unknown one: no one can know where it ends. Every other secret takes its own
    // word only.
    let header_line = key.ends_with("Authorization") && matches!(prefix, "" | "Token ") && quote.is_empty();
    let tail = if prefix.starts_with("Digest") || header_line { "\nnext line" } else { " end\nnext line" };
    if out.contains(SECRET) {
        Some("leaked")
    } else if !out.ends_with(tail) {
        Some("lost the text after the secret")
    } else {
        None
    }
}

#[test]
fn every_spelling_of_a_secret_loses_the_value() {
    let mut cases = 0;
    let mut failed = Vec::new();
    for (key, prefix) in keys() {
        for sep in SEPARATORS {
            for quote in QUOTES {
                for level in LEVELS {
                    let raw = format!("log {key}{sep}{quote}{prefix}{SECRET}{quote} end\nnext line");
                    let out = red(level, &raw);
                    cases += 1;
                    if let Some(why) = fault(&out, key, prefix, quote) {
                        failed.push(format!("{why}: {level:?} {raw:?} -> {out:?}"));
                    }
                }
            }
        }
    }
    assert!(failed.is_empty(), "{} of {cases} spellings fail:\n{}", failed.len(), failed.join("\n"));
}

#[test]
fn a_header_or_scheme_word_at_the_end_of_a_line_leaves_the_next_line() {
    let mut failed = Vec::new();
    for head in [
        "Authorization:",
        "Authorization: Basic",
        "Authorization:Basic",
        "Authorization: Bearer",
        "token=Basic",
        "Bearer",
        "bearer:",
        "bearer =",
    ] {
        for line_break in ["\n", "\r\n"] {
            for level in LEVELS {
                let raw = format!("{head}{line_break}Host: x");
                let out = red(level, &raw);
                if !out.ends_with(&format!("{line_break}Host: x")) {
                    failed.push(format!("{level:?} {raw:?} -> {out:?}"));
                }
            }
        }
    }
    assert!(failed.is_empty(), "{} lines lost:\n{}", failed.len(), failed.join("\n"));
}

#[test]
fn a_credential_on_the_next_line_is_masked() {
    let rows = [
        // Task 0260: the credential is on the next line.
        format!("bearer:\n{SECRET}"),
        format!("bearer:\r\n{SECRET}"),
        format!("bearer =\n{SECRET}"),
        format!("bearer\n= {SECRET}"),
        format!("Authorization: Bearer\n{SECRET}"),
        format!("Authorization: Basic\n{SECRET}"),
        format!("token=Bearer\n{SECRET}"),
        format!("bearer:\nBasic {SECRET}"),
        // The next line has a key of its own: that key still gets its value.
        format!("bearer:\npassword={SECRET}"),
        format!("bearer:\npassword = {SECRET}"),
        format!("bearer:\ntoken=Bearer {SECRET}"),
        format!("bearer:\nAuthorization:Basic {SECRET}"),
        format!("bearer:\npassword=\"a {SECRET}\""),
        format!("bearer:\ntoken = {SECRET}"),
        format!("bearer:\n\"password\" :\"{SECRET}\""),
    ];
    let mut failed = Vec::new();
    for row in rows {
        for level in LEVELS {
            let raw = format!("{row} end");
            let out = red(level, &raw);
            if out.contains(SECRET) || !out.ends_with(" end") {
                failed.push(format!("{level:?} {raw:?} -> {out:?}"));
            }
        }
    }
    assert!(failed.is_empty(), "{} rows fail:\n{}", failed.len(), failed.join("\n"));
}

#[test]
fn a_next_line_credential_that_ends_in_a_key_word_is_masked() {
    let mut failed = Vec::new();
    for head in ["bearer:", "Authorization: Bearer", "Authorization: Basic"] {
        for word in ["my_secret_token", "prod-key", "pass", "eyJh.eyJz.sig"] {
            for level in LEVELS {
                let raw = format!("{head}\n{word} end");
                let out = red(level, &raw);
                if out != format!("{head}\n[redacted-token] end") {
                    failed.push(format!("{level:?} {raw:?} -> {out:?}"));
                }
            }
        }
    }
    assert!(failed.is_empty(), "{} rows fail:\n{}", failed.len(), failed.join("\n"));
}

/// `bearer` is a key like `password`: a separator glued to the value reads the same (task 0260).
#[test]
fn a_separator_glued_to_the_value_reads_the_same_after_bearer_and_password() {
    let mut failed = Vec::new();
    for rest in [
        format!("=\" two {SECRET}\" next"),
        format!("=\"a {SECRET}\" end"),
        format!("=Basic {SECRET}"),
        format!(":Basic {SECRET}"),
        format!(":{SECRET}&x=1 ok"),
    ] {
        for level in LEVELS {
            let out = red(level, &format!("bearer {rest}"));
            let want = red(level, &format!("password {rest}")).replacen("password", "bearer", 1);
            if out.contains(SECRET) || out != want {
                failed.push(format!("{level:?} {rest:?} -> {out:?}, want {want:?}"));
            }
        }
    }
    assert!(failed.is_empty(), "{} rows fail:\n{}", failed.len(), failed.join("\n"));
}

/// No value stands between the glued separator and the stop character: the whole token is masked.
#[test]
fn a_glued_separator_with_an_empty_value_does_not_show_the_rest() {
    for glued in ["=&", ":,", "=;"] {
        for level in LEVELS {
            let out = red(level, &format!("bearer {glued}{SECRET} end"));
            assert_eq!(out, "bearer [redacted-token] end", "{level:?} {glued}");
        }
    }
}

/// After `bearer:` the separator is there, so `:a&b` is the value, not a second separator.
#[test]
fn a_value_that_starts_with_a_separator_after_bearer_colon_is_masked_whole() {
    for level in LEVELS {
        assert_eq!(red(level, &format!("bearer: :a&{SECRET} end")), "bearer: [redacted-token] end", "{level:?}");
    }
}

/// Raw text and the wanted output: `S` stands for the secret, `[X]` for the mask.
fn assert_rows(rows: &[(&str, &str)]) {
    let mut failed = Vec::new();
    for (raw, want) in rows {
        let (raw, want) = (raw.replace('S', SECRET), want.replace("[X]", "[redacted-token]"));
        for level in LEVELS {
            let out = red(level, &raw);
            if out != want {
                failed.push(format!("{level:?} {raw:?} -> {out:?}, want {want:?}"));
            }
        }
    }
    assert!(failed.is_empty(), "{} checks fail:\n{}", failed.len(), failed.join("\n"));
}

/// Task 0599: `:a&x` after the scheme word of a header is the credential, not a separator and a
/// value, so the part after `&` is masked too.
#[test]
fn a_header_credential_that_starts_with_a_separator_is_masked_whole() {
    assert_rows(&[
        ("Authorization: Basic :a&S end", "Authorization: Basic :[X] end"),
        ("Authorization: Bearer =a&S end", "Authorization: Bearer =[X] end"),
        ("Authorization: \"Basic :a&S\" end", "Authorization: \"Basic :[X]\" end"),
        // What the token says about the next ones stays true.
        ("Authorization: Basic =\"two S\" end", "Authorization: Basic =\"[X]\" end"),
        ("Authorization: Basic :a&password= S end", "Authorization: Basic :[X] [X] end"),
    ]);
}

/// Review 0599 r3: at `strict` a network name is found by the word `ssid` before it and by its
/// quotes, after the credentials are masked. The mask of a credential must not take these away.
#[test]
fn a_masked_header_credential_does_not_show_a_network_name() {
    for (raw, want) in [
        ("Authorization: Basic :a&ssid= MyHome", "Authorization: Basic :[X]&ssid= [N]"),
        ("Authorization: Basic :a&ssid=\"My Home\" end", "Authorization: Basic :[X]&ssid=\"[N]\" end"),
        ("Authorization: Bearer =a&SSID: MyHome", "Authorization: Bearer =[X]&SSID: [N]"),
        // The quote after `x` ends the first name. Without it the second name is outside of quotes.
        ("ssid \"a Authorization: Basic :a&x\" ssid \"MyHome\"", "ssid \"[N]\" ssid \"[N]\""),
    ] {
        let want = want.replace("[X]", "[redacted-token]").replace("[N]", "[hidden-ssid]");
        assert_eq!(red(RedactionLevel::Strict, raw), want, "{raw}");
    }
}

/// Review 0599 r1 and r2: the word after `bearer` is masked in plain text too, also after
/// punctuation, a blank line or a quoted value. Each weaker rule that was tried showed one of these.
#[test]
fn a_word_after_bearer_is_masked_also_where_text_can_go_on() {
    assert_rows(&[
        ("bearer, \"password=correct S\" end", "bearer, \"[X]\" end"),
        ("bearer. abcd-efgh-ijkl-mnop end", "bearer. [X] end"),
        ("bearer \"Authorization: Basic\" S end", "bearer \"[X]:\" [X]"),
        ("bearer \"token foo\" = S", "bearer \"[X]\" = [X]"),
        ("bearer. secretword end", "bearer. [X] end"),
        ("bearer, 1234-5678 end", "bearer, [X] end"),
        ("bearer, token=a,S end", "bearer, [X] end"),
        ("Bearer\n\nsecretword end", "Bearer\n\n[X] end"),
        ("(bearer) Basic S end", "(bearer) [X] [X] end"),
        ("Bearer, Digest nonce=n, response=S", "Bearer, [X] [X]"),
        ("Authorization: Bearer\n\nBasic S end", "Authorization: Bearer\n\n[X] [X] end"),
    ]);
}

#[test]
fn plain_words_stay_as_they_are() {
    for raw in ["basic setup done", "the key =5 here", "tokens =5"] {
        for level in LEVELS {
            assert_eq!(red(level, raw), raw, "{level:?}");
        }
    }
}
