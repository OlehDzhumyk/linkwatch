use super::devices::Devices;
use super::facts::Facts;
use super::fixture::{self, Field, field};
use super::limits::{BATCH, MAX_STEPS, REPEAT_KEYS};
use super::reader::{Reader, empty_step};
use super::template::{Entry, Hit, classify};
use crate::model::{EventKind, HostAlertKind, IfaceRole, LogFact, LogTemplate};
use std::path::Path;
use std::time::Duration;

/// A word that is only in the message text: no stored field may hold it.
const MARKER: &str = "zebracanary";
/// Lines of other units over the entry budget of one poll (32 steps of 512 entries).
const BACKLOG: usize = BATCH * MAX_STEPS + 600;
const CAPACITY: usize = BACKLOG + 100;

/// A fake sysfs: the monitored `wlo1` is index 3 on PCI device `0000:00:14.3`, driver `iwlwifi`.
fn sysfs(root: &Path) {
    sysfs_of(root, "wlo1", "0000:00:14.3", "iwlwifi");
}

/// A fake sysfs: the interface `name` is index 3 on the device `bus`, driver `driver`.
fn sysfs_of(root: &Path, name: &str, bus: &str, driver: &str) {
    let dev = root.join("devices").join(bus);
    let drv = root.join("bus/drivers").join(driver);
    let net = root.join("sys/class/net").join(name);
    for d in [&dev, &drv, &net] {
        std::fs::create_dir_all(d).unwrap();
    }
    std::fs::write(net.join("ifindex"), "3\n").unwrap();
    std::os::unix::fs::symlink(&dev, net.join("device")).unwrap();
    std::os::unix::fs::symlink(&drv, dev.join("driver")).unwrap();
}

fn kernel(device: &str, message: &str) -> Vec<Field> {
    vec![field("_TRANSPORT", "kernel"), field("_KERNEL_DEVICE", device), field("MESSAGE", message)]
}

fn unit(name: &str, message: &str) -> Vec<Field> {
    vec![field("_TRANSPORT", "journal"), field("_SYSTEMD_UNIT", name), field("MESSAGE", message)]
}

fn firmware_restart() -> Vec<Field> {
    kernel("+pci:0000:00:14.3", &format!("iwlwifi 0000:00:14.3: Microcode SW error detected. Restarting 0x0. {MARKER}"))
}

/// A reader on a journal with one entry from before its start: the directory, the file, and
/// the reader after its first poll (which reads nothing).
fn open(wait: Duration) -> (tempfile::TempDir, std::path::PathBuf, Reader) {
    let dir = tempfile::tempdir().unwrap();
    let (journal, root) = (dir.path().join("journal"), dir.path().join("root"));
    std::fs::create_dir_all(&journal).unwrap();
    sysfs(&root);
    let file = journal.join("system.journal");
    fixture::write(&file, &[firmware_restart()], CAPACITY);
    let ifaces = [("wlo1".to_string(), IfaceRole::Wifi)];
    let mut reader = Reader::open_dirs(&[journal], &root, &ifaces, wait).unwrap();
    assert!(reader.poll().unwrap().events.is_empty(), "an entry from before the start is not read");
    (dir, file, reader)
}

/// [`read_waiting`] with short polls.
fn read(lines: Vec<Vec<Field>>, polls: usize) -> (Vec<EventKind>, usize) {
    read_waiting(lines, polls, Duration::from_millis(20))
}

/// `lines` appended to the journal of [`open`]: what `polls` polls give, and the full polls.
fn read_waiting(lines: Vec<Vec<Field>>, polls: usize, wait: Duration) -> (Vec<EventKind>, usize) {
    let (_dir, file, mut reader) = open(wait);
    let all: Vec<Vec<Field>> = std::iter::once(firmware_restart()).chain(lines).collect();
    fixture::write(&file, &all, CAPACITY);
    let (mut events, mut full) = (Vec::new(), 0);
    for _ in 0..polls {
        let polled = reader.poll().unwrap();
        full += usize::from(polled.full);
        events.extend(polled.events);
    }
    (events, full)
}

fn fact(template: LogTemplate) -> LogFact {
    fact_of(1, template)
}

/// The fact of entry `i` of the journal file.
fn fact_of(i: usize, template: LogTemplate) -> LogFact {
    LogFact { at: chrono::DateTime::from_timestamp_micros(fixture::realtime(i) as i64), ..LogFact::new(template) }
}

