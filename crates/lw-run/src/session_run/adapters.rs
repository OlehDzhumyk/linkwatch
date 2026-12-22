//! The adapters of the paths for `meta.json` (task 0662): read at the start of the session and again
//! when an interface appears or is made again. A task of its own on the blocking pool, so a slow
//! file or a slow driver delays neither the start of the session nor a tick.

use super::*;
use lw_sense::adapter_id::AdapterWatch;

/// The pause between two looks at the index of each path, as the rescan of new interfaces: one small
/// file for each path. An adapter that was changed has its entry within this time.
const LOOK_EVERY: Duration = Duration::from_secs(10);

pub(super) async fn adapters_loop(ctx: Ctx) -> anyhow::Result<()> {
    follow(AdapterWatch::new("/"), LOOK_EVERY, &ctx.ifaces, &ctx.store, ctx.shutdown.clone()).await
}

/// Gives each new adapter of the paths of `ifaces` to the store until the stop. The stop does not
/// wait for a look that hangs.
async fn follow(
    mut watch: AdapterWatch,
    every: Duration,
    ifaces: &crate::hot_add::IfaceList,
    store: &StoreHandle,
    mut stop: watch::Receiver<bool>,
) -> anyhow::Result<()> {
    loop {
        let paths = ifaces.get();
        let look = tokio::task::spawn_blocking(move || {
            let found = watch.changed(paths.iter().map(|(name, _)| name.as_str()));
            (watch, found)
        });
        let (back, found) = tokio::select! {
            done = look => done.context("adapter thread")?,
            _ = stop.wait_for(|s| *s) => return Ok(()),
        };
        watch = back;
        if !found.is_empty() {
            store.add_adapters(found);
        }
        if sleep_or_stop(&mut stop, every).await {
            return Ok(());
        }
    }
}

#[cfg(test)]
#[cfg(target_os = "linux")]
mod tests {
    use super::*;
    use crate::hot_add::IfaceList;
    use std::path::Path;

    fn put(root: &Path, file: &str, text: &str) {
        let p = root.join(file);
        std::fs::create_dir_all(p.parent().unwrap()).unwrap();
        std::fs::write(p, text).unwrap();
    }

    /// The path and the kernel of each stored adapter.
    fn stored(meta: &Path) -> Vec<(String, Option<String>)> {
        let meta: SessionMeta = serde_json::from_slice(&std::fs::read(meta).unwrap()).unwrap();
        meta.adapters.into_iter().map(|a| (a.iface, a.kernel)).collect()
    }

    async fn wait_for(meta: &Path, want: &[(&str, &str)]) {
        let want: Vec<_> = want.iter().map(|(i, k)| (i.to_string(), Some(k.to_string()))).collect();
        let found = async {
            let mut every = tokio::time::interval(Duration::from_millis(20));
            while stored(meta) != want {
                every.tick().await;
            }
        };
        assert!(tokio::time::timeout(Duration::from_secs(15), found).await.is_ok(), "{want:?}, stored {:?}", stored(meta));
    }

    /// The adapter of the start, one that auto mode adds later, and one that is made again with
    /// other values under the same name: each is in `meta.json` while the session runs.
    #[tokio::test]
    async fn an_adapter_that_appears_or_changes_during_the_session_reaches_meta_json() {
        let (d, root) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
        put(root.path(), "proc/sys/kernel/osrelease", "one\n");
        put(root.path(), "sys/class/net/eth0/ifindex", "2\n");
        let meta = store::synth::meta("s", chrono::Utc::now());
        let (handle, _) = store::open(d.path(), meta, &config::Config::default().storage, (), Arc::new(|| false)).await.unwrap();
        let ifaces = IfaceList::new(vec![("eth0".into(), IfaceRole::Ethernet)]);
        let (stop, stopped) = watch::channel(false);
        let path = d.path().join("s/meta.json");
        let drive = async {
            wait_for(&path, &[("eth0", "one")]).await;
            put(root.path(), "sys/class/net/eth1/ifindex", "3\n");
            ifaces.add_new(vec![("eth1".into(), IfaceRole::Ethernet)]);
            wait_for(&path, &[("eth0", "one"), ("eth1", "one")]).await;
            put(root.path(), "proc/sys/kernel/osrelease", "two\n");
            put(root.path(), "sys/class/net/eth0/ifindex", "9\n");
            wait_for(&path, &[("eth0", "one"), ("eth1", "one"), ("eth0", "two")]).await;
            stop.send(true).unwrap();
        };
        let run = follow(AdapterWatch::new(root.path()), Duration::from_millis(20), &ifaces, &handle, stopped);
        let (done, ()) = tokio::join!(run, drive);
        done.unwrap();
        handle.close(serde_json::Value::Null).await.unwrap();
    }
}
