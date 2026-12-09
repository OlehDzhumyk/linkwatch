//! The `Title` header of a push (task 0456). ntfy reads UTF-8 in a header, but a proxy or a library
//! on the way can change the bytes (the reader sees `?`). A non-ASCII title goes as RFC 2047
//! encoded-words in base64, which ntfy decodes since v2.4.0 (docs.ntfy.sh/publish, "Message title").
//! An ASCII title stays as it is.

const START: &str = "=?UTF-8?B?";
const END: &str = "?=";
/// An encoded-word has at most 75 characters (RFC 2047 section 2). Without the 12 of `START` and
/// `END`, 63 base64 characters stay: 45 bytes of text. A longer title is split in several words.
const WORD_BYTES: usize = 45;
const BASE64: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";

/// The header value for `title`: the same text for ASCII, else words of whole characters that a
/// space separates (a reader joins the words and drops the spaces).
pub(crate) fn header_value(title: &str) -> String {
    if title.is_ascii() {
        return title.to_string();
    }
    let mut words: Vec<String> = Vec::new();
    let mut chunk = String::new();
    for ch in title.chars() {
        if chunk.len() + ch.len_utf8() > WORD_BYTES {
            words.push(word(&chunk));
            chunk.clear();
        }
        chunk.push(ch);
    }
    words.push(word(&chunk));
    words.join(" ")
}

fn word(text: &str) -> String {
    format!("{START}{}{END}", base64(text.as_bytes()))
}

fn base64(bytes: &[u8]) -> String {
    let mut out = String::with_capacity(bytes.len().div_ceil(3) * 4);
    for group in bytes.chunks(3) {
        let n = group.iter().enumerate().fold(0u32, |acc, (i, &b)| acc | u32::from(b) << (16 - 8 * i));
        for k in 0..4 {
            if k <= group.len() {
                out.push(BASE64[(n >> (18 - 6 * k) & 63) as usize] as char);
            } else {
                out.push('=');
            }
        }
    }
    out
}