/// A firmware restart of a monitored interface: one fact with its template and driver, the
/// `driver_reset` alert, and no stored field holds the message text.
fn assert_firmware_restart(events: &[EventKind], entry: usize) {
    let restart = LogFact {
        driver: Some("iwlwifi".into()),
        iface: Some("wlo1".into()),
        role: Some(IfaceRole::Wifi),
        ..fact_of(entry, LogTemplate::FirmwareRestart)
    };
    let [EventKind::LogFact(got), EventKind::HostAlert { alert: HostAlertKind::DriverReset, iface, cause: None, .. }] = events else {
        panic!("{events:?}")
    };
    assert_eq!((got, iface.as_deref()), (&restart, Some("wlo1")));
    let stored = serde_json::to_string(events).unwrap();
    assert!(!stored.contains(MARKER) && !stored.contains("Microcode"), "{stored}");
}

#[test]
fn a_firmware_restart_of_a_monitored_interface_is_one_fact_and_a_driver_reset() {
    let (events, _) = read(vec![firmware_restart(), firmware_restart()], 20);
    assert_firmware_restart(&events, 1);
}

#[test]
fn a_zstd_compressed_message_is_read() {
    let mut line = firmware_restart();
    line.iter_mut().for_each(|f| f.zstd = true);
    let (events, _) = read(vec![line], 20);
    assert_firmware_restart(&events, 1);
}

#[test]
fn a_unit_outside_the_allow_list_gives_nothing() {
    let message = format!("wlo1: CTRL-EVENT-DISCONNECTED bssid=02:00:00:00:00:01 reason=3 {MARKER}");
    let (events, _) = read(vec![unit("sshd.service", &message)], 20);
    assert_eq!(events, []);
    let (events, _) = read(vec![unit("wpa_supplicant.service", &message)], 20);
    let disconnect = LogFact {
        driver: Some("iwlwifi".into()),
        iface: Some("wlo1".into()),
        role: Some(IfaceRole::Wifi),
        reason_code: Some(3),
        ..fact(LogTemplate::SupplicantDisconnect)
    };
    assert_eq!(events, [EventKind::LogFact(disconnect)], "the same line of an allowed unit");
}

#[test]
fn a_firmware_restart_of_an_interface_that_is_not_monitored_raises_no_alert() {
    let line = kernel("+pci:0000:02:00.0", "ath11k_pci 0000:02:00.0: firmware crashed: MHI_CB_EE_RDDM");
    let (events, _) = read(vec![line], 20);
    assert_eq!(events, [EventKind::LogFact(LogFact { driver: Some("ath11k_pci".into()), ..fact(LogTemplate::FirmwareRestart) })]);
}

#[test]
fn a_burst_of_kernel_lines_is_read_in_bounded_polls() {
    const BURST: usize = 10_000;
    let mut lines: Vec<Vec<Field>> = (0..BURST).map(|i| kernel("+pci:0000:00:14.3", &format!("iwlwifi 0000:00:14.3: line {i}"))).collect();
    lines.push(firmware_restart());
    let (events, full) = read(lines, 80);
    assert_eq!(full, 0, "10 000 entries are under the budget of 16 384 before a pause");
    assert_eq!(events.len(), 2, "the fact after the burst: {events:?}");
}

/// The polls of the reader of [`open`] after `lines` were appended, until the first fact: the
/// events of that poll, the full polls (that poll too), and the polls. A long wait, so that the
/// entry count ends a poll, not the clock (a slow debug host).
fn until_hit(lines: Vec<Vec<Field>>) -> (Vec<EventKind>, usize, usize) {
    const LONG: Duration = Duration::from_secs(30);
    let (_dir, file, mut reader) = open(Duration::from_millis(20));
    reader.wait = LONG;
    let all: Vec<Vec<Field>> = std::iter::once(firmware_restart()).chain(lines).collect();
    fixture::write(&file, &all, CAPACITY);
    let (mut full, mut polls) = (0, 0);
    loop {
        let polled = reader.poll().unwrap();
        polls += 1;
        full += usize::from(polled.full);
        if !polled.events.is_empty() || polls == 100 {
            return (polled.events, full, polls);
        }
    }
}

/// A backlog over the entry budget of one poll pauses the reader exactly once before the hit
/// behind it: the CPU bound of a busy host (0474 r1 f2).
#[test]
fn a_backlog_over_the_poll_budget_pauses_once_before_the_hit() {
    let mut lines: Vec<Vec<Field>> = (0..BACKLOG).map(|i| unit("sshd.service", &format!("session {i} opened"))).collect();
    lines.push(firmware_restart());
    let (events, full, polls) = until_hit(lines);
    assert_firmware_restart(&events, BACKLOG + 1);
    assert_eq!((full, polls), (1, 2), "full polls and polls up to the hit");
}

