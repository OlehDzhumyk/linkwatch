//! The table of products that the CVE check knows (spec §4.2), and what proves a product.
//!
//! The text of a request comes from this table. The one exception is the Archer model, and
//! [`ArcherModel::parse`] is its only way in.

use super::types::Cause;
use super::version::Scheme;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ProductId {
    Routeros,
    Openwrt,
    Archer(ArcherModel),
}

/// `(ax|be|c|a)[0-9]{1,4}[a-z]?`, lower case, for example `ax21`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(try_from = "String", into = "String")]
pub struct ArcherModel(String);

impl ArcherModel {
    /// Reads `AX21`, `Archer AX21` or `TP-Link Archer AX21`. One more word, such as `v3`, does not parse.
    pub fn parse(text: &str) -> Option<Self> {
        let text = text.trim().to_ascii_lowercase();
        let text = text.strip_prefix("tp-link ").unwrap_or(&text);
        let model = text.strip_prefix("archer ").unwrap_or(text);
        let rest = ["ax", "be", "c", "a"].iter().find_map(|series| model.strip_prefix(series))?;
        let number = rest.strip_suffix(|c: char| c.is_ascii_lowercase()).unwrap_or(rest);
        let valid = (1..=4).contains(&number.len()) && number.bytes().all(|b| b.is_ascii_digit());
        valid.then(|| Self(model.to_string()))
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl TryFrom<String> for ArcherModel {
    type Error = &'static str;

    fn try_from(text: String) -> Result<Self, Self::Error> {
        Self::parse(&text).ok_or("not an Archer model")
    }
}

impl From<ArcherModel> for String {
    fn from(model: ArcherModel) -> Self {
        model.0
    }
}

impl ProductId {
    pub fn scheme(&self) -> Scheme {
        match self {
            Self::Routeros => Scheme::Routeros,
            Self::Openwrt => Scheme::Openwrt,
            Self::Archer(_) => Scheme::Archer,
        }
    }

    pub fn cpe_vendor(&self) -> &'static str {
        match self {
            Self::Routeros => "mikrotik",
            Self::Openwrt => "openwrt",
            Self::Archer(_) => "tp-link",
        }
    }

    pub fn cpe_product(&self) -> String {
        match self {
            Self::Routeros => "routeros".to_string(),
            Self::Openwrt => "openwrt".to_string(),
            Self::Archer(model) => format!("archer_{}_firmware", model.0),
        }
    }

    /// The CPE product name of the hardware. NVD hardware is known only for a picked Archer model.
    pub fn hardware_cpe_product(&self) -> Option<String> {
        match self {
            Self::Routeros | Self::Openwrt => None,
            Self::Archer(model) => Some(format!("archer_{}", model.0)),
        }
    }

    /// NVD has CVEs for each version line of RouterOS and OpenWrt, so an empty answer about them is
    /// wrong. An Archer model can have none.
    pub(crate) fn can_have_no_record(&self) -> bool {
        matches!(self, Self::Archer(_))
    }

    /// The value of `virtualMatchString` (request R1).
    pub fn cpe_match(&self) -> String {
        format!("cpe:2.3:o:{}:{}", self.cpe_vendor(), self.cpe_product())
    }

    /// The value of `keywordSearch` (request R2).
    pub fn keyword(&self) -> String {
        match self {
            Self::Routeros => "routeros".to_string(),
            Self::Openwrt => "openwrt".to_string(),
            Self::Archer(model) => format!("archer {}", model.0),
        }
    }

    /// The product names of this row in CNA data, lower case.
    pub fn cna_names(&self) -> Vec<String> {
        match self {
            Self::Routeros | Self::Openwrt => vec![self.cpe_product()],
            Self::Archer(model) => vec![format!("archer {}", model.0), format!("archer_{}", model.0), self.cpe_product()],
        }
    }
}

/// What is known about the product of a router.
#[derive(Debug, Clone, Copy, Default)]
pub struct ProductEvidence<'a> {
    /// The row that the owner picked: `routeros`, `openwrt` or `archer`.
    pub picked: Option<&'a str>,
    /// The model text. It proves no product; with the pick `archer` it holds the Archer model.
    pub model: Option<&'a str>,
    /// The router answered the login of the MikroTik REST API.
    pub mikrotik_login: bool,
    /// The router answered the login of OpenWrt ubus.
    pub openwrt_login: bool,
}

impl ProductEvidence<'_> {
    /// The product, or the cause that sends no request.
    ///
    /// A login or a pick proves a product. A brand or a model text does not: a MikroTik can run
    /// SwOS, and an Archer can run OpenWrt.
    pub fn product(&self) -> Result<ProductId, Cause> {
        let proved = match (self.mikrotik_login, self.openwrt_login) {
            (true, false) => Some(ProductId::Routeros),
            (false, true) => Some(ProductId::Openwrt),
            _ => None,
        };
        match (self.picked, proved) {
            // A pick beside the login of another system: one of the two is wrong.
            (Some(picked), Some(proved)) => {
                if self.picked_row(picked)? == proved {
                    Ok(proved)
                } else {
                    Err(Cause::ProductAmbiguous)
                }
            }
            (Some(picked), None) => self.picked_row(picked),
            (None, Some(proved)) => Ok(proved),
            (None, None) if self.mikrotik_login && self.openwrt_login => Err(Cause::ProductAmbiguous),
            (None, None) => Err(self.cause_without_proof()),
        }
    }

    fn picked_row(&self, picked: &str) -> Result<ProductId, Cause> {
        match picked {
            "routeros" => Ok(ProductId::Routeros),
            "openwrt" => Ok(ProductId::Openwrt),
            "archer" => {
                let model = self.model.ok_or(Cause::ProductAmbiguous)?;
                ArcherModel::parse(model).map(ProductId::Archer).ok_or(Cause::ProductUnsupported)
            }
            _ => Err(Cause::ProductUnsupported),
        }
    }

    /// The model text names a row, or there is no text: the owner can pick. Else the table has no row for it.
    fn cause_without_proof(&self) -> Cause {
        const ROW_WORDS: [&str; 4] = ["routeros", "mikrotik", "openwrt", "archer"];
        let Some(model) = self.model.map(str::trim).filter(|m| !m.is_empty()) else {
            return Cause::ProductAmbiguous;
        };
        let names_a_row =
            model.split(|c: char| !c.is_ascii_alphanumeric()).any(|word| ROW_WORDS.iter().any(|row| word.eq_ignore_ascii_case(row)));
        if names_a_row { Cause::ProductAmbiguous } else { Cause::ProductUnsupported }
    }
}

#[cfg(test)]
mod tests;
