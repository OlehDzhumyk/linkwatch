//! The status line and the headers of an HTTP/1.x response.

#[derive(Debug, PartialEq)]
pub(crate) struct Head {
    pub(crate) status: u16,
    /// Lower-cased names, trimmed values.
    headers: Vec<(String, String)>,
}

impl Head {
    pub(crate) fn header(&self, name: &str) -> Option<&str> {
        self.headers.iter().find(|(n, _)| n == name).map(|(_, v)| v.as_str())
    }

    /// True for a web page. No test file is a web page: a captive portal or an error page answers
    /// 200 with one, and its few bytes are not the speed of the line (task 0634).
    pub(crate) fn is_html(&self) -> bool {
        let kind = self.header("content-type").and_then(|v| v.split(';').next()).unwrap_or_default().trim();
        ["text/html", "application/xhtml+xml"].iter().any(|h| kind.eq_ignore_ascii_case(h))
    }
}

/// The starts of a web page, in lower case.
const PAGE_STARTS: [&[u8]; 2] = [b"<!doctype html", b"<html"];

/// Examines the first payload bytes of an answer without a `Content-Type`, over any number of
/// reads. The default examines nothing.
#[derive(Debug, Default)]
pub(crate) struct PageSniff {
    /// The lower-case start of the payload after white space; None when the answer is known.
    start: Option<Vec<u8>>,
}

impl PageSniff {
    pub(crate) fn of(head: &Head) -> Self {
        let typed = head.header("content-type").is_some_and(|v| !v.is_empty());
        Self { start: (!typed).then(Vec::new) }
    }

    /// Error `html_page` as soon as the payload starts as a web page.
    pub(crate) fn feed(&mut self, payload: &[u8]) -> Result<(), String> {
        let Some(start) = &mut self.start else { return Ok(()) };
        for b in payload {
            if start.is_empty() && b.is_ascii_whitespace() {
                continue;
            }
            start.push(b.to_ascii_lowercase());
            if PAGE_STARTS.contains(&start.as_slice()) {
                return Err("html_page".into());
            }
            if !PAGE_STARTS.iter().any(|p| p.starts_with(start)) {
                self.start = None;
                return Ok(());
            }
        }
        Ok(())
    }
}

pub(crate) fn parse_head(raw: &[u8]) -> Result<Head, String> {
    let text = String::from_utf8_lossy(raw);
    let mut lines = text.split("\r\n");
    let status_line = lines.next().unwrap_or_default();
    let mut parts = status_line.splitn(3, ' ');
    let version = parts.next().unwrap_or_default();
    let code = parts.next().unwrap_or_default();
    if !version.starts_with("HTTP/1.") || code.len() != 3 {
        return Err("bad_status_line".into());
    }
    let status: u16 = code.parse().map_err(|_| "bad_status_line".to_string())?;
    let mut headers = Vec::new();
    for l in lines.filter(|l| !l.is_empty()) {
        let (n, v) = l.split_once(':').ok_or_else(|| "bad_header".to_string())?;
        headers.push((n.trim().to_ascii_lowercase(), v.trim().to_string()));
    }
    Ok(Head { status, headers })
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) enum BodyKind {
    Length(u64),
    Chunked,
    UntilClose,
}

pub(crate) fn body_kind(h: &Head) -> Result<BodyKind, String> {
    let te_chunked = h
        .headers
        .iter()
        .filter(|(n, _)| n == "transfer-encoding")
        .flat_map(|(_, v)| v.split(','))
        .last()
        .is_some_and(|c| c.trim().eq_ignore_ascii_case("chunked"));
    if te_chunked {
        return Ok(BodyKind::Chunked);
    }
    let mut len = None;
    for (_, v) in h.headers.iter().filter(|(n, _)| n == "content-length") {
        let l: u64 = v.parse().map_err(|_| "bad_content_length".to_string())?;
        if len.is_some_and(|x| x != l) {
            return Err("bad_content_length".into());
        }
        len = Some(l);
    }
    Ok(len.map(BodyKind::Length).unwrap_or(BodyKind::UntilClose))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn head_parsing() {
        let h = parse_head(b"HTTP/1.1 200 OK\r\nContent-Length: 42\r\nX-A:  b \r\n\r\n").unwrap();
        assert_eq!(h.status, 200);
        assert_eq!(h.header("content-length"), Some("42"));
        assert_eq!(h.header("x-a"), Some("b"));
        assert_eq!(body_kind(&h).unwrap(), BodyKind::Length(42));
        let h = parse_head(b"HTTP/1.0 404\r\n\r\n").unwrap();
        assert_eq!(h.status, 404);
        assert_eq!(body_kind(&h).unwrap(), BodyKind::UntilClose);
        let h = parse_head(b"HTTP/1.1 200 OK\r\nTransfer-Encoding: gzip, chunked\r\nContent-Length: 5\r\n\r\n").unwrap();
        assert_eq!(body_kind(&h).unwrap(), BodyKind::Chunked);
        let h = parse_head(b"HTTP/1.1 200 OK\r\nContent-Length: 5\r\nContent-Length: 6\r\n\r\n").unwrap();
        assert!(body_kind(&h).is_err());
        let h = parse_head(b"HTTP/1.1 200 OK\r\nContent-Length: -1\r\n\r\n").unwrap();
        assert!(body_kind(&h).is_err());
        assert!(parse_head(b"SSH-2.0-OpenSSH\r\n\r\n").is_err());
        assert!(parse_head(b"HTTP/1.1 20 OK\r\n\r\n").is_err());
        assert!(parse_head(b"HTTP/1.1 200 OK\r\nnocolon\r\n\r\n").is_err());
        assert!(parse_head(b"").is_err());
    }

    #[test]
    fn a_web_page_is_known_by_its_content_type() {
        let rows = [
            ("Content-Type: text/html", true),
            ("content-type: Text/HTML; charset=utf-8", true),
            ("Content-Type: application/xhtml+xml", true),
            ("Content-Type: application/octet-stream", false),
            ("Content-Type: text/plain", false),
            ("X-No-Type: 1", false),
        ];
        for (line, want) in rows {
            let h = parse_head(format!("HTTP/1.1 200 OK\r\n{line}\r\n\r\n").as_bytes()).unwrap();
            assert_eq!(h.is_html(), want, "{line}");
        }
    }

    #[test]
    fn an_untyped_web_page_is_known_by_its_first_bytes_in_any_split() {
        let rows: [(&str, &[u8], bool); 9] = [
            ("", b"<html></html>", true),
            ("", b"\r\n \t<!DOCTYPE HTML><p>", true),
            ("Content-Type:\r\n", b"<HTML lang=en>", true),
            ("", b"<!doctype xml>", false),
            ("", b"<htm", false),
            ("", b"", false),
            ("", b"\0\x01\xff<html>", false),
            ("", b"PK\x03\x04<html>", false),
            ("Content-Type: text/plain\r\n", b"<html></html>", false),
        ];
        for (line, body, want) in rows {
            let h = parse_head(format!("HTTP/1.1 200 OK\r\n{line}\r\n").as_bytes()).unwrap();
            for split in 0..=body.len() {
                let mut s = PageSniff::of(&h);
                let page = s.feed(&body[..split]).and_then(|()| s.feed(&body[split..])).is_err();
                assert_eq!(page, want, "{line:?} {:?} split {split}", String::from_utf8_lossy(body));
            }
        }
    }
}
