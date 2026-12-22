// App bar (context chip, verdict, menu facts) and the per-interface path rows of the Now view.
import { byId, cssVar, el, patch, prepareCanvas } from "./dom.js";
import { band, fmtDur, fmtTimeShort, linkLoad, linkAddress, liveLabel, ms, secsSince, sigPct, stateLabel } from "./format.js";
import { t } from "./i18n.js";
import { pointLabel } from "./points.js";
import { isStale, state } from "./state.js";
import { busyTone, sigTone } from "./status.js";
import { tip } from "./tips.js";
import { emptyState, kv } from "./ui.js";
import { renderTopology } from "./topology.js";
/** Seconds kept in the per-interface sparkline. */
const RING_SECS = 60;
export function renderHeader() {
    const s = state.status;
    if (!s)
        return;
    const [label, liveTone] = liveLabel(s);
    // Stale data keeps its words but loses its colour: it is not the state now (task 0269).
    const cls = isStale() ? "neutral" : liveTone;
    const v = byId("verdict");
    v.textContent = label;
    v.className = "pill " + cls;
    v.title = s.verdict_since ? t("hero.since", { t: fmtTimeShort(s.verdict_since) }) : "";
    const nowDot = byId("tab-now-dot");
    if (cls === "warn" || cls === "bad") {
        nowDot.hidden = false;
        nowDot.className = "tab-dot" + (cls === "bad" ? " bad" : "");
    }
    else {
        nowDot.hidden = true;
    }
    const m = s.session;
    const parts = [];
    parts.push(m?.point ? pointLabel(m.point) : t("ctx.no_point"));
    if (s.started)
        parts.push(fmtDur(secsSince(s.started)));
    byId("session").textContent = parts.join(" · ");
    const canSwitch = Boolean(state.control?.enabled);
    byId("switch-pt-btn").hidden = !canSwitch;
    const foot = [];
    if (m?.version)
        foot.push("linkwatch " + m.version);
    if (m?.session)
        foot.push(t("menu.session", { id: m.session }));
    if (s.isp_hop)
        foot.push(t("menu.isp", { ip: s.isp_hop }));
    byId("foot").textContent = foot.join(" · ");
    byId("menu-access").textContent = accessText(state.control);
}
/** The ⋯ menu line about control. It follows the `off` code of `/api/control` (task 0440): only
 * `no_token` says to make a token, only `bad_token_file` names the check. A server without the
 * code gives the read-only text, as before. */
