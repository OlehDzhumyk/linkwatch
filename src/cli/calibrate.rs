//! `calibrate`: measure the idle baseline and write it to `<data_dir>/calibration.json`.

use lw_check as check;
use lw_config::Config;

pub(crate) async fn run(cfg: &Config, seconds: u64) -> anyhow::Result<bool> {
    let ifaces = lw_run::resolve_ifaces(cfg);
    eprintln!("calibrating for {seconds} s: keep this device and the network idle ...");
    let c = check::calibrate(&ifaces, cfg.targets.gateway, seconds).await;
    let ok = check::print(&check::calibration_items(&c));
    let path = cfg.data_dir.join("calibration.json");
    match serde_json::to_vec_pretty(&c).map_err(anyhow::Error::from).and_then(|j| std::fs::write(&path, j).map_err(anyhow::Error::from)) {
        Ok(()) => println!("written: {}", path.display()),
        Err(e) => eprintln!("could not write {}: {e:#}", path.display()),
    }
    println!("informational: not yet used by analyze/compare");
    Ok(ok)
}
