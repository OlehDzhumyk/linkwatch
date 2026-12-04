//! The spellings of a secret: every key with every separator and quote, at every level that
//! redacts (task 0171). A new spelling is a new entry of one of these lists. The secret is a made-up
//! value (`user:pass` in base64).

use super::red;
use crate::RedactionLevel;

/// A key, and what stands between its separator and the secret (the scheme of a header value).
const KEYS: [(&str, &str); 10] = [
    ("password", ""),
    ("passwd", ""),
    ("secret", ""),
    ("token", ""),
    ("api_key", ""),
    ("x-api-key", ""),
    ("psk", ""),
    ("Authorization", "Bearer "),
    ("Authorization", "Basic "),
    // The secret is not in the first word of a `Digest` value.
    ("Authorization", "Digest nonce=n, response="),
];
/// With no space, glued to the key (`= `), glued to the value (` =`) and on its own (` = `).
const SEPARATORS: [&str; 8] = ["=", ":", "= ", ": ", " =", " :", " = ", " : "];
/// Around the whole value.
const QUOTES: [&str; 3] = ["", "\"", "'"];
const LEVELS: [RedactionLevel; 2] = [RedactionLevel::Standard, RedactionLevel::Strict];
const SECRET: &str = "dXNlcjpwYXNz";

/// Why the output of one spelling is wrong, or `None`.
fn fault(out: &str, prefix: &str) -> Option<&'static str> {
    // A `Digest` value takes the rest of its line; every other secret takes its own word only.
    let tail = if prefix.starts_with("Digest") { "\nnext line" } else { " end\nnext line" };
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
    for (key, prefix) in KEYS {
        for sep in SEPARATORS {
            for quote in QUOTES {
                for level in LEVELS {
                    let raw = format!("log {key}{sep}{quote}{prefix}{SECRET}{quote} end\nnext line");
                    let out = red(level, &raw);
                    cases += 1;
                    if let Some(why) = fault(&out, prefix) {
                        failed.push(format!("{why}: {level:?} {raw:?} -> {out:?}"));
                    }
                }
            }
        }
    }
    assert!(failed.is_empty(), "{} of {cases} spellings fail:\n{}", failed.len(), failed.join("\n"));
}

#[test]
fn plain_words_stay_as_they_are() {
    for raw in ["basic setup done", "the key =5 here", "tokens =5"] {
        for level in LEVELS {
            assert_eq!(red(level, raw), raw, "{level:?}");
        }
    }
}
