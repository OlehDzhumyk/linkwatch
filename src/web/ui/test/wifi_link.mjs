// Task 0557: the Wi-Fi link card shows the load that our own access point announces, and says that
// the adapter gives no noise floor. An absent value is not shown as 0. Task 0561: a survey of another
// channel than the one of the link (before or after a roam) is not shown. Task 0562: the path card of
// the Now view follows the same rule, and a guest gets the announced load of the link channel only.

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
const NO_NOISE = { en: "not reported by the adapter", uk: "адаптер його не повідомив" };
const NOISE = { en: "Noise floor", uk: "Рівень шуму" };
const BUSY = { en: "Channel busy", uk: "Зайнятість каналу" };
const same = (text) => ({ en: text, uk: text });
const said = (n, p) => ({ en: `clients: ${n} · channel load it announces: ${p}%`, uk: `клієнтів: ${n} · завантаження каналу за її даними: ${p}%` });
const LOAD_24 = { ...LOAD, freq_mhz: 2437, busy_pct: 60, noise_dbm: -88 };

/** [case, BSSID of the link, networks, sightings, channel load, texts shown, texts not shown,
 * frequency of the link (5180 when left out, null: the link has none)]. */
const CASES = [
  ["our access point announces its load", OWN, [bss(NEAR, [40, 255]), bss(OWN.toUpperCase(), [12, 51])], [HERE, HERE], LOAD, [AP, said(12, 20), NO_NOISE], []],
  ["zero is a value", OWN, [bss(OWN, [0, 0])], [HERE], LOAD, [said(0, 0)], []],
  ["the largest utilisation", OWN, [bss(OWN, [1, 255])], [HERE], LOAD, [said(1, 100)], []],
  ["the smallest utilisation is not 0", OWN, [bss(OWN, [1, 1])], [HERE], LOAD, [said(1, "<1")], [said(1, 0)]],
  ["only a neighbour announces", OWN, [bss(NEAR, [40, 255]), bss(OWN, null)], [HERE, HERE], LOAD, [], [AP]],
  ["our access point is not in the last scan", OWN, [bss(OWN, [12, 51])], [GONE], LOAD, [], [AP]],
  ["after a roam the old access point is not ours", OWN, [bss(NEAR, [40, 255], { associated: true }), bss(OWN, [12, 51])], [HERE, HERE], LOAD, [said(12, 20)], [said(40, 100)]],
  ["a guest has no BSSID", undefined, [bss("", [40, 255]), bss("", [12, 51], { associated: true })], [HERE, HERE], LOAD, [said(12, 20)], []],
  ["a guest, the associated access point is of another frequency", undefined, [bss("", [40, 255], { associated: true })], [HERE], LOAD_24, [], [AP], 2437],
  ["a guest, two associated entries: the one of the link frequency", undefined, [bss("", [40, 255], { associated: true }), bss("", [12, 51], { associated: true, freq_mhz: 2437 })], [HERE, HERE], LOAD_24, [said(12, 20)], [said(40, 100)], 2437],
  ["a guest, a link with no frequency", undefined, [bss("", [12, 51], { associated: true })], [HERE], LOAD, [], [AP], null],
  ["no scan yet", OWN, null, [], LOAD, [NO_NOISE], [AP]],
  ["the driver gives a noise floor", OWN, null, [], { ...LOAD, noise_dbm: -92 }, [{ en: "-92 dBm", uk: "-92 dBm" }], [NO_NOISE]],
  ["no survey yet: nothing is said about noise", OWN, null, [], null, [], [NOISE, BUSY]],
  ["zero in a survey is a value", OWN, null, [], { ...LOAD, busy_pct: 0, noise_dbm: 0 }, [same("0 dBm"), same("0.0%")], [NO_NOISE]],
  // Task 0548: a counter that the driver does not give is not a measured 0 %.
  ["both shares are known", OWN, null, [], LOAD, [same("20.0% (rx 5.0% · tx 1.0%)")], []],
  ["measured zero shares", OWN, null, [], { ...LOAD, rx_pct: 0, tx_pct: 0 }, [same("20.0% (rx 0.0% · tx 0.0%)")], []],
  ["no receive share", OWN, null, [], { ...LOAD, rx_pct: undefined }, [same("20.0% (tx 1.0%)")], [same("rx ")]],
  ["no transmit share", OWN, null, [], { ...LOAD, tx_pct: null }, [same("20.0% (rx 5.0%)")], [same("tx ")]],
  ["no share", OWN, null, [], { ...LOAD, rx_pct: undefined, tx_pct: undefined }, [same("20.0%")], [same("rx "), same("tx "), same("20.0% (")]],
  // One run, in time order: 5 GHz, a roam to 2.4 GHz and back; one survey between has no noise.
  ["5 GHz with noise", OWN, null, [], { ...LOAD, noise_dbm: -92 }, [NOISE, same("-92 dBm"), BUSY, same("20.0%")], []],
  ["roam to 2.4 GHz, the survey is of 5 GHz", OWN, null, [], { ...LOAD, noise_dbm: -92 }, [], [NOISE, BUSY, same("-92 dBm"), same("20.0%")], 2437],
  ["the first survey of 2.4 GHz", OWN, null, [], LOAD_24, [same("-88 dBm"), same("60.0%")], [NO_NOISE], 2437],
  ["back to 5 GHz, the survey is of 2.4 GHz", OWN, null, [], LOAD_24, [], [NOISE, BUSY, same("-88 dBm")]],
  ["a survey of 5 GHz without noise", OWN, null, [], LOAD, [NOISE, NO_NOISE, same("20.0%")], [same("-92 dBm"), same("-88 dBm")]],
  ["the next survey of 5 GHz has noise again", OWN, null, [], { ...LOAD, noise_dbm: -91 }, [same("-91 dBm")], [NO_NOISE]],
  ["a link with no frequency: the survey cannot be matched", OWN, null, [], LOAD, [], [NOISE, BUSY], null],
];

