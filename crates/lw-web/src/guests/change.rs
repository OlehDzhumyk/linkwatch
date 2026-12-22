//! Changes of the key list: a new key, a revoke, the dates. Each change starts from the file as it
//! is now, drops the keys that ended, and is written before it counts.

use super::{Clock, GuestEntry, GuestError, GuestList, Guests, GuestsStore, KeyKind, Listed, State, owner_fingerprint};
use crate::caller::Caller;
use crate::limits::{HOST_KEYS_MAX, OLD_COOKIE_KEYS_MAX};

/// What a revoke ends.
pub(crate) enum Which<'a> {
    /// One key; a `full` key takes the view keys that it approved with it.
    Name(&'a str),
    /// Every key but the `host` keys, and the old cookies. It also repairs a bad file.
    All,
    /// The old cookies only.
    OldSignIns,
}

const ONLY_HOST: &str = "only the computer that runs linkwatch can do this: sudo linkwatch web revoke --all";
const NOT_YOURS: &str = "this device can end view-only devices and its own access only; \
                         on the computer that runs linkwatch: sudo linkwatch web revoke <name>";

/// The list that a change starts from: the keys of `owner` that have not ended (none after an owner
/// change), or a refusal. The fields about old cookies stay also after an owner change: old cookies
/// that were ended must not count again.
pub(super) fn base(listed: &Listed, owner: &str, clock: &Clock) -> Result<GuestList, GuestError> {
    let mut list = match listed {
        Listed::Bad => return Err(GuestError::BadFile),
        Listed::Missing => GuestList::default(),
        Listed::Good(l) => GuestList { entries: Guests::valid(listed, owner).to_vec(), ..l.clone() },
    };
    list.owner = owner_fingerprint(owner);
    // A `full` key that ended stays while a view key names it: a revoke of its name still finds them.
    let named: Vec<String> = list.entries.iter().filter(|e| !e.ended(clock)).filter_map(|e| e.approved_by.clone()).collect();
    list.entries.retain(|e| !e.ended(clock) || named.contains(&e.name));
    Ok(list)
}

/// Adds `entry` to `list`. `approver`: the hash of the key that approved it; it must still be in the
/// list. The name of a `full` key goes into a view key, so its revoke ends that key too.
fn put(store: &GuestsStore, list: &mut GuestList, mut entry: GuestEntry, approver: Option<&str>) -> Result<(), GuestError> {
    if let Some(hash) = approver {
        let by = list.entries.iter().find(|e| e.secret_sha256 == hash).ok_or(GuestError::NoApprover)?;
        entry.approved_by = (entry.kind == KeyKind::View && by.kind == KeyKind::Full).then(|| by.name.clone());
    }
    let from_old_cookie = |e: &GuestEntry| e.made_by == crate::keys::OLD_COOKIE;
    if from_old_cookie(&entry) && list.entries.iter().filter(|e| from_old_cookie(e)).count() >= OLD_COOKIE_KEYS_MAX {
        return Err(GuestError::OldCookieKeys);
    }
    list.entries.push(entry);
    (store.check)(list).map_err(GuestError::Refused)
}

/// Makes a place for a new `host` key: the key `own` of the same browser goes, then the `host` keys
/// with the oldest use, while the list is full of them. It never removes a `full` or `view` key.
fn make_host_place(list: &mut GuestList, own: Option<&str>) {
    let is_host = |e: &GuestEntry| e.kind == KeyKind::Host;
    list.entries.retain(|e| !is_host(e) || Some(e.secret_sha256.as_str()) != own);
    while list.entries.iter().filter(|e| is_host(e)).count() >= HOST_KEYS_MAX {
        let hosts = list.entries.iter().enumerate().filter(|(_, e)| is_host(e));
        let Some((oldest, _)) = hosts.min_by(|(_, a), (_, b)| a.last_use().cmp(&b.last_use())) else { return };
        list.entries.remove(oldest);
    }
}

/// Removes the key `name` and what it approved, when `caller` may; gives how many keys went.
fn remove(list: &mut GuestList, name: &str, caller: &Caller) -> Result<usize, GuestError> {
    let target = list.entries.iter().find(|e| e.name == name).ok_or(GuestError::NotFound)?;
    let own = caller.key.as_deref() == Some(target.secret_sha256.as_str());
    if !caller.host && !own && target.kind != KeyKind::View {
        return Err(GuestError::Forbidden(NOT_YOURS));
    }
    let before = list.entries.len();
    list.entries.retain(|e| e.name != name && e.approved_by.as_deref() != Some(name));
    Ok(before - list.entries.len())
}

impl Guests {
    /// Runs `f` on the list of the file as it is now and writes the result; an error writes nothing.
    fn change<T>(
        &self,
        owner: &str,
        clock: &Clock,
        f: impl FnOnce(&GuestsStore, &mut GuestList) -> Result<T, GuestError>,
    ) -> Result<T, GuestError> {
        self.with(|store, s| {
            s.refresh(store);
            let mut list = base(&s.listed, owner, clock)?;
            let out = f(store, &mut list)?;
            s.save(store, list).map(|()| out)
        })
        .unwrap_or(Err(GuestError::Unavailable))
    }

