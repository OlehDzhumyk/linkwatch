//! Task 0479: `linkwatch check --lang uk` prints Ukrainian words; without the flag the output is the
//! English of before, byte for byte.

use crate::host::{Ctx, checks};
use crate::{Item, Lang, Line, render};
use lw_model::{EvidenceLevel, IfaceRole};
use std::path::{Path, PathBuf};

/// A fake `/sys` and `/proc` tree, removed at the end.
struct Tree(PathBuf);

impl Drop for Tree {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn write(root: &Path, rel: &str, value: &str) {
    let p = root.join(rel);
    std::fs::create_dir_all(p.parent().unwrap()).unwrap();
    std::fs::write(p, value).unwrap();
}

/// A host with a USB tethering link that auto mode skips (usb0) and a strict `rp_filter` on wlo1,
/// which shares a subnet with another path. The driver of usb0 is a symlink: without Unix the host has
/// no tethering line, and only the asserts about that line are Unix code.
fn host_lines() -> Vec<Line> {
    let tree = Tree(std::env::temp_dir().join(format!("lw-lang-{}", uuid::Uuid::new_v4())));
    let net = tree.0.join("sys/class/net");
    let dev = net.join("usb0/device");
    std::fs::create_dir_all(&dev).unwrap();
    write(&net, "usb0/type", "1\n");
    write(&net, "usb0/address", "da:4f:1e:00:00:02\n");
    #[cfg(unix)]
    std::os::unix::fs::symlink("../../../bus/usb/drivers/rndis_host", dev.join("driver")).unwrap();
    std::fs::create_dir_all(net.join("wlo1")).unwrap();
    write(&tree.0, "proc/sys/net/ipv4/conf/all/rp_filter", "1");
    write(&tree.0, "proc/sys/net/ipv4/conf/wlo1/rp_filter", "0");
    checks(&tree.0, &[("wlo1".into(), IfaceRole::Wifi)], &Ctx { shared_subnet: true, ..Default::default() })
}

fn named<'a>(lines: &'a [Line], name: &str) -> &'a Line {
    lines.iter().find(|l| l.name == name).unwrap_or_else(|| panic!("no line {name}"))
}

/// The fix line under an item: the fix starts in the column of the detail.
fn fix_line(fix: &str) -> String {
    format!("{}fix: {fix}\n", " ".repeat(29))
}

/// Reject 1: on a host with a skipped tethering link, `check --lang uk` prints its Ukrainian line
/// and no English item text.
#[test]
fn check_in_ukrainian_prints_the_tethering_line_and_no_english_item_text() {
    let lines = host_lines();
    let uk: Vec<Item> = lines.iter().map(|l| l.localized(Lang::Uk)).collect();
    let out = render(&uk, Lang::Uk);
    #[cfg(unix)]
    {
        let tether = "info  USB-модем usb0         роздавання інтернету через USB (rndis_host), не вимірюється\n";
        let fix = "виправлення: щоб вимірювати його, додайте до конфігурації [[interfaces]] name = \"usb0\"\n";
        assert!(out.contains(tether) && out.contains(fix), "{out}");
    }
    assert!(out.contains("FAIL  rp_filter wlo1         діє 1 (all=1, wlo1=0)\n"), "{out}");
    // Every English text that has other Ukrainian words is gone; no English word is left.
    for (en, uk) in lines.iter().map(|l| (l.localized(Lang::En), l.localized(Lang::Uk))) {
        let pairs = [(en.name, uk.name), (en.detail, uk.detail), (en.fix.unwrap_or_default(), uk.fix.unwrap_or_default())];
        for (en, uk) in pairs.iter().filter(|(en, uk)| en != uk) {
            assert!(!out.contains(en.as_str()) && out.contains(uk.as_str()), "{en:?} / {uk:?}\n{out}");
        }
    }
    for word in ["fix:", "tethering", " not ", " the ", " to ", " and ", " is "] {
        assert!(!out.contains(word), "{word:?} in\n{out}");
    }
    // The codes and the levels are the ones of the English lines.
    let codes = |lang| lines.iter().map(|l| l.localized(lang)).map(|i| (i.code, i.level)).collect::<Vec<_>>();
    assert_eq!(codes(Lang::Uk), codes(Lang::En));
}

/// Reject 3: without `--lang` the output of an item is the English of before, byte for byte.
#[test]
fn the_default_output_is_the_english_of_before() {
    let lines = host_lines();
    let printed = |line: &Line| render(&[line.localized(Lang::default())], Lang::default());
    #[cfg(unix)]
    assert_eq!(
        printed(named(&lines, "tethering usb0")),
        format!(
            "info  tethering usb0         USB tethering (rndis_host), not measured\n{}",
            fix_line("to measure it, add [[interfaces]] name = \"usb0\" to the config")
        )
    );
    assert_eq!(
        printed(named(&lines, "rp_filter wlo1")),
        format!(
            "FAIL  rp_filter wlo1         effective 1 (all=1, wlo1=0)\n{}",
            fix_line(
                "strict mode drops replies on the second interface; set net.ipv4.conf.all.rp_filter=2 and the per-interface value to 0 or 2"
            )
        )
    );
    let seen = crate::evidence_level::Seen { live: None, dropin: false, in_service: false };
    let evidence = crate::evidence_level::item_of(EvidenceLevel::Diagnose, &seen, &|_| String::new());
    assert_eq!(printed(&evidence), "WARN  evidence level         diagnose: not known, linkwatch is not running\n");
    // The start check and the web read the English item: the same as the default output.
    for l in &lines {
        let (a, b) = (l.localized(Lang::En), l.clone().into_item());
        assert_eq!((a.code, a.level, a.name, a.detail, a.fix), (b.code, b.level, b.name, b.detail, b.fix));
    }
    assert!(crate::print(&[evidence.localized(Lang::En)]), "a WARN line is not a failure");
    assert!(!crate::print(&[named(&lines, "rp_filter wlo1").clone().into_item()]));
}
