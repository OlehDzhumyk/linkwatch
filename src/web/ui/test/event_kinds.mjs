// Task 0437 item 3: the event list has a short line for the event kinds `rtnl` (kernel network
// messages) and `dhcp_lease`, in English and in Ukrainian, with no MAC (hash) and no address of the
// lease. A change code of a newer server shows as its code.
// Task 0487 item 1: the other 8 kinds that the server sends show words, never the kind code.
// Task 0487 r2 (f2): a retention line counts deleted days and deleted evidence bundles apart, and a
// pass with no deletion says the clock state, never "0 days".
// Task 0487 r3 (r2 f1, f2, f4): a row with `bundle: true` is a bundle under any rule (`budget` and
// `free_space` delete both); the `ahead` words only in clock `stable` and `suspect`, as `hold`
// waits; `suspect` says "newly synced". Review b11 r3 f2: a `bundle_*` row without the mark (an
// event of a dev build) is a bundle too. Review 0437 r2 f1: the UK "lease seen" words are not in
// the "not seen" line.

/** An event envelope of `kind` with the fields `over`. */
function event(kind, over) {
  return { v: 1, run: "r1", seq: 1, ts: new Date().toISOString(), type: "event", kind, ...over };
}

const HASH = "9f3ac0de11";
const PUBLIC = "198.51.100.7"; // documentation range: a stand-in for a public address of a lease

/** Deleted day entries of a retention pass, one per rule. */
const gone = (...rules) => rules.map((rule) => ({ session: "s1", day: "2026-11-01", rule, bytes: 1 }));
/** Deleted bundle entries of a retention pass, one per rule. */
const goneBundles = (...rules) => gone(...rules).map((d) => ({ ...d, bundle: true }));

/** [case, event, EN words, UK words, words the line must lack (EN, UK)]. Every line must lack the
 * hash, the address and the kind code. */
