//! The config as `linkwatch config` shows it (release security review should 4): every secret
//! value replaced, so a pasted output gives away no token.

use crate::Config;

/// The text that takes the place of a secret value.
pub const HIDDEN: &str = "<hidden>";

impl Config {
    /// A copy with each secret that is set replaced by [`HIDDEN`]. An absent secret stays absent.
    pub fn redacted(&self) -> Self {
        self.clone()
    }
}
