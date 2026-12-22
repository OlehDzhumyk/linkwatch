//! The texts of the printout (`lib.rs::print_in`), the readiness block (`readiness.rs`) and
//! `linkwatch calibrate` (`calibrate.rs`): English and Ukrainian side by side.

texts! {
    /// A fact only: an error of the OS, a value of another crate, a list of names, or nothing.
    VALUE: "{v}" => same;
    PRINT_FIX: "fix: {fix}" => "виправлення: {fix}";

    READY_TITLE: "readiness: {word}" => "готовність: {word}";
    READY_GO: "GO: nothing found that spoils a conclusion" => "GO: не знайдено нічого, що псує висновок";
    READY_CAVEATS: "GO WITH CAVEATS: the run works, some conclusions will be weaker" => "GO WITH CAVEATS: замір працює, деякі висновки будуть слабшими";
    READY_NO_GO: "NO-GO: fix the blocking item before the run" => "NO-GO: перед заміром виправте блокувальну проблему";
    READY_TOP: "  top action: {fix}" => "  спершу зробіть це: {fix}";
    READY_TOP_SPOILS: "    [{code}] spoils: {spoils}" => "    [{code}] псує: {spoils}";
    READY_TOP_EVIDENCE: "    evidence: {evidence}" => "    знайдено: {evidence}";
    READY_ALSO: "  also:" => "  також:";
    READY_ALSO_SPOILS: "    - [{code}] spoils: {spoils}" => "    - [{code}] псує: {spoils}";
    READY_ALSO_EVIDENCE: "      evidence: {evidence}" => "      знайдено: {evidence}";
    READY_ALSO_FIX: "      fix: {fix}" => "      виправлення: {fix}";
    READY_ACCEPT: "  accept a risk with [advisor] accept = [\"<code>\"] in the config."
        => "  щоб прийняти ризик, додайте до конфігурації [advisor] accept = [\"<code>\"].";
    READY_EVIDENCE: "{detail} (threshold: {threshold})" => "{detail} (поріг: {threshold})";
    READY_NO_FIX: "see docs/ADVISOR.md" => "див. docs/ADVISOR.md";

    /// Task 0432: the item of the escalation rule (`readiness/escalate.rs`). `{blind}` is a `BLIND_*`
    /// text, `{code}` the code of the blind.
    ESC_NAME: "after incidents" => "після інцидентів";
    ESC_DETAIL: "{n} incidents in {days} days ended inconclusive, hidden by {blind} ({code}): {starts}"
        => "інцидентів за {days} днів, які не вдалося віднести до причини: {n}; їх приховала умова «{blind}» ({code}): {starts}";
    BLIND_BUSY_CHANNEL: "a busy Wi-Fi channel" => "зайнятий канал Wi-Fi";
    BLIND_WEAK_SIGNAL: "a weak Wi-Fi signal" => "слабкий сигнал Wi-Fi";
    BLIND_CLOCK_UNSYNCED: "an unsynchronized clock" => "годинник не синхронізовано";
    BLIND_POWER_SAVE: "Wi-Fi power save" => "енергозбереження Wi-Fi";
    BLIND_VPN: "an active VPN" => "активний VPN";
    BLIND_MONITOR_GAP: "a gap in the monitoring" => "перерва в моніторингу";
    BLIND_OBSERVER_POLLUTED: "an untrusted measuring host" => "ненадійний пристрій-спостерігач";
    BLIND_SELF_TRAFFIC: "own heavy traffic" => "власний великий трафік";
    BLIND_OWN_SPEED_TESTS: "own speed tests" => "власні тести швидкості";
    BLIND_ISP_HOP_UNKNOWN: "an unknown ISP hop" => "вузол провайдера невідомий";
    BLIND_GATEWAY_SILENT: "a router that does not answer probes" => "роутер не відповідає на запити";
    ESC_FIX_POWER_SAVE: "turn Wi-Fi power save off: sudo iw dev <iface> set power_save off (or NetworkManager wifi.powersave = 2)"
        => "вимкніть енергозбереження Wi-Fi: sudo iw dev <iface> set power_save off (або в NetworkManager wifi.powersave = 2)";
    ESC_FIX_DIAGNOSE: "raise the evidence level: sudo linkwatch level diagnose, then restart the service"
        => "підвищте рівень доказів: sudo linkwatch level diagnose, потім перезапустіть службу";
    ESC_FIX_DEEP: "set the evidence level deep for 48 h: sudo linkwatch level deep --hours 48"
        => "увімкніть рівень доказів deep на 48 год: sudo linkwatch level deep --hours 48";
    ESC_FIX_PACK: "deep did not remove the blind: measure from a second point, or send the support pack to the router admin"
        => "deep не прибрав цю умову: виміряйте з другої точки або надішліть пакет підтримки адміністраторові роутера";

    CAL_JITTER_DETAIL: "p99 {p99} ms, max {max} ms over {s} s" => "p99 {p99} мс, макс. {max} мс за {s} с";
    CAL_JITTER_FIX: "the host is busy; idle RTT below includes host delay" => "хост зайнятий; RTT у спокої нижче містить затримку хоста";
    CAL_GATEWAY_NAME: "gateway" => "шлюз";
    /// Names no address (ADR 0012, task 0228).
    CAL_IPV6: "the configured gateway is IPv6; calibrate pings IPv4 only and used the IPv4 gateway of each interface"
        => "заданий шлюз має адресу IPv6; calibrate пінгує лише IPv4, тому взяв шлюз IPv4 кожного інтерфейсу";
    CAL_BASELINE_NAME: "baseline {iface}" => "базова лінія {iface}";
    CAL_NOT_MEASURED: "no carrier, address or gateway: not measured" => "немає зв'язку, адреси або шлюзу: не виміряно";
    CAL_BASELINE: "{gw}: p50 {p50} p95 {p95} p99 {p99} ms, loss {loss}% ({lost}/{sent}), nic errors {nic}"
        => "{gw}: p50 {p50} p95 {p95} p99 {p99} мс, втрати {loss}% ({lost}/{sent}), помилки NIC {nic}";
    CAL_BASELINE_FIX: "the idle path is already noisy: later RTT spikes below this level are normal for this device and place"
        => "шлях шумний уже в спокої: пізніші сплески RTT нижче цього рівня нормальні для цього пристрою й місця";
}
