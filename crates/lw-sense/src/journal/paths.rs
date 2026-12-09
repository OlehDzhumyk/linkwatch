//! Journal paths in log text: the file name only. The directory holds the machine id.

const STOPS: [char; 8] = [' ', '"', '\'', '`', '(', ')', ',', '='];

/// `text` with each journal path cut to its file name.
pub(super) fn short(text: &str) -> String {
    let mut out = text.to_string();
    while let Some(at) = out.find("/log/journal") {
        let start = out[..at].rfind(STOPS).map_or(0, |i| i + 1);
        let end = out[at..].find(STOPS).map_or(out.len(), |i| at + i);
        let name = out[start..end].rsplit('/').next().filter(|n| !n.is_empty() && *n != "journal").unwrap_or("(journal dir)").to_string();
        out.replace_range(start..end, &name);
    }
    out
}
