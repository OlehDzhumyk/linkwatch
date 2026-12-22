//! The pairing table (task 0443 step 2, docs/design/web-pairing.md §3, §4; state table: ADR 0016).
//! A browser without the token gets a waiting entry: a public code and a wait secret (its
//! cookie). The owner approves the code, or rejects the entry by its id; only the wait secret
//! claims. Memory only, pure: the caller gives the clock (time since the table was made,
//! [`Pairing::now`]) and the random bytes, so tests need no sleep and a restart forgets every entry.

mod blocks;
mod code;

pub(crate) use code::{Code, Typed};

use crate::Peer;
use crate::keys::NewKey;
use crate::limits::{PAIR_CLAIM_WINDOW_S, PAIR_CODE_LIFE_S, PAIR_MAX_PER_IP, PAIR_MAX_WAITING};
use code::CODE_LEN;
use std::hash::BuildHasher;
use std::net::IpAddr;
use std::time::{Duration, Instant};

/// RFC 4648 base32, lower case: the wait secret is never typed.
const WAIT_ALPHABET: &[u8; 32] = b"abcdefghijklmnopqrstuvwxyz234567";
/// 26 characters of 5 bits: 130 bits.
const WAIT_LEN: usize = 26;
/// 12 characters of 5 bits: 60 bits. The id is no secret; it must only never come again.
const ID_LEN: usize = 12;
/// Random bytes for one entry: 5 bits of each byte make one character.
pub(crate) const RANDOM_LEN: usize = CODE_LEN + WAIT_LEN + ID_LEN;
/// Most characters of the user agent kept for the Allow page.
const UA_MAX_CHARS: usize = 120;

fn char_of(alphabet: &[u8; 32], b: u8) -> char {
    // 32 divides 256, so every character has the same chance.
    char::from(alphabet[usize::from(b & 31)])
}

#[derive(Clone, Debug, PartialEq, Eq)]
enum State {
    Waiting,
    /// `fingerprint`: of the owner token at the approval; a claim after a token change is refused.
    Approved {
        at: Duration,
        fingerprint: u64,
        grant: NewKey,
    },
    /// The owner refused it: no code finds it, and its claim gives nothing.
    Rejected,
}

/// One waiting browser.
pub(crate) struct Entry {
    /// Names the entry in an answer that must not hold its code.
    pub(crate) id: String,
    pub(crate) code: Code,
    wait: String,
    created: Duration,
    pub(crate) from: Peer,
    pub(crate) ua: String,
    pub(crate) next: String,
    state: State,
}

impl Entry {
    /// The wait secret: the value of the pair cookie. Never logged, never in JSON.
    pub(crate) fn wait(&self) -> &str {
        &self.wait
    }

    pub(crate) fn age(&self, now: Duration) -> Duration {
        now.saturating_sub(self.created)
    }

    pub(crate) fn approved(&self) -> bool {
        matches!(self.state, State::Approved { .. })
    }

    /// Whether a code finds it: it waits for the owner or for its claim.
    fn live(&self, now: Duration) -> bool {
        self.state != State::Rejected && !self.expired(now)
    }

    fn expired(&self, now: Duration) -> bool {
        let life = Duration::from_secs(PAIR_CODE_LIFE_S);
        match &self.state {
            State::Waiting => self.age(now) >= life,
            State::Rejected => false,
            State::Approved { at, .. } => {
                let at = *at;
                let end =
                    (at + Duration::from_secs(PAIR_CLAIM_WINDOW_S)).min(self.created + life + Duration::from_secs(PAIR_CLAIM_WINDOW_S));
                now >= end
            }
        }
    }

    /// No use after this time: the entry leaves the table.
    fn dead(&self, now: Duration) -> bool {
        self.age(now) >= Duration::from_secs(PAIR_CODE_LIFE_S + PAIR_CLAIM_WINDOW_S)
    }

