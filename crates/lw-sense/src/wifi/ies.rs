//! 802.11 information elements of a scan result: SSID, channel width and security.

use super::*;

#[derive(Debug, Default, PartialEq, Eq)]
pub(super) struct ParsedIes {
    pub(super) ssid: Option<String>,
    pub(super) width_mhz: Option<u32>,
    pub(super) has_rsn: bool,
    pub(super) has_wpa1: bool,
    pub(super) has_sae: bool,
    pub(super) has_psk: bool,
    pub(super) has_tkip: bool,
    pub(super) wps: bool,
    pub(super) pmf: Option<&'static str>,
    pub(super) bss_load: Option<BssLoad>,
}

/// What an access point announces about its own load. The two values come from one element, so
/// they are present or absent together.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct BssLoad {
    pub(super) stations: u16,
    /// 255 is 100 % busy.
    pub(super) util_255: u8,
}

/// Station count (u16 LE), channel utilisation (u8), admission capacity (u16, not used).
/// Any other length is not this element (an old vendor form has 4 bytes): no value.
fn parse_bss_load(data: &[u8]) -> Option<BssLoad> {
    let &[lo, hi, util_255, _, _] = data else {
        return None;
    };
    Some(BssLoad { stations: u16::from_le_bytes([lo, hi]), util_255 })
}

fn parse_rsn_ie(data: &[u8], out: &mut ParsedIes) {
    // Version (2 B) + Group Data Cipher Suite (4 B) = at least 6 bytes for a valid RSN IE.
    if data.len() < 6 || u16::from_le_bytes([data[0], data[1]]) != 1 {
        return;
    }
    out.has_rsn = true;
    let mut pos = 6usize;
    let Some(pw_bytes) = data.get(pos..pos + 2) else {
        return;
    };
    let pw_count = usize::from(u16::from_le_bytes([pw_bytes[0], pw_bytes[1]]));
    pos += 2;
    let Some(pw_end) = pos.checked_add(pw_count.saturating_mul(4)) else {
        return;
    };
    let Some(pw_slice) = data.get(pos..pw_end) else {
        return;
    };
    for suite in pw_slice.as_chunks::<4>().0 {
        if *suite == [0x00, 0x0f, 0xac, 0x02] {
            out.has_tkip = true;
        }
    }
    pos = pw_end;

    let Some(akm_bytes) = data.get(pos..pos + 2) else {
        return;
    };
    let akm_count = usize::from(u16::from_le_bytes([akm_bytes[0], akm_bytes[1]]));
    pos += 2;
    let Some(akm_end) = pos.checked_add(akm_count.saturating_mul(4)) else {
        return;
    };
    let Some(akm_slice) = data.get(pos..akm_end) else {
        return;
    };
    for suite in akm_slice.as_chunks::<4>().0 {
        if suite[..3] == [0x00, 0x0f, 0xac] {
            match suite[3] {
                8 | 9 | 24 => out.has_sae = true,
                2 | 4 | 6 => out.has_psk = true,
                _ => {}
            }
        }
    }
    pos = akm_end;

    if let Some(cap) = data.get(pos..pos + 2) {
        let bits = u16::from_le_bytes([cap[0], cap[1]]);
        out.pmf = Some(if (bits & 0x0040) != 0 {
            "required"
        } else if (bits & 0x0080) != 0 {
            "capable"
        } else {
            "none"
        });
    }
}

/// SSID, channel width (MHz), and security attributes from 802.11 IEs `(id, len, data)*`.
pub(super) fn parse_ies(ies: &[u8]) -> ParsedIes {
    let mut out = ParsedIes::default();
    let mut off = 0usize;
    while off + 2 <= ies.len() {
        let id = ies[off];
        let len = usize::from(ies[off + 1]);
        let Some(data) = ies.get(off + 2..off + 2 + len) else {
            break;
        };
        match id {
            IE_SSID => {
                if out.ssid.is_none() {
                    out.ssid = ssid_string(data);
                }
            }
            // The first well-formed element counts.
            IE_BSS_LOAD => out.bss_load = out.bss_load.or_else(|| parse_bss_load(data)),
            IE_HT_OPERATION => {
                if data.len() >= 2 {
                    let sec_offset = data[1] & 0x03;
                    let w = if sec_offset == 1 || sec_offset == 3 { 40 } else { 20 };
                    out.width_mhz = Some(out.width_mhz.map_or(w, |m| m.max(w)));
                }
            }
            IE_VHT_OPERATION => {
                if data.len() >= 3 {
                    let (cw, ccfs0, ccfs1) = (data[0], data[1], data[2]);
                    let w = match cw {
                        1 => {
                            if ccfs1 != 0 && ccfs1.abs_diff(ccfs0) == 8 {
                                160
                            } else {
                                80
                            }
                        }
                        2 | 3 => 160,
                        _ => 20,
                    };
                    out.width_mhz = Some(out.width_mhz.map_or(w, |m| m.max(w)));
                }
            }
            IE_EXT if data.first() == Some(&IE_EXT_HE_OPERATION) && data.len() >= 7 => {
                let he_params = u32::from_le_bytes([data[1], data[2], data[3], 0]);
                if (he_params & (1 << 17)) != 0 {
                    let mut idx = 7usize;
                    if (he_params & (1 << 14)) != 0 {
                        idx += 3;
                    }
                    if (he_params & (1 << 15)) != 0 {
                        idx += 1;
                    }
                    if let Some(&ctrl) = data.get(idx + 1) {
                        let w = match ctrl & 0x03 {
                            0 => 20,
                            1 => 40,
                            2 => 80,
                            _ => 160,
                        };
                        out.width_mhz = Some(out.width_mhz.map_or(w, |m| m.max(w)));
                    }
                }
            }
            IE_RSN => parse_rsn_ie(data, &mut out),
            IE_VENDOR => {
                if data.starts_with(&[0x00, 0x50, 0xf2, 0x01]) {
                    out.has_wpa1 = true;
                } else if data.starts_with(&[0x00, 0x50, 0xf2, 0x04]) {
                    out.wps = true;
                }
            }
            _ => {}
        }
        off += 2 + len;
    }
    out
}

pub(super) fn classify_security(ies: &ParsedIes, capability: Option<u16>) -> Option<String> {
    let privacy = capability.is_some_and(|c| (c & 0x0010) != 0);
    let label = if ies.has_sae && ies.has_psk {
        "WPA2/WPA3"
    } else if ies.has_sae {
        "WPA3"
    } else if ies.has_rsn && ies.has_tkip {
        "WPA2-TKIP"
    } else if ies.has_rsn {
        "WPA2"
    } else if ies.has_wpa1 {
        "WPA"
    } else if privacy {
        "WEP"
    } else if capability.is_some() {
        "Open"
    } else {
        return None;
    };
    Some(label.into())
}
