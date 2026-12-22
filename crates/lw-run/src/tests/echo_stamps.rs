//! Task 0641: the socket that keeps the kernel time stamps on lives as long as the process, so also
//! over a session switch. Without it a fast reply of the router has no stamp.

use super::*;

#[tokio::test]
async fn the_process_holds_the_socket_that_keeps_the_stamps_on() {
    let d = tempfile::tempdir().unwrap();
    let cfg = Arc::new(test_config(d.path()));
    let p = Process::new(cfg.clone(), resolve_ifaces(&cfg), Live::new());
    assert_eq!(p._echo_stamps.is_some(), cfg!(target_os = "linux"), "only Linux has these stamps");
}
