// Network path topology on the Now view: this device, one tag per interface, router,
// provider and internet, each coloured by its state.
import { byId, el, patch } from "./dom.js";
import { band, fmtDur, ms } from "./format.js";
import { t } from "./i18n.js";
import { state } from "./state.js";
function routerRateText(r) {
    if (!r)
        return "";
    if (typeof r.wan_rx_mbps === "number" || typeof r.wan_tx_mbps === "number") {
        return (r.wan_rx_mbps ?? 0).toFixed(1) + "↓ / " + (r.wan_tx_mbps ?? 0).toFixed(1) + "↑ Mbit/s";
    }
    if (typeof r.wan_rx_pps === "number" || typeof r.wan_tx_pps === "number") {
        return Math.round(r.wan_rx_pps ?? 0) + "↓ / " + Math.round(r.wan_tx_pps ?? 0) + "↑ pps";
    }
    if (r.link_down_mbps)
        return "WAN " + Math.round(r.link_down_mbps) + " Mbit/s";
    return "";
}
function linkTone(st, gw) {
    if (!st || st === "unknown")
        return "neutral";
    if (st === "link_down" || st === "no_ip" || st === "lan_down")
        return "bad";
    if (st === "degraded")
        return "warn";
    if (gw && !gw.ok)
        return "warn";
    return "ok";
}
/** Best state of one hop over all interfaces that have a link. */
function aggHopStatus(ifaces, pick) {
    let anyOk = false, anyFail = false, bestRtt = null;
    for (const i of ifaces) {
        const l = i.last;
        if (!l || !l.link.carrier)
            continue;
        const h = pick(l);
        if (!h)
            continue;
        if (h.ok) {
            anyOk = true;
            if (typeof h.rtt_ms === "number" && (bestRtt === null || h.rtt_ms < bestRtt))
                bestRtt = h.rtt_ms;
        }
        else if (h.failed) {
            anyFail = true;
        }
    }
    const cls = anyOk ? (anyFail ? "warn" : "ok") : anyFail ? "bad" : "neutral";
    return { cls, rtt: bestRtt };
}
function hopBox(tone, name, sub, extra) {
    return el("div", { class: "hop-box " + tone, role: "listitem" }, el("span", { class: "hop-name" }, el("span", { class: "dot " + tone }), name), sub ? el("span", { class: "hop-sub", text: sub }) : null, extra ?? null);
}
function edge(tone) {
    return el("span", { class: "edge " + tone, "aria-hidden": "true" });
}
/** This device → one tag per interface → router → provider → internet, as wrapping HTML. */
export function renderTopology() {
    const box = byId("topo");
    const s = state.status;
    if (!s)
        return;
    const names = Object.keys(s.ifaces);
    const rtr = s.router;
    const lan = s.lan;
    const meta = [];
    if (rtr) {
        for (const part of [rtr.model, rtr.wan_status, rtr.uptime_s !== undefined ? t("now.uptime", { d: fmtDur(rtr.uptime_s) }) : null, routerRateText(rtr)]) {
            if (part)
                meta.push(part);
        }
    }
    if (lan)
        meta.push(t("now.lan_devices", { n: lan.arp_alive, seen: lan.unique_seen }));
    byId("topo-router-meta").textContent = meta.join(" · ");
    if (!names.length) {
        box.replaceChildren(el("div", { class: "empty", text: t("now.waiting_samples") }));
        return;
    }
    const ifObjs = names.flatMap((n) => s.ifaces[n] ?? []);
    const h = s.host;
    const psOn = Object.values(h?.wifi_power_save ?? {}).some(Boolean);
    const hostTone = h?.throttled ? "bad" : psOn ? "warn" : "info";
    const hostSub = h
        ? [h.cpu_pct !== undefined ? "CPU " + Math.round(h.cpu_pct) + "%" : null, h.temp_c !== undefined ? Math.round(h.temp_c) + "°C" : null]
            .filter(Boolean).join(" · ")
        : null;
    // Interfaces: one tag per path, worst tone colours the edge into the router.
    const order = ["neutral", "ok", "info", "warn", "bad"];
    const tones = [];
    const tags = names.map((name) => {
        const il = s.ifaces[name];
        const last = il?.last ?? {};
        const st = il?.state ?? last.state;
        const tone = linkTone(st, last.gw);
        tones.push(tone);
        let txt = name;
        if (st === "link_down")
            txt += " · " + t("pstate.link_down");
        else if (st === "no_ip")
            txt += " · " + t("pstate.no_ip");
        else if (last.gw && !last.gw.ok)
            txt += " · " + t("now.router_timeout");
        else if (last.gw?.ok)
            txt += " · " + ms(last.gw.rtt_ms);
        const w = il?.wifi;
        if (w?.connected) {
            const sig = w.signal_avg_dbm ?? w.signal_dbm;
            txt += " · " + [w.freq_mhz ? band(w.freq_mhz) : "", sig !== undefined ? sig + " dBm" : ""].filter(Boolean).join(" ");
        }
        return el("span", { class: "link-tag " + tone }, el("span", { class: "dot " + tone }), txt);
    });
    const worst = tones.reduce((w, x) => (order.indexOf(x) > order.indexOf(w) ? x : w), "ok");
    const isp = aggHopStatus(ifObjs, (l) => (l.isp ? { ok: l.isp.ok, failed: !l.isp.ok, rtt_ms: l.isp.rtt_ms } : null));
    const net = aggHopStatus(ifObjs, (l) => (l.net.of ? { ok: l.net.ok > 0, failed: l.net.ok === 0, rtt_ms: l.net.rtt_ms } : null));
    const dns = aggHopStatus(ifObjs, (l) => (l.dns ? { ok: l.dns.ok, failed: !l.dns.ok, rtt_ms: l.dns.rtt_ms } : null));
    const gwIp = ifObjs.find((il) => il.last?.link.gateway)?.last?.link.gateway ?? null;
    // In the stall view the router layer is not confirmed (task 0364): no red router from it.
    const rtrBad = (s.verdict === "router_problem" && !s.host_stalled) || Boolean(rtr?.wan_status && rtr.wan_status.toLowerCase() !== "connected");
    const rtrTone = rtrBad ? "bad" : worst === "bad" && names.length === 1 ? "warn" : "ok";
    const netTone = net.cls === "ok" && dns.cls === "bad" ? "warn" : net.cls;
    const netSub = [net.rtt !== null ? ms(net.rtt) : null, dns.cls === "bad" ? t("now.dns_fail_short") : null].filter(Boolean).join(" · ");
    patch(box, el("div", { class: "hop" }, hopBox(hostTone, s.session?.host || t("now.this_device"), hostSub || null), edge(worst)), el("div", { class: "hop" }, el("div", { class: "hop-links", role: "listitem" }, ...tags), edge(worst)), el("div", { class: "hop" }, hopBox(rtrTone, t("now.router"), gwIp), edge(isp.cls)), el("div", { class: "hop" }, hopBox(isp.cls, t("now.provider"), s.isp_hop ? (isp.rtt !== null ? ms(isp.rtt) : s.isp_hop) : t("now.discovering")), edge(netTone)), el("div", { class: "hop" }, hopBox(netTone, t("now.internet"), netSub || null)));
}
