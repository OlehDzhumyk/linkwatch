//! Wi-Fi radio numbers.

/// IEEE channel number for a centre frequency in the 2.4, 4.9/5 and 6 GHz bands.
pub fn freq_to_channel(mhz: u32) -> Option<u32> {
    match mhz {
        2484 => Some(14),
        2412..=2472 if (mhz - 2407).is_multiple_of(5) => Some((mhz - 2407) / 5),
        5935 => Some(2),
        5955..=7115 if (mhz - 5950).is_multiple_of(5) => Some((mhz - 5950) / 5),
        4910..=4980 if (mhz - 4000).is_multiple_of(5) => Some((mhz - 4000) / 5),
        5150..=5895 if (mhz - 5000).is_multiple_of(5) => Some((mhz - 5000) / 5),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn channels() {
        assert_eq!(freq_to_channel(2412), Some(1));
        assert_eq!(freq_to_channel(2437), Some(6));
        assert_eq!(freq_to_channel(2484), Some(14));
        assert_eq!(freq_to_channel(5180), Some(36));
        assert_eq!(freq_to_channel(5500), Some(100));
        assert_eq!(freq_to_channel(5825), Some(165));
        assert_eq!(freq_to_channel(5955), Some(1));
        assert_eq!(freq_to_channel(6115), Some(33));
        assert_eq!(freq_to_channel(5935), Some(2));
        assert_eq!(freq_to_channel(2413), None);
        assert_eq!(freq_to_channel(0), None);
        assert_eq!(freq_to_channel(60480), None);
    }
}
