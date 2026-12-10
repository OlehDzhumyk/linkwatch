// Task 0437 item 3: the event list has a short line for the event kinds `rtnl` (kernel network
// messages) and `dhcp_lease`, in English and in Ukrainian, with no MAC (hash) and no address of the
// lease. A change code of a newer server shows as its code.

/** An event envelope of `kind` with the fields `over`. */
function event(kind, over) {
  return { v: 1, run: "r1", seq: 1, ts: new Date().toISOString(), type: "event", kind, ...over };
}

const HASH = "9f3ac0de11";
const PUBLIC = "198.51.100.7"; // documentation range: a stand-in for a public address of a lease

/** [case, event, EN words, UK words]. Every line must lack the hash, the address and the kind code. */
const CASES = [
  ["link down", event("rtnl", { change: "link_down", iface: "wlo1" }), ["wlo1", "link down"], ["wlo1", "з'єднання зникло"]],
  ["gateway reachable, MAC hash", event("rtnl", { change: "gateway_reachable", iface: "eth0", family: "ipv4", gateway_mac_hash: HASH }),
    ["eth0", "gateway reachable", "IPv4"], ["eth0", "шлюз відповідає", "IPv4"]],
  ["lost messages, no interface", event("rtnl", { change: "gap", lost: 12 }), ["Kernel", "12"], ["ядра", "12"]],
  ["listener not seen, no interface", event("rtnl", { change: "not_seen" }), ["Kernel", "not available"], ["ядра", "недоступні"]],
  ["a change of a newer server", event("rtnl", { change: "a_newer_change", iface: "wlo1" }), ["wlo1", "a_newer_change"], ["wlo1", "a_newer_change"]],
  ["lease seen", event("dhcp_lease", { iface: "wlo1", lease: { source: "networkd", server: { role: "public", addr: PUBLIC }, lease_s: 3600 } }),
    ["wlo1", "DHCP lease seen"], ["wlo1", "DHCP-оренду"]],
  ["lease changed", event("dhcp_lease", { iface: "wlo1", lease: { source: "dhclient", dns: [{ role: "public", addr: PUBLIC }] }, changed: ["server", "dns"],
    prev_server: { role: "public", addr: PUBLIC } }), ["wlo1", "DHCP lease changed", "DHCP server", "DNS servers"], ["wlo1", "змінилася", "DHCP-сервер", "DNS-сервери"]],
  ["lease not seen", event("dhcp_lease", { iface: "eth0", not_seen: "no_permission" }), ["eth0", "not seen", "no permission"], ["eth0", "не видно", "немає дозволу"]],
];

/** Runs the checks of the event lines of `rtnl` and `dhcp_lease`. */
export async function checkEventKinds(ui, fail) {
  const { dom, state, i18n } = ui;
  const events = await ui.dist("events");
  for (const lang of ["en", "uk"]) {
    i18n.setLang(lang);
    for (const [what, env, en, uk] of CASES) {
      state.events = [env];
      state.alerts = [];
      state.evFilter = "all";
      events.renderEvents();
      const text = dom.byId("events").textContent;
      const name = `event line (${lang}, ${env.kind}: ${what})`;
      for (const w of lang === "en" ? en : uk) if (!text.includes(w)) fail(`${name}: "${text}" lacks "${w}"`);
      for (const w of [HASH, PUBLIC, "undefined", env.kind]) if (text.includes(w)) fail(`${name}: "${text}" has "${w}"`);
      if (/[{}]/.test(text)) fail(`${name}: an unfilled placeholder in "${text}"`);
    }
  }
  i18n.setLang("en");
  state.events = [];
}