    fn status(&self, now: Duration, fingerprint: u64) -> Status {
        match &self.state {
            _ if self.expired(now) => Status::Expired,
            State::Waiting => Status::Waiting { left_s: Duration::from_secs(PAIR_CODE_LIFE_S).saturating_sub(self.age(now)).as_secs() },
            State::Approved { fingerprint: f, .. } if *f != fingerprint => Status::Gone,
            State::Approved { .. } => Status::Approved,
            State::Rejected => Status::Rejected,
        }
    }
}

/// What the waiting browser sees.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Status {
    Waiting {
        left_s: u64,
    },
    Approved,
    /// The owner refused it.
    Rejected,
    Expired,
    /// No entry for this wait secret: used, dropped, a token change, or a restart.
    Gone,
}

impl Status {
    pub(crate) fn name(self) -> &'static str {
        match self {
            Self::Waiting { .. } => "waiting",
            Self::Approved => "approved",
            Self::Rejected => "rejected",
            Self::Expired => "expired",
            Self::Gone => "gone",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Approve {
    Done,
    NotFound,
    Already,
}

#[derive(Debug)]
pub(crate) enum NewError {
    /// [`PAIR_MAX_WAITING`] live entries, or [`PAIR_MAX_PER_IP`] approvals of one IP that wait for
    /// their claim: refused, so an open code or an approval stays alive.
    Full,
    /// Another entry has the first 4 characters of the random code; the caller asks again with
    /// other bytes.
    Taken,
    /// The owner rejected an entry of this address less than [`PAIR_BLOCK_S`](crate::limits::PAIR_BLOCK_S) ago.
    Blocked,
}

/// The waiting entries of one service process.
pub(crate) struct Pairing {
    entries: Vec<Entry>,
    blocks: blocks::Blocks,
    /// The key of the token fingerprint: random per process, never stored.
    key: std::collections::hash_map::RandomState,
    /// The start of the clock of this table.
    started: Instant,
}

impl Default for Pairing {
    fn default() -> Self {
        let key = std::collections::hash_map::RandomState::new();
        Self { entries: Vec::new(), blocks: blocks::Blocks::default(), key, started: Instant::now() }
    }
}

impl Pairing {
    /// The time for the calls below: monotonic, since this table was made.
    pub(crate) fn now(&self) -> Duration {
        self.started.elapsed()
    }

    /// A fingerprint of the owner token, to see a token change between approval and claim.
    pub(crate) fn fingerprint(&self, tok: &str) -> u64 {
        self.key.hash_one(tok)
    }

    fn sweep(&mut self, now: Duration) {
        self.entries.retain(|e| !e.dead(now));
    }

    fn live_count(&self, now: Duration, ip: Option<IpAddr>) -> usize {
        self.entries.iter().filter(|e| e.live(now) && ip.is_none_or(|i| e.from.ip == i)).count()
    }

    /// A new entry. A 3rd live entry of one IP drops its oldest waiting one (never an approval that
    /// waits for its claim; with 2 such approvals it is refused); a 9th live entry is refused. No
    /// two entries share their first 4 characters, whatever their state: 4 typed characters never
    /// find an entry that came after the one that a person saw.
    pub(crate) fn new_entry(
        &mut self,
        now: Duration,
        from: Peer,
        ua: &str,
        next: &str,
        random: &[u8; RANDOM_LEN],
    ) -> Result<&Entry, NewError> {
        self.sweep(now);
        if self.blocks.holds(from.ip, now) {
            return Err(NewError::Blocked);
        }
        let code = Code::draw(random);
        if self.entries.iter().any(|e| e.code.head() == code.head()) {
            return Err(NewError::Taken);
        }
        if self.live_count(now, Some(from.ip)) >= PAIR_MAX_PER_IP {
            let oldest_waiting = self.entries.iter().position(|e| e.from.ip == from.ip && e.live(now) && !e.approved());
            let Some(i) = oldest_waiting else { return Err(NewError::Full) };
            self.entries.remove(i);
        }
        if self.live_count(now, None) >= PAIR_MAX_WAITING {
            return Err(NewError::Full);
        }
        let text = |bytes: &[u8]| bytes.iter().map(|b| char_of(WAIT_ALPHABET, *b)).collect();
        let (wait, id) = random[CODE_LEN..].split_at(WAIT_LEN);
        let (wait, id) = (text(wait), text(id));
        let ua = ua.chars().take(UA_MAX_CHARS).collect();
        self.entries.push(Entry { id, code, wait, created: now, from, ua, next: next.into(), state: State::Waiting });
        self.entries.last().ok_or(NewError::Full)
    }

    fn index_of_wait(&self, wait: &str) -> Option<usize> {
        // Every entry is compared, so the time does not tell which one matched.
        let found = self.entries.iter().map(|e| crate::access::eq_const(e.wait.as_bytes(), wait.as_bytes()));
        found.enumerate().fold(None, |acc, (i, hit)| if hit { Some(i) } else { acc })
    }

    /// The live entry of a pair cookie (a reload shows the same code).
    pub(crate) fn find(&mut self, now: Duration, wait: &str) -> Option<&Entry> {
        self.sweep(now);
        self.index_of_wait(wait).map(|i| &self.entries[i]).filter(|e| e.live(now))
    }

    /// The live entry of a typed code (the Allow page, `match`).
    pub(crate) fn by_code(&mut self, now: Duration, code: &Typed) -> Option<&Entry> {
        self.sweep(now);
        self.entries.iter().find(|e| code.is_of(&e.code) && e.live(now))
    }

    /// The owner approves `code`; the browser gets the key `grant` at its claim. `fingerprint`: of the owner token now.
    pub(crate) fn approve(&mut self, now: Duration, code: &Typed, fingerprint: u64, grant: NewKey) -> Approve {
        self.sweep(now);
        match self.entries.iter_mut().find(|e| code.is_of(&e.code) && e.live(now)) {
            None => Approve::NotFound,
            Some(e) if e.approved() => Approve::Already,
            Some(e) => {
                e.state = State::Approved { at: now, fingerprint, grant };
                Approve::Done
            }
        }
    }

    /// The owner refuses the live entry `id`, approved or not, and its address gets no new code for a
    /// while. A client on this host is not blocked: a proxy puts every client behind its address.
    /// The answer says whether the address is blocked now; `None`: no live entry has this id.
    pub(crate) fn reject(&mut self, now: Duration, id: &str) -> Option<bool> {
        self.sweep(now);
        let e = self.entries.iter_mut().find(|e| e.id == id && e.live(now))?;
        e.state = State::Rejected;
        let blocked = !e.from.at_host();
        if blocked {
            self.blocks.add(e.from.ip, now);
        }
        Some(blocked)
    }

    pub(crate) fn status(&mut self, now: Duration, wait: &str, fingerprint: u64) -> Status {
        self.sweep(now);
        self.index_of_wait(wait).map_or(Status::Gone, |i| self.entries[i].status(now, fingerprint))
    }

    /// The waiting browser takes its approval: the entry leaves the table, and the caller sets
    /// the cookie of the grant and opens `next`. An approval from before a token change is removed too.
    pub(crate) fn claim(&mut self, now: Duration, wait: &str, fingerprint: u64) -> Result<(String, NewKey), Status> {
        self.sweep(now);
        let Some(i) = self.index_of_wait(wait) else { return Err(Status::Gone) };
        match self.entries[i].status(now, fingerprint) {
            Status::Approved => {
                let e = self.entries.remove(i);
                match e.state {
                    State::Approved { grant, .. } => Ok((e.next, grant)),
                    State::Waiting | State::Rejected => Err(Status::Gone),
                }
            }
            Status::Gone => {
                self.entries.remove(i);
                Err(Status::Gone)
            }
            other => Err(other),
        }
    }

    /// The live entries that wait for an approval, oldest first (`web approve` without a code).
    pub(crate) fn waiting(&mut self, now: Duration) -> Vec<&Entry> {
        self.sweep(now);
        self.entries.iter().filter(|e| e.live(now) && !e.approved()).collect()
    }
}
