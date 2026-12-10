//! Limits of a push, each with its reason.

/// The `Title` header (name, colon and line end excluded) has at most this many bytes, counted
/// after RFC 2047 encoding: a proxy on the way may refuse a long header line, and the bytes on the
/// wire are the bound, not the characters of the text. The longest title that the daemon makes
/// (a Ukrainian outage headline, about 120 bytes, 3 encoded-words) fits with room to spare.
pub(crate) const MAX_TITLE_HEADER_BYTES: usize = 256;

/// A bearer token in a header is cut here, so a wrong value cannot make a header of any size.
pub(crate) const MAX_TOKEN_CHARS: usize = 180;
