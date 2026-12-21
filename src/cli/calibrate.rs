//! `calibrate`: measure the idle baseline and write it to `<data_dir>/calibration.json`.

use lw_check as check;
use lw_config::Config;
use lw_store::session_id::WHICH_DATA_DIR;
use std::path::{Path, PathBuf};

pub(crate) async fn run(cfg: &Config, seconds: u64) -> anyhow::Result<bool> {
    let ifaces = lw_run::resolve_ifaces(cfg);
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
