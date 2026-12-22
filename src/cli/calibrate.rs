//! `calibrate`: measure the idle baseline and write it to `<data_dir>/calibration.json`.

use lw_check as check;
use lw_config::Config;
use lw_model::IfaceRole;
use lw_run::Candidates;
use lw_store::session_id::WHICH_DATA_DIR;
use std::path::{Path, PathBuf};

pub(crate) async fn run(cfg: &Config, seconds: u64) -> anyhow::Result<bool> {
    let (ifaces, gaps) = paths_and_gaps(lw_run::find_ifaces(cfg));
    check::print(&gaps);
    eprintln!("calibrating for {seconds} s: keep this device and the network idle ...");
    let c = check::calibrate(&ifaces, cfg.targets.gateway, seconds).await;
    let ok = check::print(&check::calibration_items(&c));
    match save(&cfg.data_dir, serde_json::to_vec_pretty(&c)) {
        Ok(path) => println!("written: {}", path.display()),
        Err(e) => eprintln!("{e}"),
    }
    println!("informational: not yet used by analyze/compare");
    Ok(ok)
}

/// The paths to calibrate, and the lines of what the result will not have (task 0627). `found`: None
/// when the interfaces were not read.
fn paths_and_gaps(found: Option<Candidates>) -> (Vec<(String, IfaceRole)>, Vec<check::Item>) {
    let gaps = check::calibration_gaps(found.as_ref());
    (found.unwrap_or_default().paths, gaps)
}

/// Writes `<data_dir>/calibration.json`. The error text never holds the data dir path.
fn save(data_dir: &Path, json: serde_json::Result<Vec<u8>>) -> Result<PathBuf, String> {
    let path = data_dir.join("calibration.json");
    json.map_err(anyhow::Error::from)
        .and_then(|j| std::fs::write(&path, j).map_err(anyhow::Error::from))
        .map_err(|e| format!("could not write calibration.json in the data dir: {e:#} ({WHICH_DATA_DIR})"))?;
    Ok(path)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Task 0627: an empty result says why it is empty. A warning does not change the exit code.
    #[test]
    fn a_calibration_names_what_it_does_not_measure() {
        let path = |n: &str| (n.to_string(), IfaceRole::Ethernet);
        let read = |paths, no_role: &[&str]| Some(Candidates { paths, no_role: no_role.iter().map(|n| n.to_string()).collect() });
        // (case, found, paths, start of each line)
        let rows = [
            ("not read", None, vec![], vec!["interfaces: the network interfaces of this system cannot be read"]),
            ("no role", read(vec![path("net0")], &["net7", "net8"]), vec![path("net0")], vec!["iface net7: ", "iface net8: "]),
            ("control: read, and there is none", read(vec![], &[]), vec![], vec![]),
            ("control: a path", read(vec![path("net0")], &[]), vec![path("net0")], vec![]),
        ];
        for (case, found, paths, want) in rows {
            let (got, gaps) = paths_and_gaps(found);
            assert_eq!(got, paths, "{case}");
            assert_eq!(gaps.len(), want.len(), "{case}: {gaps:?}");
            for (gap, want) in gaps.iter().zip(want) {
                assert!(gap.level == check::Level::Warn && format!("{}: {}", gap.name, gap.detail).starts_with(want), "{case}: {gap:?}");
            }
        }
    }

    /// Task 0578: the write failure names the setting of the data dir, never its path.
    #[test]
    fn a_write_failure_does_not_show_the_data_dir() {
        let tmp = tempfile::tempdir().unwrap();
        for data in [tmp.path().join("private-data"), PathBuf::from("private-relative")] {
            let err = save(&data, Ok(Vec::new())).unwrap_err();
            assert!(err.contains("calibration.json") && err.contains(WHICH_DATA_DIR), "{err}");
            assert!(!err.contains(data.to_str().unwrap()), "{err}");
        }
    }
}