    /// Whether a key named `name` can be added now (asked at the approval).
    pub(crate) fn can_add(&self, owner: &str, kind: KeyKind, name: &str, clock: &Clock) -> Result<(), GuestError> {
        let placeholder = GuestEntry::new(name, kind, "0".repeat(64), clock, "command");
        self.with(|store, s| put(store, &mut base(&s.listed, owner, clock)?, placeholder, None)).unwrap_or(Err(GuestError::Unavailable))
    }

    /// Adds a key and writes the file. `approver`: as in [`put`].
    pub(crate) fn add(&self, owner: &str, entry: GuestEntry, approver: Option<&str>, clock: &Clock) -> Result<(), GuestError> {
        self.change(owner, clock, |store, list| put(store, list, entry, approver))
    }

    /// Adds a `host` key and writes the file. A full list of `host` keys refuses nothing
    /// ([`make_host_place`]): root asked for this key. `own`: the hash of the key that it replaces.
    pub(crate) fn add_host(&self, owner: &str, entry: GuestEntry, own: Option<&str>, clock: &Clock) -> Result<(), GuestError> {
        self.change(owner, clock, |store, list| {
            make_host_place(list, own);
            put(store, list, entry, None)
        })
    }

    /// Ends what `which` names, when `caller` may (home-mode.md §3), and writes the file; gives how
    /// many keys were removed.
    pub(crate) fn revoke(&self, owner: &str, which: &Which<'_>, caller: &Caller, clock: &Clock) -> Result<usize, GuestError> {
        if !caller.host && !matches!(which, Which::Name(_)) {
            return Err(GuestError::Forbidden(ONLY_HOST));
        }
        let out = self.change(owner, clock, |_, list| match which {
            Which::Name(name) => remove(list, name, caller),
            Which::All => {
                let before = list.entries.len();
                list.entries.retain(|e| e.kind == KeyKind::Host);
                list.old_cookies_ended = true;
                Ok(before - list.entries.len())
            }
            Which::OldSignIns => {
                list.old_cookies_ended = true;
                Ok(0)
            }
        });
        if out == Err(GuestError::BadFile) && matches!(which, Which::All) {
            let empty = GuestList { owner: owner_fingerprint(owner), old_cookies_ended: true, ..GuestList::default() };
            return self.with(|store, s| s.save(store, empty)).unwrap_or(Err(GuestError::Unavailable)).map(|()| 0);
        }
        out
    }

    /// Writes the day of the last use of a key, and at home a new end date in the same write (task 0571):
    /// one write per key and day, and one more when the key comes home later on that day. True: the
    /// new end date is in the file, so the cookie gets a new life too. When the write fails, both stay in
    /// memory, so the next request does not try again.
    ///
    /// Two first requests at once: the second one finds the work done under the lock. A key that was revoked
    /// or that ended since the guard found it is not in the list any more. `at_home` runs without the lock.
    pub(crate) fn used(&self, owner: &str, hash: &str, clock: &Clock, at_home: impl FnOnce() -> bool) -> bool {
        if !clock.synced {
            return false;
        }
        let due = |s: &State| {
            let key = Self::valid(&s.listed, owner).iter().find(|e| e.secret_sha256 == hash && !e.ended(clock));
            key.map_or((false, false), |e| (e.last_used.as_ref() != Some(&clock.day()), e.renews(clock)))
        };
        let (new_day, renews) = self.with(|_, s| due(s)).unwrap_or_default();
        let home = renews && at_home();
        if !new_day && !home {
            return false;
        }
        self.with(|store, s| {
            s.refresh(store);
            let (new_day, renews) = due(s);
            let renews = renews && home;
            let Listed::Good(l) = &s.listed else { return false };
            if !new_day && !renews {
                return false;
            }
            let mut list = l.clone();
            for e in list.entries.iter_mut().filter(|e| e.secret_sha256 == hash) {
                e.last_used = Some(clock.day());
                if renews {
                    e.expires = clock.life_end();
                }
            }
            if s.save(store, list.clone()).is_err() {
                tracing::warn!("web: the day of the last use of a key was not saved; run `linkwatch check`");
                s.listed = Listed::Good(list);
                return false;
            }
            renews
        })
        .unwrap_or(false)
    }

    /// With a synced clock: writes the date when old cookies end (once), and the end date of each key
    /// that has none. Writes nothing when no date is missing.
    pub(crate) fn date(&self, owner: &str, clock: &Clock) -> Result<(), GuestError> {
        let open = |l: &GuestList| l.old_cookie_until.is_none() && !l.old_cookies_ended;
        let due = self.with(|_, s| match &s.listed {
            Listed::Missing => true,
            Listed::Good(l) => open(l) || Self::valid(&s.listed, owner).iter().any(GuestEntry::undated),
            Listed::Bad => false,
        });
        if !clock.synced || due != Some(true) {
            return Ok(());
        }
        self.change(owner, clock, |_, list| {
            if open(list) {
                list.old_cookie_until = Some(clock.life_end());
            }
            list.entries.iter_mut().filter(|e| e.undated()).for_each(|e| e.expires = clock.life_end());
            Ok(())
        })
    }
}
