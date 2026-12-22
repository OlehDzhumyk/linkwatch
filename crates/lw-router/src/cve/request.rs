//! The requests of the CVE check (spec §7.1), and nothing else.
//!
//! A URL is made from a [`ProductId`] and a page number. So no firmware, no address and no name of
//! a router can get into it: the product holds only words of the table and a checked Archer model.

use super::percent_encode;
use crate::vuln::products::ProductId;
use crate::vuln::types::Source;

/// R3, the feed of CISA with the CVEs that are used in attacks.
pub(super) const KEV_URL: &str = "https://www.cisa.gov/sites/default/files/feeds/known_exploited_vulnerabilities.json";
const NVD_URL: &str = "https://services.nvd.nist.gov/rest/json/cves/2.0";

/// The most records that NVD gives in one answer.
pub(super) const PAGE_SIZE: u32 = 2000;
/// NVD permits 5 requests in 30 s without a key (E11). Two queries of two pages are 4.
pub(super) const MAX_PAGES: u32 = 2;

/// The two NVD queries. Together they find the CVEs that NVD analysed and those that it did not (E13).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Query {
    /// R1.
    Cpe,
    /// R2.
    Keyword,
}

impl Query {
    pub fn source(self) -> Source {
        match self {
            Self::Cpe => Source::NvdCpe,
            Self::Keyword => Source::NvdKeyword,
        }
    }

    /// The name for a journal line. It does not name the product.
    pub fn label(self) -> &'static str {
        match self {
            Self::Cpe => "NVD, CPE query",
            Self::Keyword => "NVD, keyword query",
        }
    }

    /// `page` counts from 0.
    pub fn url(self, product: &ProductId, page: u32) -> String {
        let filter = match self {
            Self::Cpe => format!("virtualMatchString={}", percent_encode(&product.cpe_match())),
            Self::Keyword => format!("keywordSearch={}", percent_encode(&product.keyword())),
        };
        let start = match page {
            0 => String::new(),
            _ => format!("&startIndex={}", page * PAGE_SIZE),
        };
        format!("{NVD_URL}?{filter}&noRejected&resultsPerPage={PAGE_SIZE}{start}")
    }
}

/// NVD has CVEs for each version line of RouterOS and OpenWrt, so an empty answer about them is
/// wrong. An Archer model can have none.
pub(super) fn can_be_empty(product: &ProductId) -> bool {
    matches!(product, ProductId::Archer(_))
}