function accessText(c) {
    if (!c)
        return "";
    if (c.enabled)
        return t("menu.control_on");
    switch (c.off) {
        case "no_token":
            return t("menu.no_token");
        case "bad_token_file":
            return t("menu.bad_token_file");
        case "unavailable":
            return t("menu.unavailable");
        case "view_only":
            return t("menu.view_only");
        default:
            return t("menu.read_only");
    }
}
/** Adds one sample to the interface's sparkline ring. */
export function recordSamplePoint(sample) {
    const name = sample.iface;
    if (!name)
        return;
    const ring = state.liveRing.get(name) ?? [];
    ring.push({
        gw: sample.gw && sample.gw.ok ? (sample.gw.rtt_ms ?? null) : null,
        net: sample.net.rtt_ms ?? null,
        state: sample.state,
    });
    if (ring.length > RING_SECS)
        ring.shift();
    state.liveRing.set(name, ring);
}
function drawSparkline(canvas, pts) {
    const cv = prepareCanvas(canvas);
    if (!cv)
        return;
    const { c, W, H } = cv;
    if (pts.length < 2) {
        // The ring fills from the live feed; say so instead of showing an empty box.
        c.fillStyle = cssVar("--muted");
        c.font = "12px " + cssVar("--sans");
        c.textAlign = "center";
        c.textBaseline = "middle";
        c.fillText(t("now.spark_wait"), W / 2, H / 2);
        return;
    }
    const vals = [];
    for (const p of pts) {
        if (p.gw !== null)
            vals.push(p.gw);
        if (p.net !== null)
            vals.push(p.net);
    }
    const maxV = Math.min(800, Math.max(20, vals.length ? Math.max(...vals) * 1.15 : 50));
    const N = Math.max(pts.length, 20);
    const stepX = W / Math.max(1, N - 1);
    const x0 = W - (pts.length - 1) * stepX;
    c.fillStyle = cssVar("--bad-bg");
    pts.forEach((p, idx) => {
        if (p.state !== "ok" && p.state !== "degraded" && p.state !== "unknown") {
            c.fillRect(x0 + idx * stepX - Math.max(1, stepX / 2), 0, Math.max(2, stepX), H);
        }
    });
    const drawSeries = (key, color) => {
        c.strokeStyle = color;
        c.lineWidth = 1.5;
        c.beginPath();
        let started = false;
        pts.forEach((p, idx) => {
            const v = p[key];
            if (v === null) {
                started = false;
                return;
            }
            const px = x0 + idx * stepX;
            const py = H - 3 - (Math.min(v, maxV) / maxV) * (H - 6);
            if (!started) {
                c.moveTo(px, py);
                started = true;
            }
            else
                c.lineTo(px, py);
        });
        c.stroke();
    };
    drawSeries("gw", cssVar("--gw"));
    drawSeries("net", cssVar("--net"));
}
function metric(label, tkey, value, cls) {
    return el("div", { class: "metric" }, el("span", { class: "lbl" }, label, tkey ? tip(tkey) : null), el("span", { class: "val " + cls, text: value }));
}
function roleText(role) {
    return role === "wifi" ? "Wi-Fi" : role === "ethernet" ? t("role.ethernet") : role ?? "";
}
/** The two RTT numbers and the signal; muted while the debounced state says the path is down. */
function pathMetrics(i, last, stateBad) {
    // Numbers come from the last sample; while the debounced state says the path is down they
    // are shown muted, so a green number never sits next to a red state.
    const gwTxt = last.gw ? (last.gw.ok ? ms(last.gw.rtt_ms) : t("now.fail")) : "–";
    const gwCls = !last.gw ? "" : !last.gw.ok ? "err" : stateBad ? "stale" : "gw";
    const net = last.net;
    const netTxt = net && net.of ? (net.rtt_ms !== undefined ? ms(net.rtt_ms) : t("now.down")) : "–";
    const netCls = !net || !net.of ? "" : !net.ok ? "err" : stateBad ? "stale" : "net";
    const metrics = el("div", { class: "path-metrics" }, metric(t("now.router_rtt"), "router_rtt", gwTxt, gwCls), metric(t("now.internet_rtt"), "net_rtt", netTxt, netCls));
    const w = i.wifi;
    if (w?.connected) {
        const sig = w.signal_avg_dbm ?? w.signal_dbm;
        if (sig !== undefined)
            metrics.append(metric(t("now.signal"), "signal", sig + " dBm", sigTone(sig) === "bad" ? "err" : ""));
    }
    return metrics;
}
/** Short notes under the numbers: since when, a probe that disagrees, DNS, association. */
function pathNotes(i, last, stateBad) {
    const notes = [];
    if (i.state_since)
        notes.push(t("now.state_since", { t: fmtTimeShort(i.state_since), d: fmtDur(secsSince(i.state_since)) }));
    if (stateBad && last.gw?.ok)
        notes.push(t("now.last_probe_ok"));
    if (last.dns && !last.dns.ok)
        notes.push(t("now.dns_fail", { err: last.dns.err || "?" }));
    if (i.wifi && !i.wifi.connected)
        notes.push(t("now.not_assoc"));
    return notes;
}
/** Wi-Fi rows of the details list. */
function wifiDetails(dl, w) {
    const sig = w.signal_avg_dbm ?? w.signal_dbm;
    if (sig !== undefined) {
        dl.append(el("dt", { class: "tip-dt" }, t("now.signal"), tip("signal")), el("dd", null, el("span", { class: "sig-cell" }, el("progress", { class: "sig-prog", max: 100, value: sigPct(sig) }), el("span", { text: sig + " dBm" }))));
    }
    const chParts = [w.channel ?? "?"];
    if (w.width_mhz)
        chParts.push(w.width_mhz + " MHz");
    if (w.freq_mhz)
        chParts.push(band(w.freq_mhz));
    kv(dl, t("now.channel"), chParts.join(" · "));
    if (w.ssid)
        kv(dl, "SSID", w.ssid);
    if (w.tx_bitrate_mbps)
        kv(dl, t("now.bitrate"), Math.round(w.tx_bitrate_mbps) + " / " + Math.round(w.rx_bitrate_mbps || 0) + " Mbit/s");
    if (w.tx_retries || w.tx_failed)
        kv(dl, t("now.retries"), String(w.tx_retries || 0) + (w.tx_failed ? " (" + t("now.failed_n", { n: w.tx_failed }) + ")" : ""), undefined, "tx_retries");
    if (w.power_save === true)
        kv(dl, t("now.power_save"), t("now.ps_on"), "err", "power_save");
    else if (w.power_save === false)
        kv(dl, t("now.power_save"), t("now.off"), "ok", "power_save");
}
/** The folded details of a path; it stays open across updates. */
function pathDetails(name, i, last) {
    const moreDl = el("dl", { class: "kv" });
    const net = last.net;
    // No row for a link that nobody read: "none" would say that the path has no address.
    if (last.link)
        kv(moreDl, t("now.address"), linkAddress(last.link));
    if (last.isp)
        kv(moreDl, t("now.isp_hop"), last.isp.ok ? ms(last.isp.rtt_ms) : (last.isp.err || t("now.no_reply")));
    if (last.dns?.ok)
        kv(moreDl, "DNS", ms(last.dns.rtt_ms));
    if (net && net.of)
        kv(moreDl, t("now.internet_ok"), net.ok + " / " + net.of);
    if (i.wifi?.connected)
        wifiDetails(moreDl, i.wifi);
    const load = linkLoad(i.channel_load, i.wifi);
    if (load) {
        const b = load.busy_pct;
        kv(moreDl, t("now.busy"), b.toFixed(1) + " %", busyTone(b) === "bad" ? "err" : "", "channel_busy");
    }
    if (i.ticks) {
        kv(moreDl, t("now.failures"), t("now.failures_val", { gw: i.gw_fail, net: i.net_fail, n: i.ticks }), undefined, "failures");
        kv(moreDl, t("now.down_total"), fmtDur(i.down_s));
    }
    return el("details", {
        class: "card-more",
        open: state.openCardDetails.has(name),
        ontoggle: (ev) => {
            const det = ev.currentTarget;
            if (det instanceof HTMLDetailsElement) {
                if (det.open)
                    state.openCardDetails.add(name);
                else
                    state.openCardDetails.delete(name);
            }
        },
    }, el("summary", { text: t("now.details") }), moreDl);
}
function pathRow(name, i, sparks) {
    const last = i.last ?? {};
    if (!state.liveRing.has(name) && i.last)
        recordSamplePoint(i.last);
    const [label, cls] = stateLabel(i.state ?? last.state);
    const stateBad = cls === "bad";
    const canvas = el("canvas", { class: "spark", role: "img", "data-iface": name, "aria-label": t("now.spark_aria", { iface: name }) });
    sparks.push([canvas, name]);
    const notes = pathNotes(i, last, stateBad);
    return el("article", { class: "path " + cls, "data-key": "path:" + name }, el("div", { class: "path-head" }, el("span", { class: "path-name" }, el("span", { class: "name", text: name }), el("span", { class: "muted small", text: roleText(i.role) })), el("span", { class: "pill small " + cls, text: label })), pathMetrics(i, last, stateBad), canvas, notes.length ? el("div", { class: "path-note", text: notes.join(" · ") }) : null, pathDetails(name, i, last));
}
export function renderCards() {
    const s = state.status;
    const box = byId("ifaces");
    if (!s)
        return;
    renderTopology();
    const names = Object.keys(s.ifaces);
    if (!names.length) {
        box.replaceChildren(emptyState(t("now.no_ifaces"), t("now.no_ifaces_hint")));
        return;
    }
    const sparks = [];
    const rows = names.flatMap((name) => {
        const i = s.ifaces[name];
        return i ? [pathRow(name, i, sparks)] : [];
    });
    // In place: focus, an open tip and open details survive the once-a-second update.
    patch(box, ...rows);
    for (const cv of box.querySelectorAll("canvas.spark[data-iface]")) {
        drawSparkline(cv, state.liveRing.get(cv.dataset["iface"] ?? "") ?? []);
    }
}
