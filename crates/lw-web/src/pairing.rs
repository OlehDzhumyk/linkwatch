//! The pairing table (task 0443 step 2). STUB: the red test commit; the table comes next.

use std::net::IpAddr;
use std::time::Instant;

pub(crate) const RANDOM_LEN: usize = 34;

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Code(String);

impl Code {
    pub(crate) fn parse(_input: &str) -> Option<Self> {
        None
    }
    pub(crate) fn as_str(&self) -> &str {
        &self.0
    }
    pub(crate) fn shown(&self) -> String {
        self.0.clone()
    }
}

pub(crate) struct Entry {
    pub(crate) code: Code,
    wait: String,
}

impl Entry {
    pub(crate) fn wait(&self) -> &str {
        &self.wait
    }
}

#[derive(Debug, PartialEq, Eq)]
pub(crate) enum Status {
    Waiting { left_s: u64 },
    Approved,
    Expired,
    Gone,
}

#[derive(Debug, PartialEq, Eq)]
pub(crate) enum Approve {
    Done,
    NotFound,
    Already,
}

#[derive(Debug)]
pub(crate) enum NewError {
    Full,
}

#[derive(Default)]
pub(crate) struct Pairing {
    entries: Vec<Entry>,
}

impl Pairing {
    pub(crate) fn new_entry(
        &mut self,
        _now: Instant,
        _ip: IpAddr,
        _ua: &str,
        _next: &str,
        _r: &[u8; RANDOM_LEN],
    ) -> Result<&Entry, NewError> {
        self.entries.push(Entry { code: Code(String::new()), wait: String::new() });
        self.entries.last().ok_or(NewError::Full)
    }
    pub(crate) fn find(&mut self, _now: Instant, _wait: &str) -> Option<&Entry> {
        None
    }
    pub(crate) fn approve(&mut self, _now: Instant, _code: &Code, _fp: u64) -> Approve {
        Approve::NotFound
    }
    pub(crate) fn status(&mut self, _now: Instant, _wait: &str, _fp: u64) -> Status {
        Status::Gone
    }
    pub(crate) fn claim(&mut self, _now: Instant, _wait: &str, _fp: u64) -> Result<String, Status> {
        Err(Status::Gone)
    }
    pub(crate) fn waiting(&mut self, _now: Instant) -> Vec<&Entry> {
        Vec::new()
    }
    pub(crate) fn fingerprint(&self, _tok: &str) -> u64 {
        0
    }
}
