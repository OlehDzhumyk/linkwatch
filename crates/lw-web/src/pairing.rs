//! The pairing table (task 0443 step 2, docs/design/web-pairing.md §3, §4; state table: ADR 0016).
//! A browser without the token gets a waiting entry: a public code and a wait secret (its
//! cookie). The owner approves the code; only the wait secret claims. Memory only, pure: the
//! caller gives the clock (time since the table was made, [`Pairing::now`]) and the random bytes,
//! so tests need no sleep and a restart forgets every entry.

use crate::limits::{PAIR_CLAIM_WINDOW_S, PAIR_CODE_LIFE_S, PAIR_MAX_PER_IP, PAIR_MAX_WAITING};
use std::hash::BuildHasher;
use std::net::IpAddr;
use std::time::{Duration, Instant};

/// Crockford base32, lower case: no `i l o u`, so a person cannot misread a letter.
const CODE_ALPHABET: &[u8; 32] = b"0123456789abcdefghjkmnpqrstvwxyz";
/// RFC 4648 base32, lower case: the wait secret is never typed.
const WAIT_ALPHABET: &[u8; 32] = b"abcdefghijklmnopqrstuvwxyz234567";
const CODE_LEN: usize = 8;
/// 26 characters of 5 bits: 130 bits.
const WAIT_LEN: usize = 26;
/// Random bytes for one entry: 5 bits of each byte make one character.
pub(crate) const RANDOM_LEN: usize = CODE_LEN + WAIT_LEN;
/// Most characters of the user agent kept for the Allow page.
const UA_MAX_CHARS: usize = 120;

fn char_of(alphabet: &[u8; 32], b: u8) -> char {
    // 32 divides 256, so every character has the same chance.
    char::from(alphabet[usize::from(b & 31)])
}

/// A pairing code: 8 characters of [`CODE_ALPHABET`]. Not a credential (§3).
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Code(String);

impl Code {
    /// A typed code: case does not matter, `-` and spaces are ignored, `o` is `0`, `i` and `l`
    /// are `1`. None unless 8 characters of the alphabet remain.
    pub(crate) fn parse(input: &str) -> Option<Self> {
        let mut out = String::with_capacity(CODE_LEN);
        for c in input.chars().filter(|c| *c != '-' && !c.is_whitespace()) {
            let c = match c.to_ascii_lowercase() {
                'o' => '0',
                'i' | 'l' => '1',
                c => c,
            };
            if !c.is_ascii() || !CODE_ALPHABET.contains(&(c as u8)) {
                return None;
            }
            out.push(c);
        }
        (out.len() == CODE_LEN).then_some(Self(out))
    }

    /// The 8 characters without the hyphen (the QR address, the API).
    pub(crate) fn as_str(&self) -> &str {
        &self.0
    }

    /// The code as a person reads it: `xxxx-xxxx`.
    pub(crate) fn shown(&self) -> String {
        format!("{}-{}", &self.0[..4], &self.0[4..])
    }
}

/// What an approval gives the waiting browser.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Grant {
    /// The owner token (step 2).
    Full,
    /// A new view-only credential with this name (step 3). `made_by`: `scan` or `command`.
    View { name: String, made_by: &'static str },
}

#[derive(Clone, Debug, PartialEq, Eq)]
enum State {
    Waiting,
    /// `fingerprint`: of the owner token at the approval; a claim after a token change is refused.
    Approved {
        at: Duration,
        fingerprint: u64,
        grant: Grant,
    },
}

/// One waiting browser.
pub(crate) struct Entry {
    pub(crate) code: Code,
    wait: String,
    created: Duration,
    pub(crate) ip: IpAddr,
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

