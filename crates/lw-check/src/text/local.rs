//! The texts of the local checks (`preflight_local.rs`, `retention.rs`, `evidence_level.rs`,
//! `web_token.rs`, `web_guests.rs`, `web_home.rs`): English and Ukrainian side by side.

texts! {
    DATA_DIR_NAME: "data dir" => "тека даних";
    DATA_DIR_OK: "{dir} writable, {gb} GB free" => "{dir} доступна для запису, вільно {gb} ГБ";
    DATA_DIR_LOW_FIX: "free space or set data_dir elsewhere" => "звільніть місце або задайте data_dir в іншому місці";
    DATA_DIR_ERR: "{dir}: {err}" => same;
    DATA_DIR_ERR_FIX: "create it and give the service user write access, or set data_dir"
        => "створіть її й дайте користувачу служби право запису, або задайте data_dir";

    CLOCK_NAME: "clock" => "годинник";
    CLOCK_CHRONY_UNSYNCED: "chrony runs but is not synchronized (stratum {stratum})" => "chrony працює, але не синхронізований (stratum {stratum})";
    CLOCK_CHRONY_UNSYNCED_FIX: "check `chronyc sources`: the NTP servers are not reachable" => "перевірте `chronyc sources`: сервери NTP недоступні";
    CLOCK_CHRONY: "NTP synchronized (chrony, stratum {stratum}, offset {offset} ms, max error {error} ms)"
        => "синхронізовано з NTP (chrony, stratum {stratum}, зсув {offset} мс, макс. похибка {error} мс)";
    CLOCK_LOOSE_FIX: "the clock error is above 100 ms; cross-device comparisons will be loose"
        => "похибка годинника понад 100 мс; порівняння між пристроями будуть неточними";
    CLOCK_SYNCED: "NTP synchronized ({source})" => "синхронізовано з NTP ({source})";
    CLOCK_UNKNOWN: "sync state unknown" => "стан синхронізації невідомий";
    CLOCK_UNKNOWN_FIX: "enable chrony or systemd-timesyncd; timestamps are compared across observers and router logs"
        => "увімкніть chrony або systemd-timesyncd; мітки часу порівнюються між спостерігачами та з журналами роутера";

    WIRED_NAME: "wired path" => "кабельний шлях";
    WIRED_NONE: "no Ethernet interface is monitored" => "жоден інтерфейс Ethernet не відстежується";
    WIRED_FIX: "connect a cable to a router LAN port (or list the NIC under [[interfaces]]) so Wi-Fi can be compared with a wired path"
        => "під'єднайте кабель до LAN-порту роутера (або вкажіть мережеву карту в [[interfaces]]), щоб Wi-Fi можна було порівняти з кабельним шляхом";

    PORT_NAME: "web port" => "веб-порт";
    PORT_OURS: "{listen} (the running linkwatch service)" => "{listen} (працює служба linkwatch)";
    PORT_BUSY: "{listen}: {err}" => same;
    PORT_BUSY_FIX: "change [web] listen; the monitor still runs without the UI" => "змініть [web] listen; моніторинг працює й без веб-інтерфейсу";

    RETENTION_NAME: "retention" => "зберігання";
    RETENTION_OFF: "off: no data is deleted by age or size" => "вимкнено: дані не видаляються ні за віком, ні за розміром";
    RETENTION_LIMITS: "max_age_days {age}, max_bytes {bytes}" => same;
    RETENTION_NO_PASS: "{limits}; no pass yet" => "{limits}; проходу ще не було";
    RETENTION_OVER: "{limits}; {over} bytes over max_bytes: only data that is never deleted is left"
        => "{limits}; на {over} байтів більше за max_bytes: лишилися тільки дані, які ніколи не видаляються";
    RETENTION_OVER_FIX: "raise storage.retention.max_bytes or free the disk" => "збільште storage.retention.max_bytes або звільніть диск";
    RETENTION_STATE: "{limits}; {state}" => same;
    RETENTION_UNSYNCED_FIX: "enable systemd-timesyncd, or chrony with its command port on (age deletion needs a proof of sync)"
        => "увімкніть systemd-timesyncd або chrony з увімкненим командним портом (видалення за віком потребує доказу синхронізації)";
    RETENTION_NO_AGE: "no age limit" => "без обмеження за віком";
    RETENTION_WAIT_UNSYNCED: "age deletion waits: clock not in sync since {since} ({n} old days kept)"
        => "видалення за віком чекає: годинник не синхронізований з {since} (збережено старих днів: {n})";
    RETENTION_HOLD: "age deletion waits after a clock step until {until} ({n} old days kept)"
        => "видалення за віком чекає після стрибка годинника до {until} (збережено старих днів: {n})";
    RETENTION_AHEAD: "clock moved {days} days ahead of the newest data at {at} (age deletion runs slowly)"
        => "годинник пішов на {days} дн. уперед від найновіших даних о {at} (видалення за віком іде повільно)";
    RETENTION_SUSPECT: "age deletion runs slowly while the clock is newly synced ({n} old days left)"
        => "видалення за віком іде повільно, бо годинник щойно синхронізовано (лишилося старих днів: {n})";
    RETENTION_RUNS: "age deletion runs ({n} old days left)" => "видалення за віком працює (лишилося старих днів: {n})";

    EVIDENCE_NAME: "evidence level" => "рівень доказів";
    EVIDENCE_SHORT_NAME: "evidence" => "докази";
    EVIDENCE_DROPIN: "journal group present, level basic" => "група журналу є, рівень basic";
    EVIDENCE_DROPIN_FIX: "sudo linkwatch level basic" => same;
    EVIDENCE_IN_SERVICE: "{level}: this run records the level in force in its events" => "{level}: цей замір записує чинний рівень у свої події";
    EVIDENCE_NOT_RUNNING: "{level}: not known, linkwatch is not running" => "{level}: невідомо, linkwatch не працює";
    EVIDENCE_NOT_RECORDED: "{level}: not recorded yet by the running session" => "{level}: поточний сеанс ще не записав його";
    EVIDENCE_NOT_RESTARTED: "diagnose: set, not met (linkwatch not restarted)" => "diagnose: задано, не виконано (linkwatch не перезапущено)";
    EVIDENCE_RESTART_FIX: "restart the service: {line}" => "перезапустіть службу: {line}";
    EVIDENCE_NO_JOURNAL: "diagnose: set, not met (journal not readable)" => "diagnose: задано, не виконано (журнал не читається)";
    EVIDENCE_JOURNAL_FIX: "sudo linkwatch level diagnose, then restart" => "sudo linkwatch level diagnose, потім перезапустіть службу";
    EVIDENCE_DEEP: "deep{until}" => same;
    EVIDENCE_UNTIL: " until {at}" => " до {at}";
    EVIDENCE_DEEP_NO_JOURNAL: "deep{until}; {no_journal}" => same;
    EVIDENCE_DIAGNOSE: "diagnose (journal)" => "diagnose (журнал)";
    EVIDENCE_BASIC: "basic" => same;

    TOKEN_NAME: "web token" => "веб-токен";
    TOKEN_GOOD: "from {path}" => "з {path}";
    TOKEN_NO_ACCESS_FIX: "run the check with sudo, or as the service user: sudo -u linkwatch linkwatch check"
        => "запустіть перевірку через sudo або від користувача служби: sudo -u linkwatch linkwatch check";
    TOKEN_BAD: "{why}; the UI shows only the sign-in page, the measurement runs" => "{why}; веб-інтерфейс показує лише сторінку входу, вимірювання триває";
    TOKEN_BAD_FIX: "write a new file: sudo linkwatch web token --new (every device signs in again)"
        => "запишіть новий файл: sudo linkwatch web token --new (усі пристрої входять знову)";

    GUESTS_NAME: "web devices" => "веб-пристрої";
    GUESTS_GOOD: "{full} with full access, {views} view-only" => "з повним доступом: {full}, лише для перегляду: {views}";
    GUESTS_BAD: "{why}; no browser is signed in, the owner token still works on this host" => "{why}; жоден браузер не має доступу, токен власника діє на цьому пристрої";
    GUESTS_BAD_FIX: "write an empty list, then sign in again: sudo linkwatch web revoke --all" => "запишіть порожній список, а потім увійдіть знову: sudo linkwatch web revoke --all";
    GUESTS_NO_ACCESS_FIX: "run the check with sudo: sudo linkwatch check" => "запустіть перевірку через sudo: sudo linkwatch check";

    HOME_NAME: "home mode" => "домашній режим";
    HOME_ON: "on" => "увімкнено";
    HOME_EVERYONE: "on, and every device on the home network has full access without a sign-in; turn that off: sudo linkwatch web home everyone off"
        => "увімкнено, і кожен пристрій у домашній мережі має повний доступ без входу; вимкнути це: sudo linkwatch web home everyone off";
    HOME_NO_TOKEN: "set up, but home mode needs a web token: a running service keeps its last good token, and after its next start home mode is off"
        => "налаштовано, але домашньому режиму потрібен веб-токен: запущена служба тримає останній справний токен, а після наступного запуску домашній режим не діятиме";
    HOME_NO_TOKEN_FIX: "make a token: sudo linkwatch web token --new" => "створіть токен: sudo linkwatch web token --new";
    HOME_BAD: "{why}; home mode is off, sign-ins keep their end date" => "{why}; домашній режим вимкнено, входи діють до своєї дати";
    HOME_BAD_FIX: "delete web-home.toml in the data directory, then set home mode up again: sudo linkwatch web home on"
        => "видаліть web-home.toml у каталозі даних, а потім налаштуйте домашній режим знову: sudo linkwatch web home on";
}
