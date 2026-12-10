//! The words of the evidence section of a pack (task 0427 part b, ADR 0018 D6).

use crate::SupportLang;

/// The words of the evidence section.
pub struct EvidenceWords {
    pub heading: &'static str,
    pub log_facts: &'static str,
    pub samples: &'static str,
    pub events: &'static str,
    pub bundle: &'static str,
    /// The bundle file is of a newer format: skipped.
    pub newer_format: &'static str,
    /// No bundle file: pending, not written, or gone.
    pub missing: &'static str,
    pub malformed: &'static str,
    /// A path with no bad state in the bundle.
    pub no_state: &'static str,
}

pub fn evidence_words(lang: SupportLang) -> EvidenceWords {
    match lang {
        SupportLang::En => EvidenceWords {
            heading: "Evidence bundles",
            log_facts: "log facts",
            samples: "samples",
            events: "events",
            bundle: "bundle as written",
            newer_format: "newer bundle format: skipped",
            missing: "no bundle file",
            malformed: "bundle file cannot be read",
            no_state: "no bad state",
        },
        SupportLang::Uk => EvidenceWords {
            heading: "Набори доказів",
            log_facts: "факти журналу",
            samples: "вимірювання",
            events: "події",
            bundle: "набір без змін",
            newer_format: "новіший формат набору: пропущено",
            missing: "файлу набору немає",
            malformed: "файл набору не читається",
            no_state: "без поганого стану",
        },
    }
}
