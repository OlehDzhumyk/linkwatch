//! The pair of `tcp_info.rs` for a system whose TCP counters linkwatch does not read yet: each probe
//! and each download runs as before, and the values are "not read".

use crate::model::SpeedTcp;
use std::time::Duration;

/// The time of the kernel from SYN to SYN-ACK: Linux only.
pub(super) fn handshake<S>(_sock: &S) -> Option<Duration> {
    None
}

/// The counters of the connection of a download: Linux only.
pub fn of_download<S>(_sock: &S) -> Option<SpeedTcp> {
    None
}

/// Portable code, so the Linux CI runs this test.
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_connection_gives_no_value() {
        let sock = socket2::Socket::new(socket2::Domain::IPV4, socket2::Type::STREAM, None).unwrap();
        assert_eq!((handshake(&sock), of_download(&sock)), (None, None));
    }
}
