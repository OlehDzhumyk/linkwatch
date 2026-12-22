//! The length limit of the texts that the rules read (spec §7.1).

use crate::vuln::records::CveRecord;

/// A longer text in a field that a rule reads makes the record unreadable. Without it one text can
/// cost as much time as an answer. The longest real one had 514 bytes (a CNA `product`, 2026-12-22).
const MAX_TEXT_BYTES: usize = 2048;

/// Each text that a rule reads is within [`MAX_TEXT_BYTES`]. No rule reads the summary.
pub(in crate::cve) fn has_short_texts(record: &CveRecord) -> bool {
    let is_short = |text: &str| text.len() <= MAX_TEXT_BYTES;
    let are_short = |texts: &[&Option<String>]| texts.iter().all(|text| text.as_deref().is_none_or(is_short));
    let nodes = || record.configurations.iter().flat_map(|config| &config.nodes);
    let versions = || record.cna.iter().flat_map(|item| &item.versions);
    is_short(&record.id)
        && is_short(&record.status)
        && record.configurations.iter().all(|config| are_short(&[&config.operator]))
        && nodes().all(|node| are_short(&[&node.operator]))
        && nodes()
            .flat_map(|node| &node.cpe_match)
            .all(|m| is_short(&m.criteria) && are_short(&[&m.start_including, &m.start_excluding, &m.end_including, &m.end_excluding]))
        && record.cna.iter().all(|item| are_short(&[&item.vendor, &item.product, &item.default_status]))
        && record.cna.iter().flat_map(|item| &item.cpes).all(|text| is_short(text))
        && versions()
            .all(|v| is_short(&v.version) && is_short(&v.status) && are_short(&[&v.version_type, &v.less_than, &v.less_than_or_equal]))
}