/// A step that read nothing is a wait only when it took its whole wait. A slow scan of many files
/// that returns before its wait ended is not a wait: the back-off starts (0474 r1 f1).
#[test]
fn a_step_is_empty_when_it_read_nothing_before_its_wait_ended() {
    let ms = Duration::from_millis;
    let rows = [
        (ms(0), 0, true),
        (ms(200), 0, true),
        (ms(249), 0, true),
        (ms(250), 0, false),
        (ms(400), 0, false),
        (ms(0), 1, false),
        (ms(200), 1, false),
    ];
    for (elapsed, raw, empty) in rows {
        assert_eq!(empty_step(elapsed, ms(250), raw), empty, "{elapsed:?} with {raw} entries");
    }
}

/// Lines that the filter drops do not delay a hit behind them: a busy host writes many lines of
/// other units.
#[test]
fn a_backlog_of_other_units_does_not_delay_a_hit() {
    let mut lines: Vec<Vec<Field>> = (0..10_000).map(|i| unit("sshd.service", &format!("session {i} opened"))).collect();
    lines.push(firmware_restart());
    let (events, _, polls) = until_hit(lines);
    assert_firmware_restart(&events, 10_001);
    assert!(polls <= 2, "{polls} polls");
}

/// Allowed lines spread in a backlog (every 400th is a kernel line) do not pause the reader after
/// each batch: the hit behind them comes after at most one pause (1 s each, the limit is 5 s).
#[test]
fn allowed_lines_in_a_backlog_do_not_pause_each_batch() {
    let mut lines: Vec<Vec<Field>> = (0..10_000)
        .map(|i| {
            if i % 400 == 0 {
                kernel("+pci:0000:00:14.3", &format!("iwlwifi 0000:00:14.3: line {i}"))
            } else {
                unit("sshd.service", "session opened")
            }
        })
        .collect();
    lines.push(firmware_restart());
    let (events, full, _) = until_hit(lines);
    assert_firmware_restart(&events, 10_001);
    assert!(full <= 1, "{full} full polls before the hit");
}

/// Each poll ends after the step that read an allowed entry: one line written before each poll
/// is one entry in that poll, in at most 2 steps (an object write can come before its header).
#[test]
fn a_poll_ends_after_the_step_that_read_an_entry() {
    let (_dir, file, mut reader) = open(Duration::from_millis(20));
    reader.wait = Duration::from_secs(30);
    let line = || unit("wpa_supplicant.service", "wlo1: CTRL-EVENT-DISCONNECTED bssid=02:00:00:00:00:01 reason=3");
    for n in 1..=6 {
        let all: Vec<Vec<Field>> = std::iter::once(firmware_restart()).chain(std::iter::repeat_with(line).take(n)).collect();
        fixture::write(&file, &all, CAPACITY);
        let polled = reader.poll().unwrap();
        assert_eq!((polled.entries, polled.full), (1, false), "line {n}");
        assert!(polled.steps <= 2, "line {n}: {} steps", polled.steps);
    }
}

/// One row: the transport, the device, the message, and the hit.
fn hit(template: LogTemplate, driver: Option<&'static str>, iface: Option<&'static str>, reason_code: Option<u16>) -> Option<Hit<'static>> {
    Some(Hit { template, driver, iface, reason_code })
}

