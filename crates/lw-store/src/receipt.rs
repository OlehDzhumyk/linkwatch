//! The answer of the writer to a sender that must know if its record is in the file (task 0607):
//! [`StoreHandle::send`] only counts a lost record, and a person who makes a mark needs an error.

use crate::StoreHandle;
use crate::model::Record;
use crate::queued::Queued;
use std::sync::{Arc, Condvar, Mutex, MutexGuard};
use std::time::Instant;
use tokio::sync::mpsc::error::TrySendError;

/// What the writer did with a record.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Stored {
    /// The record is still on its way.
    Waiting,
    /// Its line is in the file: the OS took it.
    Yes,
    /// It is in no file and will never be.
    No,
}

/// Why the store did not take a record.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NotSent {
    /// The queue of the writer is full.
    Full,
    /// The writer has stopped.
    Closed,
}

#[derive(Debug)]
struct Slot {
    stored: Mutex<Stored>,
    changed: Condvar,
}

impl Slot {
    fn lock(&self) -> MutexGuard<'_, Stored> {
        self.stored.lock().unwrap_or_else(|e| e.into_inner())
    }
}

/// The sender's side of one record.
#[derive(Debug, Clone)]
pub struct Receipt(Arc<Slot>);

impl Receipt {
    /// The receipt of a record that is stored already.
    pub fn stored() -> Self {
        Self(Arc::new(Slot { stored: Mutex::new(Stored::Yes), changed: Condvar::new() }))
    }

    /// The answer now. Never waits.
    pub fn now(&self) -> Stored {
        *self.0.lock()
    }

    /// Waits for the answer until `limit` ([`Stored::Waiting`]: none came). For a blocking thread.
    pub fn wait_until(&self, limit: Instant) -> Stored {
        let left = limit.saturating_duration_since(Instant::now());
        let waited = self.0.changed.wait_timeout_while(self.0.lock(), left, |s| *s == Stored::Waiting);
        *waited.unwrap_or_else(|e| e.into_inner()).0
    }
}

/// The writer's side. A reply that is dropped with no answer (the writer died) says [`Stored::No`].
pub(crate) struct Reply(Arc<Slot>);

impl Reply {
    pub(crate) fn pair() -> (Self, Receipt) {
        let slot = Arc::new(Slot { stored: Mutex::new(Stored::Waiting), changed: Condvar::new() });
        (Self(slot.clone()), Receipt(slot))
    }

    pub(crate) fn answer(self, stored: bool) {
        *self.0.lock() = if stored { Stored::Yes } else { Stored::No };
    }
}

impl Drop for Reply {
    fn drop(&mut self) {
        let mut stored = self.0.lock();
        if *stored == Stored::Waiting {
            *stored = Stored::No;
        }
        drop(stored);
        self.0.changed.notify_all();
    }
}

impl StoreHandle {
    /// [`StoreHandle::send`] for a sender that must know what became of its record. Never blocks. A
    /// record that the queue refuses is not counted as dropped: the sender gets the error.
    pub fn send_confirmed(&self, rec: Record) -> Result<Receipt, NotSent> {
        let (reply, receipt) = Reply::pair();
        match self.tx.try_send(Queued { reply: Some(reply), ..Queued::now(rec, self.clock.as_ref()) }) {
            Ok(()) => Ok(receipt),
            Err(TrySendError::Full(_)) => Err(NotSent::Full),
            Err(TrySendError::Closed(_)) => Err(NotSent::Closed),
        }
    }
}
