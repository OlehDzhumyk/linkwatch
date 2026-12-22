//! Which notes about the measuring host the reader of a pack sees (task 0525).

use super::Audience;

/// Whether the finding `code` goes in the key findings of a pack for `audience`. The provider and
/// the landlord do not own the measuring host: its temperature and the deletion of its old data
/// change no result, so only the admin gets them. A note that limits a result (clock, power save,
/// CPU, throttling, own traffic, excluded incidents) stays for every reader.
#[must_use]
pub fn is_finding_for(audience: Audience, code: &str) -> bool {
    audience == Audience::Admin || !(code == "o_temp" || code.starts_with("f_retention_"))
}
