//! The adapters of the paths for `meta.json` (task 0662): read at the start of the session and again
//! when an interface appears or is made again. A task of its own, and each path on a thread of
//! its own of the blocking pool: a slow file or a slow driver delays neither the start of the session,
//! nor a tick, nor the adapter of another path (task 0698).

use super::*;
use lw_sense::adapter_id::AdapterWatch;
use std::collections::HashSet;

/// The pause between two looks at the index of each path, as the rescan of new interfaces: one small
/// file for each path. An adapter that was changed has its entry within this time.
const LOOK_EVERY: Duration = Duration::from_secs(10);

pub(super) async fn adapters_loop(ctx: Ctx) -> anyhow::Result<()> {
    follow(AdapterWatch::new("/"), LOOK_EVERY, &ctx.ifaces, &ctx.store, ctx.shutdown.clone()).await
}

/// Gives each new adapter of the paths of `ifaces` to the store until the stop, each when it is
/// ready. `new` is the watch for a path that was not seen yet. A path has one look at a time, so one
/// that hangs keeps one thread. The stop does not wait for it.
async fn follow(
    new: AdapterWatch,
    every: Duration,
    ifaces: &crate::hot_add::IfaceList,
    store: &StoreHandle,
    mut stop: watch::Receiver<bool>,
) -> anyhow::Result<()> {
    let mut known: HashSet<String> = HashSet::new();
    let mut idle: Vec<(String, AdapterWatch)> = Vec::new();
    let mut looks = JoinSet::new();
    let mut tick = tokio::time::interval(every);
    tick.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Delay);
    loop {
        tokio::select! {
            _ = stop.wait_for(|s| *s) => break,
            Some(done) = looks.join_next() => {
                let (name, watch, found) = done.context("adapter thread")?;
                store.add_adapters(found);
                idle.push((name, watch));
            }
            _ = tick.tick() => {
                let paths = ifaces.get();
                let added = paths.iter().filter(|(name, _)| known.insert(name.clone()));
                idle.extend(added.map(|(name, _)| (name.clone(), new.clone())));
                for (name, mut watch) in idle.drain(..) {
                    looks.spawn_blocking(move || {
                        let found = watch.changed([name.as_str()]);
                        (name, watch, found)
                    });
                }
            }
        }
    }
    store.add_adapters(idle.into_iter().flat_map(|(_, watch)| watch.unanswered()).collect());
    Ok(())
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

    /// Task 0698: the driver of the first path hangs. The two others get their entries, also the one
    /// that comes later, and the stop does not wait.
    #[tokio::test]
    async fn a_path_that_hangs_does_not_hold_the_others() {
        use std::os::fd::AsRawFd;
        let (d, root) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
        put(root.path(), "proc/sys/kernel/osrelease", "one\n");
        put(root.path(), "sys/class/net/eth1/ifindex", "3\n");
        // A pipe in the place of the file: a read waits until the end of this test drops `_writer`.
        let (reader, _writer) = std::io::pipe().unwrap();
        std::fs::create_dir_all(root.path().join("sys/class/net/eth0")).unwrap();
        let pipe = format!("/proc/self/fd/{}", reader.as_raw_fd());
        std::os::unix::fs::symlink(pipe, root.path().join("sys/class/net/eth0/ifindex")).unwrap();
        let meta = store::synth::meta("s", chrono::Utc::now());
        let (handle, _) = store::open(d.path(), meta, &config::Config::default().storage, (), Arc::new(|| false)).await.unwrap();
        let ifaces = IfaceList::new(vec![("eth0".into(), IfaceRole::Ethernet), ("eth1".into(), IfaceRole::Ethernet)]);
        let (stop, stopped) = watch::channel(false);
        let path = d.path().join("s/meta.json");
        let drive = async {
            wait_for(&path, &[("eth1", "one")]).await;
            put(root.path(), "sys/class/net/eth2/ifindex", "4\n");
            ifaces.add_new(vec![("eth2".into(), IfaceRole::Ethernet)]);
            wait_for(&path, &[("eth1", "one"), ("eth2", "one")]).await;
            stop.send(true).unwrap();
        };
        let run = follow(AdapterWatch::new(root.path()), Duration::from_millis(20), &ifaces, &handle, stopped);
        let run = tokio::time::timeout(Duration::from_secs(40), run);
        let (done, ()) = tokio::join!(run, drive);
        done.expect("the stop waits for the path that hangs").unwrap();
        handle.close(serde_json::Value::Null).await.unwrap();
    }
}
