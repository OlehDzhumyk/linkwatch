//! The pairing code and what a person types of it (docs/design/web-pairing.md §3, task 0568).

/// Crockford base32, lower case: no `i l o u`, so a person cannot misread a letter.
const ALPHABET: &[u8; 32] = b"0123456789abcdefghjkmnpqrstvwxyz";
pub(super) const CODE_LEN: usize = 8;
/// The first characters, which the access page asks for: no two entries of the table share them.
const HEAD_LEN: usize = 4;

/// A pairing code: 8 characters of [`ALPHABET`]. Not a credential (§3).
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Code(String);

impl Code {
    /// The code of 8 random bytes.
    pub(super) fn draw(random: &[u8]) -> Self {
        Self(random.iter().take(CODE_LEN).map(|b| super::char_of(ALPHABET, *b)).collect())
    }

    /// A typed code: case does not matter, `-` and spaces are ignored, `o` is `0`, `i` and `l`
    /// are `1`. None unless 8 characters of the alphabet remain.
    pub(crate) fn parse(input: &str) -> Option<Self> {
        read(input).filter(|s| s.len() == CODE_LEN).map(Self)
    }

    /// The 8 characters without the hyphen (the QR address, the API).
    pub(crate) fn as_str(&self) -> &str {
        &self.0
    }

    /// The first 4 characters.
    pub(crate) fn head(&self) -> &str {
        &self.0[..HEAD_LEN]
    }

    /// The code as a person reads it: `xxxx-xxxx`.
    pub(crate) fn shown(&self) -> String {
        format!("{}-{}", self.head(), &self.0[HEAD_LEN..])
    }
}

/// What a person typed for a code: its first 4 characters, or all 8. The reading rules are those
/// of [`Code::parse`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Typed(String);

impl Typed {
    /// None unless 4 or 8 characters of the alphabet remain.
    pub(crate) fn parse(input: &str) -> Option<Self> {
        read(input).filter(|s| matches!(s.len(), HEAD_LEN | CODE_LEN)).map(Self)
    }

    pub(super) fn is_of(&self, code: &Code) -> bool {
        code.0.starts_with(&self.0)
    }
}

impl From<&Code> for Typed {
    fn from(code: &Code) -> Self {
        Self(code.0.clone())
    }
}

/// The characters of the alphabet in `input`; None when it holds another character.
fn read(input: &str) -> Option<String> {
    let kept = input.chars().filter(|c| *c != '-' && !c.is_whitespace());
    kept.map(|c| {
        let c = match c.to_ascii_lowercase() {
            'o' => '0',
            'i' | 'l' => '1',
            c => c,
        };
        (c.is_ascii() && ALPHABET.contains(&(c as u8))).then_some(c)
    })
    .collect()
}
