// Neighbour networks table, Wi-Fi link cards and the scan loader.
// Path topology: topology.ts; channel spectrum: spectrum.ts; masked MAC buttons: mac.ts.
import { fetchScan } from "./client.js";
import { byId, el, patch } from "./dom.js";
import { band, classifyBss, fmtDur, freqToChannel, gatewayText, linkLoad, missingNow, onLinkFreq, sigPct, stateLabel } from "./format.js";
import { maskedMac } from "./mac.js";
import { renderSite } from "./site.js";
import { bssidCell, renderSpectrum } from "./spectrum.js";
import { state } from "./state.js";
import { t } from "./i18n.js";
import { tip } from "./tips.js";
import { busyTone, sigTone } from "./status.js";
import { kv } from "./ui.js";
/** "in the last scan", or the age of the last sighting of a network that the last scan lacks. */
const seenText = (c) => missingNow(c) ? t("wifi.seen_ago", { age: fmtDur(c.sight?.age_s) }) : t("wifi.seen_now");
const groupOrder = (m) => (m.group === "ours" ? 0 : m.group === "interfering" ? 1 : 2);
export function renderScan() {
    const box = byId("scan");
    const sumBox = byId("scan-summary");
    const ifaces = Object.keys(state.scan);
    if (!ifaces.length) {
        sumBox.replaceChildren();
        byId("scan-spectrum").replaceChildren();
        box.replaceChildren(el("div", { class: "empty", text: t("wifi.no_scan") }));
        return;
    }
    let totalBss = 0, missing = 0, routerBss = 0, coCh = 0, adjCh = 0, sameSsidOther = 0;
    const allForSpec = [];
    const chunks = [];
    for (const iface of ifaces) {
        const s = state.scan[iface];
        if (!s)
            continue;
        const rep = s.report;
        const oursCh = s.our_channel ?? freqToChannel(s.our_freq_mhz);
        const classified = rep.bss.map((b, i) => ({ b, meta: classifyBss(b, s), sight: s.sightings[i] }));
        totalBss += classified.length;
        for (const c of classified) {
            // A network that the last scan lacks is not counted as here now.
            if (missingNow(c)) {
                missing += 1;
                continue;
            }
            const id = c.meta.id;
            if (id === "connected" || id === "same_router_band" || id === "same_router_vap")
                routerBss += 1;
            else if (id === "same_ssid_other")
                sameSsidOther += 1;
            else if (id === "co_channel")
                coCh += 1;
            else if (id === "adjacent")
                adjCh += 1;
        }
        const filtered = classified.filter(({ meta }) => {
            if (state.scanFilter === "ours")
                return meta.group === "ours";
            if (state.scanFilter === "interfering")
                return meta.group === "interfering";
            if (state.scanFilter === "2.4")
                return meta.bBand === "2.4 GHz";
            if (state.scanFilter === "5")
                return meta.bBand === "5 GHz";
            return true;
        });
        allForSpec.push(...filtered);
        filtered.sort((a, b) => {
            const ga = groupOrder(a.meta);
            const gb = groupOrder(b.meta);
            if (ga !== gb)
                return ga - gb;
            if (a.meta.rank !== b.meta.rank && ga === 0)
                return a.meta.rank - b.meta.rank;
            return (b.b.signal_dbm ?? -200) - (a.b.signal_dbm ?? -200);
        });
        const otherSameCh = classified.filter((c) => oursCh && c.meta.ch === oursCh && c.meta.id !== "connected" && !missingNow(c)).length;
        chunks.push(el("div", { class: "scan-head" }, iface + (s.our_ssid ? " (" + s.our_ssid + ")" : "") +
            " · " + t("wifi.showing", { a: filtered.length, b: classified.length }) +
            (oursCh ? " · " + t("wifi.our_ch", { ch: oursCh, n: otherSameCh }) : "") +
            " · " + t(rep.fresh ? "wifi.active_scan" : "wifi.cached_scan")));
        const securityCell = (b) => {
            const sec = b.security;
            const cls = sec === "Open" || sec === "WEP" ? "bad"
                : sec === "WPA" || sec === "WPA2-TKIP" ? "warn"
                    : sec && sec.includes("WPA3") ? "ok"
                        : "neutral";
            const children = [
                sec ? el("span", { class: "pill small " + cls, text: sec }) : "–",
            ];
            if (b.wps)
                children.push(" ", el("span", { class: "sec-wps", text: "WPS" }));
            return el("td", { title: b.pmf ? "PMF: " + b.pmf : null }, ...children);
        };
        const rows = filtered.map((c) => {
            const { b, meta } = c;
            const sig = b.signal_dbm;
            return el("tr", { class: [meta.rowCls, missingNow(c) ? "muted" : ""].filter(Boolean).join(" ") || null }, el("td", { text: b.ssid || t("wifi.hidden") }), el("td", null, el("span", { class: "pill small " + meta.cls, text: meta.label })), el("td", { class: "num", text: meta.ch ?? "?" }), el("td", { class: "num", text: b.width_mhz ? b.width_mhz + " MHz" : "–" }), el("td", { text: meta.bBand || "–" }), securityCell(b), el("td", { class: "num" }, sig !== undefined
                ? el("span", { class: "sig-cell" }, el("progress", { class: "sig-prog", max: 100, value: sigPct(sig) }), el("span", { text: Math.round(sig) + " dBm" }))
                : "–"), el("td", { class: "mono small" }, bssidCell(b.bssid)), el("td", { class: "small", text: seenText(c) }));
        });
        if (!rows.length)
            rows.push(el("tr", null, el("td", { colspan: 9, class: "empty", text: t("wifi.empty") })));
        chunks.push(el("div", { class: "scroll" }, el("table", null, el("thead", null, el("tr", null, el("th", { text: t("wifi.th_ssid") }), el("th", { text: t("wifi.th_role") }), el("th", { class: "num", text: t("wifi.th_ch") }), el("th", { class: "num", text: t("wifi.th_width") }), el("th", { text: t("wifi.th_band") }), el("th", null, t("wifi.th_sec") + " ", tip("wifi_sec")), el("th", { class: "num", text: t("wifi.th_sig") }), el("th", { text: t("wifi.th_bssid") }), el("th", { text: t("wifi.th_seen") }))), el("tbody", null, ...rows))));
    }
    const chips = [
        el("span", { class: "host-chip", text: t("wifi.chip_seen", { n: totalBss }) }),
        el("span", { class: "host-chip ok", text: t("wifi.chip_router", { n: routerBss }) }),
    ];
    if (sameSsidOther)
        chips.push(el("span", { class: "host-chip warn", text: t("wifi.chip_same_ssid", { n: sameSsidOther }) }));
    chips.push(el("span", { class: "host-chip " + (coCh ? "bad" : "ok"), text: t("wifi.chip_cochannel", { n: coCh }) }));
    if (adjCh)
        chips.push(el("span", { class: "host-chip warn", text: t("wifi.chip_adjacent", { n: adjCh }) }));
    if (missing)
        chips.push(el("span", { class: "host-chip", text: t("wifi.chip_gone", { n: missing }) }));
    sumBox.replaceChildren(...chips);
    renderSpectrum(allForSpec);
    patch(box, ...chunks);
}
/** The access point of the link in the last scan. A guest has no BSSID: the scan flag names it, and
 * after a roam the flag is on the old one until the next scan, so it must be on the link frequency. */
