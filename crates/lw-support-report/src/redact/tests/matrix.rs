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

/// Task 0599: the redactor masks a secret and no more. `[X]` stands for the mask, `S` for a secret.
/// The first rows showed too little or too much before; the rest are secrets that the first rows
/// must not uncover (scheme, separator, blank line, punctuation, quote, a second secret).
#[test]
fn a_mask_covers_the_secret_and_no_plain_text() {
    let rows = [
        // (1) A blank line or punctuation ends the wait after a scheme word.
        ("the bearer. Next words", "the bearer. Next words"),
        ("the bearer, then words", "the bearer, then words"),
        ("(the bearer) then words", "(the bearer) then words"),
        ("the bearer ) then words", "the bearer ) then words"),
        ("the bearer - then words", "the bearer - then words"),
        ("Bearer\n\nNext words", "Bearer\n\nNext words"),
        ("bearer:\r\n\r\n2026-03-02 words", "bearer:\r\n\r\n2026-03-02 words"),
        ("Authorization: Basic\n \nNext words", "Authorization: Basic\n \nNext words"),
        // (2) The credential of a header is masked whole.
        ("Authorization: Basic :a&S end", "Authorization: Basic [X] end"),
        ("Authorization: Bearer =a&S end", "Authorization: Bearer [X] end"),
        // (3) A key word inside a quoted secret is no key.
        ("bearer \"token foo\" = bar", "bearer \"[X]\" = bar"),
        // A word that looks like a secret stays masked after a blank line or punctuation.
        ("bearer. S end", "bearer. [X] end"),
        ("bearer, hunter2 end", "bearer, [X] end"),
        ("bearer. my_pass&word end", "bearer. [X] end"),
        ("bearer - S end", "bearer - [X] end"),
        ("bearer:\n\nS end", "bearer:\n\n[X] end"),
        ("Bearer\n\n\n12345678 end", "Bearer\n\n\n[X] end"),
        ("Bearer\n\nabcdefghijklmnopqrstuvwxyz end", "Bearer\n\n[X] end"),
        ("Authorization: Basic\n\nS end", "Authorization: Basic\n\n[X] end"),
        // Punctuation right after the scheme of a header, or an opening one, ends nothing.
        ("Authorization: Bearer, secretword end", "Authorization: Bearer, [X] end"),
        ("bearer ( secretword ) end", "bearer ( [X] ) end"),
        ("\"bearer\" secretword end", "\"bearer\" [X] end"),
        // Review r1 f1: another scheme word after the break keeps the wait.
        ("auth schemes: Bearer, Basic S", "auth schemes: Bearer, Basic [X]"),
        ("bearer. Basic S end", "bearer. Basic [X] end"),
        ("(bearer) Basic S end", "(bearer) Basic [X] end"),
        ("Authorization: Bearer\n\nBasic S end", "Authorization: Bearer\n\nBasic [X] end"),
        ("token=Bearer\n\nBasic S end", "token=[X]\n\nBasic [X] end"),
        ("Bearer, Digest nonce=n, response=S", "Bearer, Digest [X]"),
        ("bearer. Basic setup done", "bearer. Basic setup done"),
        ("bearer, \"Basic two words\" end", "bearer, \"[X]\" end"),
        // Review r1 f2: only a plain word, a date or a time is text there.
        ("bearer, HUNTERWORD end", "bearer, [X] end"),
        ("bearer. ABCD-EFGH end", "bearer. [X] end"),
        ("bearer, 1234-5678 end", "bearer, [X] end"),
        ("bearer, 1234-56-78 end", "bearer, [X] end"),
        ("bearer, user:secretword end", "bearer, [X] end"),
        ("bearer. secret/word end", "bearer. [X] end"),
        ("bearer. secret!word end", "bearer. [X] end"),
        ("bearer. +15550100 end", "bearer. [X] end"),
        ("bearer - password= S end", "bearer - password=[X] [X] end"),
        ("bearer, password=S end", "bearer, password=[X] end"),
        ("bearer, token=a,S end", "bearer, [X] end"),
        ("bearer, \" secretword \" end", "bearer, \" [X] \" end"),
        ("bearer. Re-sent, don't ask", "bearer. Re-sent, don't ask"),
        ("bearer. don't ask", "bearer. don't ask"),
        ("bearer, 09:15:30 words", "bearer, 09:15:30 words"),
        ("bearer. 2026-03-02T09:15:30Z words", "bearer. 2026-03-02T09:15:30Z words"),
        // A separator or a quote after the break announces a value again.
        ("bearer.\n\n= secretword end", "bearer.\n\n= [X] end"),
        ("bearer\n\n=\"two words\" end", "bearer\n\n=\"[X]\" end"),
        ("bearer, \"two words\" end", "bearer, \"[X]\" end"),
        // The key of the next line keeps its own value.
        ("bearer:\n\npassword=S end", "bearer:\n\npassword=[X] end"),
        ("Authorization: Basic\n\ntoken = S end", "Authorization: Basic\n\ntoken = [X] end"),
        // A quoted value of two words, and a second secret after the first.
        ("Authorization: Basic =\"two words\" end", "Authorization: Basic =\"[X]\" end"),
        ("bearer: =\"two words\" end", "bearer: =\"[X]\" end"),
        ("bearer S password=S end", "bearer [X] password=[X] end"),
        ("bearer \"token foo\" password = S end", "bearer \"[X]\" password = [X] end"),
        ("bearer my_token = S end", "bearer [X] = [X] end"),
        ("bearer \"my_token\" = S end", "bearer \"[X]\" = [X] end"),
    ];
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
    assert!(failed.is_empty(), "{} rows fail:\n{}", failed.len(), failed.join("\n"));
}

/// Review 0599 r1: after every way to announce a credential and every break after it, no secret
/// is shown. The one exception, a plain word of letters, is in `is_plain_text`.
#[test]
fn a_break_after_a_scheme_word_shows_no_secret() {
    let heads = ["bearer", "(Bearer", "bearer:", "Authorization: Bearer", "Authorization: Basic"];
    let breaks =
        [" ", ". ", ", ", ") ", "\" ", " - ", " ( ", "\n", "\n\n", ".\r\n\r\n", ", Basic ", "\n\nBasic ", ". Digest n=1, r=", ". Bearer "];
    let secrets = [
        SECRET,
        "HUNTERWORD",
        "ABCD-EFGH",
        "1234-5678",
        "87654321",
        "+15550100",
        "user:hunterword",
        "hunter/word",
        "hunter!word",
        "hunter_word",
        "hunter2",
        "'hunterword'",
        "hunterwordhunterword",
        "password=hunterword",
        "eyJh.eyJz.sig",
    ];
    let mut failed: Vec<String> = Vec::new();
    for head in heads {
        for brk in breaks {
            for secret in secrets {
                let raw = format!("log {head}{brk}{secret}");
                // The value: without the key that the text can keep.
                let value = secret.trim_start_matches("password=").trim().trim_matches('\'');
                let leaks = LEVELS.into_iter().filter(|level| red(*level, &raw).contains(value));
                failed.extend(leaks.map(|level| format!("{level:?} {raw:?}")));
            }
        }
    }
    assert!(failed.is_empty(), "{} leaks:\n{}", failed.len(), failed.join("\n"));
}

#[test]
fn plain_words_stay_as_they_are() {
    for raw in ["basic setup done", "the key =5 here", "tokens =5"] {
        for level in LEVELS {
            assert_eq!(red(level, raw), raw, "{level:?}");
        }
    }
}
