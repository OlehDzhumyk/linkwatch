//! One CPE 2.3 name, split into its fields.

const FIELDS: usize = 11;
/// The value of a field that stands for each value.
const ANY: &str = "*";

/// Indexes of the fields after `cpe:2.3:`.
const PART: usize = 0;
const VENDOR: usize = 1;
const PRODUCT: usize = 2;
const VERSION: usize = 3;
const UPDATE: usize = 4;
const SW_EDITION: usize = 7;

pub(super) struct Cpe([String; FIELDS]);

impl Cpe {
    /// `None` for each text that is not a name with all fields.
    pub fn parse(text: &str) -> Option<Self> {
        let mut fields = vec![String::new()];
        let mut chars = text.strip_prefix("cpe:2.3:")?.chars();
        while let Some(c) = chars.next() {
            match c {
                ':' => fields.push(String::new()),
                // An escaped character stays escaped, so `\*` is not the value "each".
                '\\' => fields.last_mut()?.extend([c, chars.next()?]),
                _ => fields.last_mut()?.push(c),
            }
        }
        fields.try_into().ok().map(Self)
    }

    /// The exact product, for example `o`, `mikrotik`, `routeros`.
    pub fn is(&self, part: &str, vendor: &str, product: &str) -> bool {
        self.0[PART] == part && plain(&self.0[VENDOR]) == vendor && plain(&self.0[PRODUCT]) == product
    }

    /// Wide on purpose: a pattern can stand for our vendor too.
    pub fn may_name_vendor(&self, vendor: &str) -> bool {
        let name = &self.0[VENDOR];
        name.contains(['*', '?']) || super::squash(name).contains(&super::squash(vendor))
    }

    pub fn version(&self) -> &str {
        &self.0[VERSION]
    }

    pub fn update(&self) -> &str {
        &self.0[UPDATE]
    }

    pub fn sw_edition(&self) -> &str {
        &self.0[SW_EDITION]
    }

    pub fn is_any_version(&self) -> bool {
        self.version() == ANY
    }

    /// Each field that no rule reads is "each": all after `update`, without `sw_edition`.
    pub fn has_no_other_field(&self) -> bool {
        (UPDATE + 1..FIELDS).filter(|&i| i != SW_EDITION).all(|i| self.0[i] == ANY)
    }

    /// Each field after the version is "each".
    pub fn is_any_after_version(&self) -> bool {
        self.0[UPDATE..].iter().all(|f| f == ANY)
    }
}

/// A vendor or a product as we compare it: lower case, without escapes.
fn plain(field: &str) -> String {
    field.replace('\\', "").to_ascii_lowercase()
}