function ownBss(scan, w) {
    const own = w.bssid?.toLowerCase();
    return scan?.report.bss.find((b, i) => scan.sightings[i]?.in_last !== false && (own ? b.bssid.toLowerCase() === own : b.associated === true && onLinkFreq(b.freq_mhz, w)));
}
/** The announced utilisation (255 is 100 %) in percent; a value above 0 never reads as 0. */
function utilPct(util255) {
    const p = Math.round(util255 * 100 / 255);
    return p === 0 && util255 > 0 ? "<1" : String(p);
}
/** The share of the channel time that is busy, with its receive and transmit parts. A part that the
 * driver does not count is left out. */
function busyText(cl) {
    const parts = [];
    if (typeof cl.rx_pct === "number")
        parts.push("rx " + cl.rx_pct.toFixed(1) + "%");
    if (typeof cl.tx_pct === "number")
        parts.push("tx " + cl.tx_pct.toFixed(1) + "%");
    return cl.busy_pct.toFixed(1) + "%" + (parts.length ? " (" + parts.join(" · ") + ")" : "");
}
/** The noise floor and the airtime that our adapter measures, and the load that the access point
 * announces. A value that nobody gave is never shown as 0. */
function airRows(dl, cl, own) {
    if (cl) {
        kv(dl, t("wifi.noise"), cl.noise_dbm !== undefined ? cl.noise_dbm + " dBm" : t("wifi.noise_none"));
        kv(dl, t("now.busy"), busyText(cl), busyTone(cl.busy_pct) === "bad" ? "err" : undefined, "channel_busy");
    }
    const said = [];
    if (own?.bss_load_stations !== undefined)
        said.push(t("wifi.ap_clients", { n: own.bss_load_stations }));
    if (own?.bss_load_util_255 !== undefined)
        said.push(t("wifi.ap_busy", { p: utilPct(own.bss_load_util_255) }));
    if (said.length)
        kv(dl, t("wifi.ap_load"), said.join(" · "));
}
export function renderWifiLink() {
    const box = byId("wifi-link");
    const s = state.status;
    if (!s) {
        box.replaceChildren();
        return;
    }
    const wifiIfaces = Object.entries(s.ifaces).filter(([, st]) => st.role === "wifi" || (st.wifi !== null && st.wifi !== undefined));
    if (!wifiIfaces.length) {
        box.replaceChildren(el("div", { class: "empty small", text: t("wifi.no_ifaces") }));
        return;
    }
    const cards = wifiIfaces.map(([name, st]) => {
        const [lbl, tone] = stateLabel(st.state ?? st.last?.state);
        const w = st.wifi;
        const dl = el("dl", { class: "kv" });
        if (!w) {
            kv(dl, t("wifi.k_status"), t("wifi.waiting_station"));
        }
        else if (!w.connected) {
            kv(dl, t("wifi.k_assoc"), t("now.not_assoc"), "err");
        }
        else {
            if (w.ssid)
                kv(dl, "SSID", w.ssid);
            if (w.bssid)
                dl.append(el("dt", { text: "BSSID" }), el("dd", null, maskedMac(w.bssid)));
            const chParts = [w.channel ?? "?"];
            if (w.width_mhz)
                chParts.push(w.width_mhz + " MHz");
            if (w.freq_mhz)
                chParts.push(band(w.freq_mhz) + " (" + w.freq_mhz + " MHz)");
            kv(dl, t("now.channel"), chParts.join(" · "));
            const sig = w.signal_avg_dbm ?? w.signal_dbm;
            if (sig !== undefined) {
                const sigText = sig + " dBm" + (w.signal_dbm !== undefined && w.signal_avg_dbm !== undefined && w.signal_dbm !== w.signal_avg_dbm ? " (" + t("wifi.inst", { v: w.signal_dbm }) + ")" : "");
                dl.append(el("dt", { class: "tip-dt" }, t("now.signal"), tip("signal")), el("dd", { class: sigTone(sig) === "bad" ? "err" : "" }, el("span", { class: "sig-cell" }, el("progress", { class: "sig-prog", max: 100, value: sigPct(sig) }), el("span", { text: sigText }))));
            }
            airRows(dl, linkLoad(st.channel_load, w), ownBss(state.scan[name], w));
            if (w.tx_bitrate_mbps !== undefined || w.rx_bitrate_mbps !== undefined) {
                kv(dl, t("now.bitrate"), (w.tx_bitrate_mbps !== undefined ? Math.round(w.tx_bitrate_mbps) : "–") + " / " + (w.rx_bitrate_mbps !== undefined ? Math.round(w.rx_bitrate_mbps) : "–") + " Mbit/s");
            }
            if (w.tx_retries !== undefined || w.tx_failed !== undefined) {
                kv(dl, t("now.retries"), String(w.tx_retries ?? 0) + (w.tx_failed ? " (" + t("now.failed_n", { n: w.tx_failed }) + ")" : ""), undefined, "tx_retries");
            }
            if (w.beacon_loss !== undefined && w.beacon_loss > 0) {
                kv(dl, t("wifi.beacon_loss"), String(w.beacon_loss), "warn");
            }
            if (w.connected_s !== undefined)
                kv(dl, t("wifi.connected_for"), fmtDur(w.connected_s));
            if (w.power_save === true)
                kv(dl, t("now.power_save"), t("now.ps_on"), "err", "power_save");
            else if (w.power_save === false)
                kv(dl, t("now.power_save"), t("now.off"), "ok", "power_save");
        }
        const gw = gatewayText(st.last?.link?.gateway);
        if (gw)
            kv(dl, t("wifi.gateway"), gw);
        return el("article", { class: "wifi-card" }, el("div", { class: "path-head" }, el("span", { class: "path-name" }, el("span", { class: "name", text: name })), el("span", { class: "pill small " + tone, text: lbl })), dl);
    });
    patch(box, ...cards);
}
export async function loadScan() {
    const r = await fetchScan();
    if (r) {
        state.scan = r.scan;
        renderScan();
        renderWifiLink();
        if (state.site)
            renderSite();
    }
}
