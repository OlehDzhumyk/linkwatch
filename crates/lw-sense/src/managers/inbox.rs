//! The signals of the match rules, each with its sender checked (`senders`). The caller can drop [`Inbox::next`] at each
//! wait and call it again: no signal is lost, and a question to the bus about an owner goes on. It does not start again:
//! a caller that comes back each second would make the at most 2 s of a call longer and longer (task 0845).

use super::Received;
use super::senders::{Check, Senders, Unknown};
use futures::{Stream, StreamExt};
use std::time::Instant;
use tokio::task::JoinHandle;
use zbus::Message;

/// The owner of a bus name now. None: nobody.
type Owner = anyhow::Result<Option<String>>;

pub(super) struct Inbox<S> {
    signals: S,
    senders: Senders,
    start: Instant,
    /// The signal whose sender is not known yet, and the question to the bus about it.
    asking: Option<Asking>,
    /// The signal of a question that ended: it is checked again.
    unchecked: Option<Message>,
}

struct Asking {
    msg: Message,
    who: Unknown,
    /// A task of its own, so that a caller that goes away does not end the call. The timeout of the call bounds it.
    owner: JoinHandle<Owner>,
}

impl<S: Stream<Item = zbus::Result<Message>> + Unpin> Inbox<S> {
    /// `senders`: what is known at `start`, the time of the connection.
    pub(super) fn new(signals: S, senders: Senders, start: Instant) -> Self {
        Self { signals, senders, start, asking: None, unchecked: None }
    }

    /// The next signal of a source, or a lost one. None: the connection ended. `owner_of` asks the bus who owns a name.
    pub(super) async fn next<F>(&mut self, owner_of: impl Fn(&'static str) -> F) -> Option<anyhow::Result<Received>>
    where
        F: Future<Output = Owner> + Send + 'static,
    {
        loop {
            if let Some(asking) = &mut self.asking {
                // The caller can go away here: `asking` stays until its answer is there.
                let owner = (&mut asking.owner).await.unwrap_or_else(|e| Err(e.into()));
                if let Some(Asking { msg, who, .. }) = self.asking.take() {
                    self.senders.answer(who, owner, self.start.elapsed());
                    self.unchecked = Some(msg);
                }
            }
            let msg = match self.unchecked.take() {
                Some(msg) => msg,
                None => match self.signals.next().await? {
                    Ok(msg) => msg,
                    Err(e) => return Some(Err(e.into())),
                },
            };
            match self.senders.check(&msg, self.start.elapsed()) {
                Check::Read => return Some(Ok(Received::Signal(msg))),
                Check::Lost(source) => return Some(Ok(Received::Lost(source))),
                Check::Drop => {}
                Check::Ask(who) => self.asking = Some(Asking { owner: tokio::spawn(owner_of(who.name)), msg, who }),
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::parse::NM_DEVICE;
    use super::*;
    use std::cell::{Cell, RefCell};
    use tokio::sync::oneshot;

    /// Task 0845 f5: the reader goes to another event (the answer for a status code, the end of a window) while the bus
    /// is asked for the owner. The call goes on: one call, and the signal comes with its answer.
    #[tokio::test]
    async fn a_reader_that_comes_back_waits_for_the_same_owner_call() {
        let msg = Message::signal("/a", NM_DEVICE, "StateChanged").sender(":1.5").build(&(30u32, 100u32, 38u32)).unwrap();
        let start = Instant::now(); // ak-allow(test-wall-clock): the test reads no time until 2027-03-25
        let mut inbox = Inbox::new(futures::stream::iter([Ok(msg)]), Senders::default(), start);
        let (answer, bus) = oneshot::channel::<Owner>();
        let (calls, bus) = (Cell::new(0), RefCell::new(Some(bus)));
        let owner_of = |_| {
            calls.set(calls.get() + 1);
            let bus = bus.borrow_mut().take();
            async move { bus.ok_or_else(|| anyhow::anyhow!("a second call"))?.await? }
        };
        for _ in 0..3 {
            let other = async {
                for _ in 0..3 {
                    tokio::task::yield_now().await;
                }
            };
            tokio::select! {
                biased;
                _ = inbox.next(owner_of) => panic!("a signal before the answer of the bus"),
                () = other => {}
            }
        }
        answer.send(Ok(Some(":1.5".into()))).unwrap();
        let got = inbox.next(owner_of).await;
        assert!(matches!(got, Some(Ok(Received::Signal(_)))), "the signal of the owner is read, not lost");
        assert_eq!(calls.get(), 1, "calls to the bus");
        assert!(inbox.next(owner_of).await.is_none(), "the signal comes one time");
    }
}