    fn expired(&self, now: Duration) -> bool {
        let life = Duration::from_secs(PAIR_CODE_LIFE_S);
        match &self.state {
            State::Waiting => self.age(now) >= life,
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
    Expired,
    /// No entry for this wait secret: used, dropped, a token change, or a restart.
    Gone,
}

impl Status {
    pub(crate) fn name(self) -> &'static str {
        match self {
            Self::Waiting { .. } => "waiting",
            Self::Approved => "approved",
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
    /// The random code is already in use; the caller asks again with other bytes.
    Taken,
}

/// The waiting entries of one service process.
pub(crate) struct Pairing {
    entries: Vec<Entry>,
    /// The key of the token fingerprint: random per process, never stored.
    key: std::collections::hash_map::RandomState,
    /// The start of the clock of this table.
    started: Instant,
}

impl Default for Pairing {
    fn default() -> Self {
        Self { entries: Vec::new(), key: std::collections::hash_map::RandomState::new(), started: Instant::now() }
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
        self.entries.iter().filter(|e| !e.expired(now) && ip.is_none_or(|i| e.ip == i)).count()
    }

    /// A new entry. A 3rd live entry of one IP drops its oldest waiting one (never an approval that
    /// waits for its claim; with 2 such approvals it is refused); a 9th live entry is refused.
    pub(crate) fn new_entry(
        &mut self,
        now: Duration,
        ip: IpAddr,
        ua: &str,
        next: &str,
        random: &[u8; RANDOM_LEN],
    ) -> Result<&Entry, NewError> {
        self.sweep(now);
        let code = Code(random[..CODE_LEN].iter().map(|b| char_of(CODE_ALPHABET, *b)).collect());
        if self.entries.iter().any(|e| e.code == code) {
            return Err(NewError::Taken);
        }
        if self.live_count(now, Some(ip)) >= PAIR_MAX_PER_IP {
            let oldest_waiting = self.entries.iter().position(|e| e.ip == ip && !e.expired(now) && !e.approved());
            let Some(i) = oldest_waiting else { return Err(NewError::Full) };
            self.entries.remove(i);
        }
        if self.live_count(now, None) >= PAIR_MAX_WAITING {
            return Err(NewError::Full);
        }
        let wait = random[CODE_LEN..].iter().map(|b| char_of(WAIT_ALPHABET, *b)).collect();
        let ua = ua.chars().take(UA_MAX_CHARS).collect();
        self.entries.push(Entry { code, wait, created: now, ip, ua, next: next.into(), state: State::Waiting });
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
        self.index_of_wait(wait).map(|i| &self.entries[i]).filter(|e| !e.expired(now))
    }

    /// The live entry of a code (the Allow page).
    pub(crate) fn by_code(&mut self, now: Duration, code: &Code) -> Option<&Entry> {
        self.sweep(now);
        self.entries.iter().find(|e| e.code == *code && !e.expired(now))
    }

    /// The owner approves `code` with `grant`. `fingerprint`: of the owner token now.
    pub(crate) fn approve(&mut self, now: Duration, code: &Code, fingerprint: u64, grant: Grant) -> Approve {
        self.sweep(now);
        match self.entries.iter_mut().find(|e| e.code == *code && !e.expired(now)) {
            None => Approve::NotFound,
            Some(e) if e.approved() => Approve::Already,
            Some(e) => {
                e.state = State::Approved { at: now, fingerprint, grant };
                Approve::Done
            }
        }
    }

    pub(crate) fn status(&mut self, now: Duration, wait: &str, fingerprint: u64) -> Status {
        self.sweep(now);
        self.index_of_wait(wait).map_or(Status::Gone, |i| self.entries[i].status(now, fingerprint))
    }

    /// The waiting browser takes its approval: the entry leaves the table, and the caller sets
    /// the cookie of the grant and opens `next`. An approval from before a token change is removed too.
    pub(crate) fn claim(&mut self, now: Duration, wait: &str, fingerprint: u64) -> Result<(String, Grant), Status> {
        self.sweep(now);
        let Some(i) = self.index_of_wait(wait) else { return Err(Status::Gone) };
        match self.entries[i].status(now, fingerprint) {
            Status::Approved => {
                let e = self.entries.remove(i);
                match e.state {
                    State::Approved { grant, .. } => Ok((e.next, grant)),
                    State::Waiting => Err(Status::Gone),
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
        self.entries.iter().filter(|e| !e.expired(now) && !e.approved()).collect()
    }
}
