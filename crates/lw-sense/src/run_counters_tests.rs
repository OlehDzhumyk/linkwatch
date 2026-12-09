//! `not_seen` names a source that is not there, not a value that the kernel cannot give now.

use super::*;

#[test]
fn speed_and_duplex_are_not_seen_only_when_the_file_does_not_exist() {
    let root = std::env::temp_dir().join(format!("lw-sense-not-seen-{}", uuid::Uuid::new_v4()));
    let base = root.join("sys/class/net/wlan0");
    // Wi-Fi, or a cable port without carrier: the files are there. The read of each fails (here a
    // directory, EINVAL on a kernel).
    std::fs::create_dir_all(base.join("speed")).unwrap();
    std::fs::create_dir_all(base.join("duplex")).unwrap();
    let mut c = Collector::new(&root, vec!["wlan0".into()]);
    let listed = |r: &RunCounters| -> Vec<String> {
        r.not_seen.iter().filter(|n| n.ends_with(":speed_mbps") || n.ends_with(":duplex")).cloned().collect()
    };
    let unreadable = c.read(1);
    assert_eq!(listed(&unreadable), [] as [&str; 0]);
    assert_eq!(unreadable.links[0].speed_mbps, None, "unknown, never 0");
    assert_eq!(unreadable.links[0].duplex, None, "unknown, never a guess");

    // The files read now, but hold the kernel's words for unknown (-1, "unknown").
    std::fs::remove_dir(base.join("speed")).unwrap();
    std::fs::remove_dir(base.join("duplex")).unwrap();
    std::fs::write(base.join("speed"), "-1\n").unwrap();
    std::fs::write(base.join("duplex"), "unknown\n").unwrap();
    assert_eq!(listed(&c.read(2)), [] as [&str; 0]);

    std::fs::remove_file(base.join("speed")).unwrap();
    std::fs::remove_file(base.join("duplex")).unwrap();
    assert_eq!(listed(&c.read(3)), ["wlan0:speed_mbps", "wlan0:duplex"]);
    std::fs::remove_dir_all(&root).unwrap();
}
