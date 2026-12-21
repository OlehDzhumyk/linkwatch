// Task 0557: the Wi-Fi link card shows the load that our own access point announces, and says that
// the adapter gives no noise floor. An absent value is not shown as 0.

// A cycle with views.mjs: `liveStatus` is a function declaration, bound before any check runs.
import { liveStatus } from "./views.mjs";

const OWN = "02:00:00:00:00:aa";
const NEAR = "02:00:00:00:00:bb";
const HERE = { age_s: 5, in_last: true };
const GONE = { age_s: 1200, in_last: false };
const LOAD = { iface: "wlo1", freq_mhz: 5180, busy_pct: 20, rx_pct: 5, tx_pct: 1, interval_ms: 1000 };

/** One network of a scan; `load` is `[stations, utilisation of 255]` or null. */
function bss(bssid, load, over = {}) {
  const values = load ? { bss_load_stations: load[0], bss_load_util_255: load[1] } : {};
  return { bssid, freq_mhz: 5180, channel: 36, ...values, ...over };
}

const AP = { en: "Access point reports", uk: "Дані точки доступу" };
const NO_NOISE = { en: "not available from this adapter", uk: "цей адаптер його не повідомляє" };
const said = (n, p) => ({ en: `clients: ${n} · channel busy: ${p}%`, uk: `клієнтів: ${n} · канал зайнятий на ${p}%` });

/** [case, BSSID of the link, networks, sightings, channel load, texts shown, texts not shown]. */
const CASES = [
  ["our access point announces its load", OWN, [bss(NEAR, [40, 255]), bss(OWN.toUpperCase(), [12, 51])], [HERE, HERE], LOAD, [AP, said(12, 20), NO_NOISE], []],
  ["zero is a value", OWN, [bss(OWN, [0, 0])], [HERE], LOAD, [said(0, 0)], []],
  ["the largest utilisation", OWN, [bss(OWN, [1, 255])], [HERE], LOAD, [said(1, 100)], []],
  ["only a neighbour announces", OWN, [bss(NEAR, [40, 255]), bss(OWN, null)], [HERE, HERE], LOAD, [], [AP]],
  ["our access point is not in the last scan", OWN, [bss(OWN, [12, 51])], [GONE], LOAD, [], [AP]],
  ["after a roam the old access point is not ours", OWN, [bss(NEAR, [40, 255], { associated: true }), bss(OWN, [12, 51])], [HERE, HERE], LOAD, [said(12, 20)], [said(40, 100)]],
  ["a guest has no BSSID", undefined, [bss("", [40, 255]), bss("", [12, 51], { associated: true })], [HERE, HERE], LOAD, [said(12, 20)], []],
  ["no scan yet", OWN, null, [], LOAD, [NO_NOISE], [AP]],
  ["the driver gives a noise floor", OWN, null, [], { ...LOAD, noise_dbm: -92 }, [{ en: "-92 dBm", uk: "-92 dBm" }], [NO_NOISE]],
  ["no survey yet: nothing is said about noise", OWN, null, [], null, [], [NO_NOISE]],
];

/** Runs the checks on the card in both languages; `fail(msg)` counts a failure. */
export async function checkWifiLink(ui, fail) {
  const wifi = await ui.dist("wifi");
  for (const lang of ["en", "uk"]) {
    ui.i18n.setLang(lang);
    for (const [what, bssid, nets, sightings, load, shown, hidden] of CASES) {
      const st = { name: "wlo1", role: "wifi", state: "ok", last: null, wifi: { iface: "wlo1", connected: true, bssid }, channel_load: load };
      ui.state.status = liveStatus({ ifaces: { wlo1: st } });
      ui.state.scan = nets ? { wlo1: { report: { iface: "wlo1", bss: nets, fresh: true }, sightings } } : {};
      wifi.renderWifiLink();
      const text = ui.dom.byId("wifi-link").textContent;
      for (const s of shown) if (!text.includes(s[lang])) fail(`Wi-Fi card, ${what} (${lang}): "${text}" lacks "${s[lang]}"`);
      for (const s of hidden) if (text.includes(s[lang])) fail(`Wi-Fi card, ${what} (${lang}): "${text}" has "${s[lang]}"`);
      if (/undefined|NaN/.test(text)) fail(`Wi-Fi card, ${what} (${lang}): "${text}"`);
    }
  }
  ui.i18n.setLang("en");
  ui.state.status = null;
  ui.state.scan = {};
}