#[test]
fn the_templates_give_typed_parts_only() {
    use LogTemplate as T;
    let rows: [(bool, &str, Option<Hit<'static>>); 17] = [
        (true, "iwlwifi 0000:00:14.3: Microcode SW error detected. Restarting 0x0.", hit(T::FirmwareRestart, Some("iwlwifi"), None, None)),
        (true, "brcmfmac: brcmf_fw_crashed: Firmware has halted or crashed", hit(T::FirmwareRestart, Some("brcmfmac"), None, None)),
        (true, "mt7921e 0000:01:00.0: chip reset", hit(T::FirmwareRestart, Some("mt7921e"), None, None)),
        (true, "mt76: chip reset", hit(T::FirmwareRestart, Some("mt76"), None, None)),
        // An interface name is not a driver (0423 r1 f4).
        (true, "wlan1: firmware crashed", hit(T::FirmwareRestart, None, None, None)),
        (true, "wlx02000000000a: firmware crashed", hit(T::FirmwareRestart, None, None, None)),
        (true, "usb 1-2: USB disconnect, device number 5", hit(T::UsbDisconnect, None, None, None)),
        (true, "usb 1-2: reset high-speed USB device number 5 using xhci_hcd", hit(T::UsbReset, None, None, None)),
        (true, "NETDEV WATCHDOG: eth0 (r8169): transmit queue 0 timed out", hit(T::TxTimeout, Some("r8169"), Some("eth0"), None)),
        (
            true,
            "r8169 0000:03:00.0 eth0: NETDEV WATCHDOG: CPU: 3: transmit queue 0 timed out 5304 ms",
            hit(T::TxTimeout, Some("r8169"), Some("eth0"), None),
        ),
        (true, "Out of memory: Killed process 4242 (someapp) total-vm:1000kB", hit(T::OomKill, None, None, None)),
        (true, "oom-kill:constraint=CONSTRAINT_NONE,task=someapp,pid=4242", None),
        (
            false,
            "wlan0: CTRL-EVENT-DISCONNECTED bssid=02:00:00:00:00:01 reason=4 locally_generated=1",
            hit(T::SupplicantDisconnect, None, Some("wlan0"), Some(4)),
        ),
        (false, "<warn>  [1800000000.1234] dhcp4 (wlan0): request timed out", hit(T::DhcpFailure, None, Some("wlan0"), None)),
        (false, "No DHCPOFFERS received.", hit(T::DhcpFailure, None, None, None)),
        (false, "<info>  [1800000000.1234] device (wlan0): state change: activated -> deactivating", None),
        (true, "usb 1-2: new high-speed USB device number 6 using xhci_hcd", None),
    ];
    for (kernel, message, want) in rows {
        assert_eq!(classify(Entry { kernel, message }), want, "{message}");
    }
}

/// A journal file that cannot be read next to one that can: an idle poll still waits, so the
/// caller's loop does not spin. Polls of 100 ms in 1 s are about 10; a spin is thousands. Each
/// step there opens and scans every file again: after the first poll, one step a poll.
#[test]
fn an_idle_poll_waits_also_beside_a_file_that_cannot_be_read() {
    use std::os::unix::fs::PermissionsExt;
    use std::sync::atomic::{AtomicBool, Ordering};
    const SPIN: usize = 1000;
    let dir = tempfile::tempdir().unwrap();
    fixture::write(&dir.path().join("system.journal"), &[firmware_restart()], 16);
    let closed = dir.path().join("user-1000.journal");
    fixture::write(&closed, &[firmware_restart()], 16);
    std::fs::set_permissions(&closed, std::fs::Permissions::from_mode(0o000)).unwrap();
    let mut reader = Reader::open_dirs(&[dir.path().to_path_buf()], dir.path(), &[], Duration::from_millis(100)).unwrap();
    let done = std::sync::Arc::new(AtomicBool::new(false));
    // The timer waits 1 s on a channel that the test keeps open.
    let (keep, second) = std::sync::mpsc::channel::<()>();
    let timer = std::thread::spawn({
        let done = done.clone();
        move || {
            let _ = second.recv_timeout(Duration::from_secs(1));
            done.store(true, Ordering::Relaxed);
        }
    });
    let (mut polls, mut steps) = (0, Vec::new());
    while !done.load(Ordering::Relaxed) && polls < SPIN {
        let polled = reader.poll().unwrap();
        assert!(!polled.full);
        steps.push(polled.steps);
        polls += 1;
    }
    drop(keep);
    timer.join().unwrap();
    assert!(polls <= 20, "{polls} idle polls in 1 s");
    assert!(steps.iter().skip(1).all(|&n| n <= 1), "library steps a poll: {steps:?}");
}

#[test]
fn a_journal_path_in_a_log_line_is_its_file_name() {
    use super::paths::short;
    let id = "0123456789abcdef0123456789abcdef";
    let rows = [
        (format!("permission denied: /var/log/journal/{id}/system.journal"), "permission denied: system.journal"),
        (format!("open \"/run/log/journal/{id}/user-1000.journal\" failed"), "open \"user-1000.journal\" failed"),
        ("no journal in /var/log/journal".to_string(), "no journal in (journal dir)"),
        ("corrupt entry".to_string(), "corrupt entry"),
    ];
    for (text, want) in rows {
        assert_eq!(short(&text), want);
    }
}

#[test]
fn a_journal_that_cannot_be_read_says_why() {
    use super::reader::not_seen;
    use crate::model::LogNotSeen;
    let dir = tempfile::tempdir().unwrap();
    let missing = [dir.path().join("no-journal-here")];
    let Err(e) = Reader::open_dirs(&missing, dir.path(), &[], Duration::from_millis(20)) else { panic!("opened a missing directory") };
    assert_eq!(e.why, LogNotSeen::Missing);
    let denied = sdjournal::SdJournalError::PermissionDenied { path: dir.path().join("system.journal") };
    assert_eq!(not_seen(&denied), LogNotSeen::Permission);
    let io = std::io::Error::from(std::io::ErrorKind::PermissionDenied);
    assert_eq!(not_seen(&sdjournal::SdJournalError::Io { op: "open", path: None, source: io }), LogNotSeen::Permission);
}

/// The events of `hits` (hit, `_KERNEL_DEVICE`, entry time in ms) on the fake sysfs at `root` with
/// the monitored `wlo1`, one list for each hit.
fn facts_of(root: &Path, hits: &[(Hit<'_>, Option<&str>, u64)]) -> Vec<Vec<EventKind>> {
    let mut facts = Facts::new(Devices::new(root, &[("wlo1".to_string(), IfaceRole::Wifi)]));
    let each = |(hit, device, ms): &(Hit<'_>, Option<&str>, u64)| {
        let mut out = Vec::new();
        facts.add(*hit, *device, ms * 1000, &mut out);
        out
    };
    hits.iter().map(each).collect()
}

fn alerts(events: &[EventKind]) -> usize {
    events.iter().filter(|e| matches!(e, EventKind::HostAlert { alert: HostAlertKind::DriverReset, .. })).count()
}

fn templates(events: &[EventKind]) -> Vec<LogTemplate> {
    events.iter().filter_map(|e| if let EventKind::LogFact(f) = e { Some(f.template) } else { None }).collect()
}

/// A crash of a USB Wi-Fi adapter writes a USB reset and a firmware restart within 10 s: two
/// facts, one `driver_reset` alert (0423 r1 f3).
#[test]
fn a_usb_crash_with_a_reset_and_a_firmware_restart_is_one_driver_reset() {
    let dir = tempfile::tempdir().unwrap();
    sysfs_of(dir.path(), "wlo1", "1-2:1.0", "mt7921u");
    let usb = Hit { template: LogTemplate::UsbReset, driver: None, iface: None, reason_code: None };
    let firmware = Hit { template: LogTemplate::FirmwareRestart, driver: Some("mt7921u"), ..usb };
    let got = facts_of(dir.path(), &[(usb, Some("+usb:1-2"), 1_000), (firmware, Some("+usb:1-2:1.0"), 3_000)]).concat();
    assert_eq!(templates(&got), [LogTemplate::UsbReset, LogTemplate::FirmwareRestart], "{got:?}");
    assert_eq!(alerts(&got), 1, "{got:?}");
}

/// A flood of firmware lines with more driver names than the repeat table keeps does not drop
/// the window of a monitored interface: its crash dump stays one fact and one alert (0423 r1 f3).
#[test]
fn a_flood_of_driver_names_keeps_the_window_of_a_monitored_interface() {
    let dir = tempfile::tempdir().unwrap();
    sysfs(dir.path());
    let restart = Hit { template: LogTemplate::FirmwareRestart, driver: Some("iwlwifi"), iface: None, reason_code: None };
    let names: Vec<String> = (0..2 * REPEAT_KEYS).map(|i| format!("flood{i}")).collect();
    let flood = names.iter().zip(1_000..).map(|(n, ms)| (Hit { driver: Some(n.as_str()), ..restart }, Some("+pci:0000:02:00.0"), ms));
    let mut hits = vec![(restart, Some("+pci:0000:00:14.3"), 500)];
    hits.extend(flood);
    hits.push((restart, Some("+pci:0000:00:14.3"), 5_000));
    let got = facts_of(dir.path(), &hits);
    assert_eq!(alerts(&got[0]), 1);
    assert!(got[1..hits.len() - 1].iter().all(|e| templates(e) == [LogTemplate::FirmwareRestart]), "each new driver is one fact");
    assert_eq!(got[hits.len() - 1], [], "the same crash 4.5 s later");
}

/// A first word that names a monitored interface is not a driver: the templates do not know the
/// monitored names, so the facts check them (0423 r1 f4).
#[test]
fn a_monitored_interface_name_is_not_a_driver() {
    let dir = tempfile::tempdir().unwrap();
    sysfs(dir.path());
    let restart = Hit { template: LogTemplate::FirmwareRestart, driver: Some("wlo1"), iface: None, reason_code: None };
    let got = facts_of(dir.path(), &[(restart, None, 1_000)]).concat();
    assert_eq!(
        got,
        [EventKind::LogFact(LogFact {
            at: chrono::DateTime::from_timestamp_micros(1_000_000),
            ..LogFact::new(LogTemplate::FirmwareRestart)
        })]
    );
}
