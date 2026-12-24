//! The number of the nl80211 family for a socket that stays open (task 0825). Each load of the module cfg80211
//! registers the family with a new number (`idr_alloc_cyclic` in `net/netlink/genetlink.c`), and the kernel
//! answers a request with the old one with `ENOENT`. Without a new lookup each later read of the run fails.

use super::netlink::errno;
use anyhow::Result;

/// Sends with the known number `family`. After `ENOENT` it asks for the number of now, and sends one more time only
/// when that is another one: `ENOENT` can also be the answer of the driver. `sock` goes to both calls.
pub(super) fn with_family<S, T>(
    sock: &mut S,
    family: &mut u16,
    mut send: impl FnMut(&mut S, u16) -> Result<T>,
    lookup: impl FnOnce(&mut S) -> Result<u16>,
) -> Result<T> {
    let first = send(sock, *family);
    let Err(e) = &first else { return first };
    if errno(e) != Some(libc::ENOENT) {
        return first;
    }
    match lookup(sock) {
        Ok(now) if now != *family => {
            *family = now;
            send(sock, now)
        }
        // The module is not loaded now, or the answer is about the request.
        _ => first,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Error;

    /// The kernel: the number of the family now (None: the module is not loaded), and what it saw.
    struct Kernel {
        family: Option<u16>,
        /// The error of a request that reaches the family.
        answer: Option<i32>,
        sent: Vec<u16>,
        lookups: u32,
    }

    fn read(k: &mut Kernel, family: &mut u16) -> Result<&'static str> {
        let send = |k: &mut Kernel, id: u16| {
            k.sent.push(id);
            let code = if k.family == Some(id) { k.answer } else { Some(libc::ENOENT) };
            code.map_or(Ok("station"), |c| Err(Error::from_raw_os_error(c).into()))
        };
        with_family(k, family, send, |k| {
            k.lookups += 1;
            k.family.ok_or_else(|| Error::from_raw_os_error(libc::ENOENT).into())
        })
    }

    #[test]
    fn a_read_after_a_reload_uses_the_new_number() {
        // (case, number now, answer of the family; the errno of the read, the numbers sent, lookups, number after)
        type Row<'a> = (&'a str, Option<u16>, Option<i32>, Option<i32>, &'a [u16], u32, u16);
        let rows: [Row; 6] = [
            ("no reload", Some(28), None, None, &[28], 0, 28),
            ("a reload", Some(31), None, None, &[28, 31], 1, 31),
            ("the module is not loaded", None, None, Some(libc::ENOENT), &[28], 1, 28),
            ("the driver says ENOENT", Some(28), Some(libc::ENOENT), Some(libc::ENOENT), &[28], 1, 28),
            ("another error", Some(28), Some(libc::EBUSY), Some(libc::EBUSY), &[28], 0, 28),
            ("a reload, then an error", Some(31), Some(libc::EBUSY), Some(libc::EBUSY), &[28, 31], 1, 31),
        ];
        for (case, now, answer, want, sent, lookups, after) in rows {
            let mut k = Kernel { family: now, answer, sent: vec![], lookups: 0 };
            let mut family = 28;
            let got = read(&mut k, &mut family);
            assert_eq!(got.err().and_then(|e| errno(&e)), want, "{case}");
            assert_eq!((k.sent.as_slice(), k.lookups, family), (sent, lookups, after), "{case}");
        }
    }

    /// The module comes back later: the read works again without a new socket.
    #[test]
    fn a_read_works_again_when_the_module_is_back() {
        let mut k = Kernel { family: None, answer: None, sent: vec![], lookups: 0 };
        let mut family = 28;
        assert!(read(&mut k, &mut family).is_err());
        k.family = Some(33);
        assert_eq!((read(&mut k, &mut family).unwrap(), family), ("station", 33));
    }
}