const CASES = [
  ["link down", event("rtnl", { change: "link_down", iface: "wlo1" }), ["wlo1", "link down"], ["wlo1", "з'єднання зникло"]],
  ["gateway reachable, MAC hash", event("rtnl", { change: "gateway_reachable", iface: "eth0", family: "ipv4", gateway_mac_hash: HASH }),
    ["eth0", "gateway reachable", "IPv4"], ["eth0", "шлюз відповідає", "IPv4"]],
  ["lost messages, no interface", event("rtnl", { change: "gap", lost: 12 }), ["Kernel", "12"], ["ядра", "12"]],
  ["listener not seen, no interface", event("rtnl", { change: "not_seen" }), ["Kernel", "not available"], ["ядра", "недоступні"]],
  ["a change of a newer server", event("rtnl", { change: "a_newer_change", iface: "wlo1" }), ["wlo1", "a_newer_change"], ["wlo1", "a_newer_change"]],
  ["lease seen", event("dhcp_lease", { iface: "wlo1", lease: { source: "networkd", server: { role: "public", addr: PUBLIC }, lease_s: 3600 } }),
    ["wlo1", "DHCP lease seen"], ["wlo1", "DHCP-оренду видно"], [["not seen"], ["не видно"]]],
  ["lease changed", event("dhcp_lease", { iface: "wlo1", lease: { source: "dhclient", dns: [{ role: "public", addr: PUBLIC }] }, changed: ["server", "dns"],
    prev_server: { role: "public", addr: PUBLIC } }), ["wlo1", "DHCP lease changed", "DHCP server", "DNS servers"], ["wlo1", "змінилася", "DHCP-сервер", "DNS-сервери"]],
  ["lease not seen", event("dhcp_lease", { iface: "eth0", not_seen: "no_permission" }), ["eth0", "not seen", "no permission"], ["eth0", "не видно", "немає дозволу"]],
  ["usb device removed", event("uevent", { action: "remove", subsystem: "usb", driver: "rtl8xxxu" }), ["Device event", "removed"], ["Подія пристрою", "вилучено"],
    [[], ["прибрано"]]],
  ["interface added", event("uevent", { action: "add", subsystem: "net", iface: "wlo1" }), ["wlo1", "added"], ["wlo1", "додано"]],
  ["another network", event("network_change", { iface: "eth0", step: "gateway_mac" }), ["eth0", "another network"], ["eth0", "іншої мережі"]],
  ["days deleted", event("retention", { clock: "stable", age_backlog_days: 0, deleted: gone("age", "budget", "free_space") }),
    ["Old data deleted: 3 days"], ["Видалено старі дані: 3 дн."], [["bundle"], ["набор", "днів:"]]],
  ["one day deleted", event("retention", { clock: "stable", age_backlog_days: 0, deleted: gone("age") }),
    ["Old data deleted: 1 day"], ["Видалено старі дані: 1 дн."], [["1 days", "bundle"], ["набор"]]],
  ["3 bundles deleted", event("retention", { clock: "stable", age_backlog_days: 0, deleted: goneBundles("bundle_age", "bundle_share", "bundle_age") }),
    ["Old evidence bundles deleted: 3"], ["Видалено старі набори доказів: 3"], [["day"], ["дн."]]],
  ["3 bundles of a dev build without the mark", event("retention", { clock: "stable", age_backlog_days: 0, deleted: gone("bundle_age", "bundle_share", "bundle_age") }),
    ["Old evidence bundles deleted: 3"], ["Видалено старі набори доказів: 3"], [["day"], ["дн."]]],
  ["days and bundles", event("retention", { clock: "stable", age_backlog_days: 0, deleted: [...gone("age", "age"), ...goneBundles("bundle_share")] }),
    ["Old data deleted: 2 days", "Old evidence bundles deleted: 1"], ["Видалено старі дані: 2 дн.", "Видалено старі набори доказів: 1"], [["3 days"], ["3 дн."]]],
  ["3 bundles under free_space", event("retention", { clock: "stable", age_backlog_days: 0, deleted: goneBundles("free_space", "free_space", "free_space") }),
    ["Old evidence bundles deleted: 3"], ["Видалено старі набори доказів: 3"], [["day"], ["дн."]]],
  ["2 days + 4 bundles under budget", event("retention", { clock: "unsynced", age_backlog_days: 0,
    deleted: [...gone("budget", "budget"), ...goneBundles("budget", "budget", "budget", "budget")] }),
    ["Old data deleted: 2 days", "Old evidence bundles deleted: 4"], ["Видалено старі дані: 2 дн.", "Видалено старі набори доказів: 4"], [["6 days"], ["6 дн."]]],
  ["clock hold only", event("retention", { clock: "hold", until: "2026-12-11T00:00:00Z", age_backlog_days: 0 }),
    ["Data cleanup", "clock step"], ["Очищення даних", "стрибка годинника"], [["deleted:", ": 0 day"], ["Видалено", "дн.", "днів"]]],
  ["clock ahead only", event("retention", { clock: "stable", ahead_days: 40, age_backlog_days: 4 }),
    ["Data cleanup", "40 days ahead"], ["Очищення даних", "випередив", "40 дн."], [["deleted:", ": 0 day"], ["Видалено", "днів"]]],
  ["clock hold after a step ahead", event("retention", { clock: "hold", until: "2026-12-11T00:00:00Z", ahead_days: 40, age_backlog_days: 4 }),
    ["Data cleanup", "waits after a clock step"], ["Очищення даних", "чекає після стрибка годинника"], [["runs slowly", "deleted:"], ["повільно", "Видалено"]]],
  ["clock newly synced", event("retention", { clock: "suspect", age_backlog_days: 2 }),
    ["Data cleanup", "newly synced"], ["Очищення даних", "щойно синхронізовано"], [[], ["новий"]]],
  ["clock stable, nothing deleted", event("retention", { clock: "stable", age_backlog_days: 0, deleted: [] }),
    ["Data cleanup", "clock stable"], ["Очищення даних", "годинник стабільний"], [["deleted:", ": 0 day"], ["Видалено", "днів"]]],
  ["journal fact", event("log_fact", { template: "firmware_restart", iface: "wlo1", role: "wifi" }), ["wlo1", "journal", "firmware restart"], ["wlo1", "журнал", "перезапуск прошивки"]],
  ["readiness at start", event("readiness", { level: "no_go" }), ["Readiness check", "NO-GO"], ["готовності", "NO-GO"]],
  ["evidence level", event("evidence_level", { level: "deep", configured: "basic", why: "runtime_set", not_met: [] }), ["Evidence level", "deep"], ["Рівень доказів", "deep"]],
  ["route trace of deep", event("path_trace", { iface: "wlo1", hops: [] }), ["Route trace"], ["Трасування маршруту"]],
  ["path MTU probe of deep", event("pmtu", { iface: "wlo1", sizes: [] }), ["Path MTU"], ["MTU шляху"]],
];

/** Runs the checks of the event lines of `rtnl` and `dhcp_lease`. */
export async function checkEventKinds(ui, fail) {
  const { dom, state, i18n } = ui;
  const events = await ui.dist("events");
  for (const lang of ["en", "uk"]) {
    i18n.setLang(lang);
    for (const [what, env, en, uk, lacks = [[], []]] of CASES) {
      state.events = [env];
      state.alerts = [];
      state.evFilter = "all";
      events.renderEvents();
      const text = dom.byId("events").textContent;
      const name = `event line (${lang}, ${env.kind}: ${what})`;
      for (const w of lang === "en" ? en : uk) if (!text.includes(w)) fail(`${name}: "${text}" lacks "${w}"`);
      const bad = [HASH, PUBLIC, "undefined", env.kind, ...(lang === "en" ? lacks[0] : lacks[1])];
      for (const w of bad) if (text.includes(w)) fail(`${name}: "${text}" has "${w}"`);
      if (/[{}]/.test(text)) fail(`${name}: an unfilled placeholder in "${text}"`);
    }
  }
  i18n.setLang("en");
  state.events = [];
}
