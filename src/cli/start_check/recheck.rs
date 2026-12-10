//! The one repeat of the start check (task 0449). A path can come up just after the service start
//! (DHCP, a Wi-Fi association, a late adapter). Without a second run, the card keeps its block
//! until a person asks for a new check.

use super::Runner;
use lw_check::limits::START_RECHECK_DELAY_S;
use std::future::Future;
use std::time::Duration;

impl Runner {
    /// The run of the service start. `wait` is the clock: the service gives `tokio::time::sleep`.
    pub(crate) fn start_first<W>(&self, wait: impl FnOnce(Duration) -> W + Send + 'static)
    where
        W: Future<Output = ()> + Send,
    {
        let Some(first) = self.launch() else { return };
        let runner = self.clone();
        tokio::spawn(async move {
            if first.await.is_ok_and(|r| r.may_come_up) {
                wait(Duration::from_secs(START_RECHECK_DELAY_S)).await;
                runner.start();
            }
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use lw_check::{Item, Level};
    use lw_config::Config;
    use lw_web::CheckLevel;
    use std::sync::Arc;
    use std::sync::atomic::{AtomicUsize, Ordering};
    use tokio::sync::oneshot;

    fn fail(code: &'static str, name: &str) -> Vec<Item> {
        vec![Item { code, level: Level::Fail, name: name.into(), detail: "dead".into(), fix: None }]
    }

    /// (case, the first result, whether it gets one more run)
    type Row = (&'static str, fn() -> Vec<Item>, bool);

    #[tokio::test]
    async fn a_failed_path_at_the_start_gets_one_more_run() {
        let rows: [Row; 3] = [
            ("no live path", || fail("no_live_path", "live path"), true),
            ("one dead path", || fail("iface_no_ipv4", "iface wlan9 (Wifi)"), true),
            ("no ICMP permission", || fail("icmp_permission", "icmp permission"), false),
        ];
        for (case, first, again) in rows {
            let calls = Arc::new(AtomicUsize::new(0));
            let count = calls.clone();
            let check: super::super::CheckFn = Arc::new(move || {
                let items = if count.fetch_add(1, Ordering::SeqCst) == 0 { first() } else { Vec::new() };
                Box::pin(async move { items })
            });
            let runner = Runner::new(&Config::default(), check, Duration::from_secs(20));
            // The clock of the test: it tells the delay and ends when the test says so.
            let (asked_tx, asked) = oneshot::channel();
            let (end, ended) = oneshot::channel::<()>();
            runner.start_first(move |delay| async move {
                let _ = asked_tx.send(delay);
                let _ = ended.await;
            });
            let delay = asked.await.ok();
            assert_eq!(delay, again.then_some(Duration::from_secs(START_RECHECK_DELAY_S)), "{case}");
            if !again {
                continue;
            }
            assert_eq!(calls.load(Ordering::SeqCst), 1, "{case}: the second run waits for the delay");
            end.send(()).unwrap();
            let mut state = runner.state.subscribe();
            let cleared = state.wait_for(|r| r.check.as_ref().is_some_and(|c| c.level == CheckLevel::Go));
            tokio::time::timeout(Duration::from_secs(20), cleared).await.expect("the second result is published").unwrap();
            assert_eq!(calls.load(Ordering::SeqCst), 2, "{case}");
        }
    }
}