const PCT_5 = "20.0 %";
const PCT_24 = "60.0 %";
const PATH_LINK = (freq, connected = true) => ({ iface: "wlo1", connected, ...(freq ? { freq_mhz: freq } : {}) });

/** The path card of the Now view, one run in time order. [case, station, channel load, busy value
 * shown (null: no busy row)]. */
const PATH_CASES = [
  ["the survey of the link channel", PATH_LINK(5180), LOAD, PCT_5],
  ["roam to 2.4 GHz, the survey is of 5 GHz", PATH_LINK(2437), LOAD, null],
  ["the first survey of 2.4 GHz", PATH_LINK(2437), LOAD_24, PCT_24],
  ["back to 5 GHz, the survey is of 2.4 GHz", PATH_LINK(5180), LOAD_24, null],
  ["zero in a survey is a value", PATH_LINK(5180), { ...LOAD, busy_pct: 0 }, "0.0 %"],
  ["a link with no frequency", PATH_LINK(null), LOAD, null],
  ["not associated", PATH_LINK(5180, false), LOAD, null],
  ["no station yet", null, LOAD, null],
  ["no survey yet", PATH_LINK(5180), null, null],
];

async function checkPathCard(ui, lang, fail) {
  for (const [what, wifi, load, pct] of PATH_CASES) {
    const st = { name: "wlo1", role: "wifi", state: "ok", last: null, wifi, channel_load: load };
    ui.state.status = liveStatus({ ifaces: { wlo1: st } });
    ui.cards.renderCards();
    const text = ui.dom.byId("ifaces").textContent;
    const said = text.includes(BUSY[lang]);
    if (said !== (pct !== null) || (pct !== null && !text.includes(pct))) fail(`path card, ${what} (${lang}): "${text}", expected busy ${pct}`);
  }
}

/** Runs the checks on the card in both languages; `fail(msg)` counts a failure. */
export async function checkWifiLink(ui, fail) {
  const wifi = await ui.dist("wifi");
  for (const lang of ["en", "uk"]) {
    ui.i18n.setLang(lang);
    await checkPathCard(ui, lang, fail);
    for (const [what, bssid, nets, sightings, load, shown, hidden, freq = 5180] of CASES) {
      const st = { name: "wlo1", role: "wifi", state: "ok", last: null, wifi: { iface: "wlo1", connected: true, bssid, ...(freq ? { freq_mhz: freq } : {}) }, channel_load: load };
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
