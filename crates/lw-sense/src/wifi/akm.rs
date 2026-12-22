//! The key management (AKM) lists of the RSN and WPA elements: does the network need a password
//! that only its users know? (Task 0570, docs/design/home-mode.md §6, E3.)

use crate::model::WifiPassword;

/// A suite: the OUI and the type.
type Suite = [u8; 4];

/// What the AKM lists of the RSN and WPA elements hold, all frames of one access point together.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub(super) struct Akms {
    /// PSK or SAE family.
    password: bool,
    owe: bool,
    /// 802.1X: a sign-in of one person, not a password of the network.
    enterprise: bool,
    /// A suite that this code does not know, or a list that is empty, cut or absent.
    unclear: bool,
}

impl Akms {
    /// Adds the suites of an RSN element. An empty list is unclear.
    pub(super) fn add_rsn(&mut self, suites: &[Suite]) {
        self.unclear |= suites.is_empty();
        for suite in suites {
            match suite {
                // PSK, FT-PSK, PSK-SHA256; SAE, FT-SAE, SAE with a group-dependent hash, FT of it.
                [0x00, 0x0f, 0xac, 2 | 4 | 6 | 8 | 9 | 24 | 25] => self.password = true,
                [0x00, 0x0f, 0xac, 18] => self.owe = true,
                // 802.1X, FT, SHA-256, Suite B, Suite B 192 bits, FT with SHA-384.
                [0x00, 0x0f, 0xac, 1 | 3 | 5 | 11 | 12 | 13] => self.enterprise = true,
                _ => self.unclear = true,
            }
        }
    }

    /// Adds a WPA vendor element, its data after the OUI and the type.
    pub(super) fn add_wpa(&mut self, body: &[u8]) {
        let lists = body.strip_prefix(&[1, 0]).and_then(|b| b.get(4..)).and_then(suite_list);
        let Some((suites, _)) = lists.and_then(|(_, rest)| suite_list(rest)) else { return self.add_unreadable() };
        self.unclear |= suites.is_empty();
        for suite in suites {
            match suite {
                [0x00, 0x50, 0xf2, 2] => self.password = true,
                [0x00, 0x50, 0xf2, 1] => self.enterprise = true,
                _ => self.unclear = true,
            }
        }
    }

    /// An element that is cut or has another version, or a cut element list that can hide one.
    pub(super) fn add_unreadable(&mut self) {
        self.unclear = true;
    }

    /// The lists of two frames of one access point.
    pub(super) fn and(self, o: Self) -> Self {
        Self {
            password: self.password || o.password,
            owe: self.owe || o.owe,
            enterprise: self.enterprise || o.enterprise,
            unclear: self.unclear || o.unclear,
        }
    }

    /// Encryption without a password, and nothing else.
    pub(super) fn only_owe(self) -> bool {
        self == Self { owe: true, ..Self::default() }
    }

    /// `yes` only if every suite is a password suite. `capability` is known for an access point whose
    /// frame was read: without any suite it is Open or WEP.
    pub(super) fn password(self, capability: Option<u16>) -> WifiPassword {
        match self {
            Self { owe: true, .. } | Self { enterprise: true, .. } => WifiPassword::No,
            Self { unclear: true, .. } => WifiPassword::NotKnown,
            Self { password: true, .. } => WifiPassword::Yes,
            _ if capability.is_some() => WifiPassword::No,
            _ => WifiPassword::NotKnown,
        }
    }
}

/// A suite list (count, then the suites) and the bytes after it. None: it is cut.
pub(super) fn suite_list(data: &[u8]) -> Option<(&[Suite], &[u8])> {
    let (count, rest) = data.split_first_chunk::<2>()?;
    let (suites, rest) = rest.split_at_checked(usize::from(u16::from_le_bytes(*count)) * 4)?;
    Some((suites.as_chunks::<4>().0, rest))
}

#[cfg(test)]
mod tests;
