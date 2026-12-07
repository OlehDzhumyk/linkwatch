// Per-interface timeline charts (Sessions full range + Now compact 1 h view) and LAN device chart.
// Supports hover/crosshair + canvas value bubble, keyboard ←/→ (Shift = 10 min), brush-drag zoom,
// and a calm highlight ring pulse when jumping from an incident.
// Drawing lives in timeline_draw.ts, timeline_lan.ts, timeline_overlay.ts and chart_draw.ts.
import { fetchMinutes } from "./client.js";
import { byId, el } from "./dom.js";
import { fmtTime, fmtTimeShort, ms, stateLabel } from "./format.js";
import { t } from "./i18n.js";
import { LIVE, bus, state } from "./state.js";
import { drawTimeline, redrawTimelineCanvas, tOf, views } from "./timeline_draw.js";
import { attachLanHandlers, drawLanTimeline, pOf } from "./timeline_lan.js";
import { clearInfoText, overlay } from "./timeline_overlay.js";
import { errorState } from "./ui.js";
let sessionCanvases = [];
let nowCanvases = [];
let pulseRaf = null;
function sessionTimeWindow(bucketsByIface, lan, hours) {
    if (state.brushRange)
        return state.brushRange;
    let end = Date.now();
    if (state.selectedSession !== LIVE) {
        let maxT = -Infinity;
        for (const arr of Object.values(bucketsByIface)) {
            for (const b of arr)
                maxT = Math.max(maxT, tOf(b));
        }
        for (const p of lan)
            maxT = Math.max(maxT, pOf(p));
        if (isFinite(maxT))
            end = maxT + 60e3;
    }
    return [end - hours * 3600e3, end];
}
function nowTimeWindow() {
    const end = Date.now();
    return [end - 3600e3, end];
}
function bucketInfo(name, b) {
    const p = [name, fmtTime(b.t)];
    p.push(t("tl.measured", { n: b.ticks }));
    if (b.gw_fail || b.net_fail)
        p.push(t("tl.fail", { gw: b.gw_fail, net: b.net_fail }));
    if (b.gw_rtt_avg !== null)
        p.push(t("tl.router", { v: ms(b.gw_rtt_avg), max: ms(b.gw_rtt_max) }));
    if (b.net_rtt_avg !== null)
        p.push(t("tl.internet", { v: ms(b.net_rtt_avg), max: ms(b.net_rtt_max) }));
    if (b.signal_dbm !== null)
        p.push(t("tl.signal", { v: b.signal_dbm }));
    if (b.busy_pct !== null)
        p.push(t("tl.busy", { v: Math.round(b.busy_pct) }));
    if (b.worst)
        p.push(t("tl.worst", { s: stateLabel(b.worst)[0] }));
    return p.join(" · ");
}
function redrawAllSessionCanvases() {
    const allBuckets = Object.values(state.minutes).flat();
    const [start, end] = sessionTimeWindow(state.minutes, state.lanSeries, state.hours);
    const hours = (end - start) / 3600e3;
    for (const item of sessionCanvases) {
        if (item.isLan)
            drawLanTimeline(item.cv, state.lanSeries, allBuckets, hours, start, end);
        else
            drawTimeline(item.cv, "sessions", item.name, "tl-info", state.minutes[item.name] ?? [], hours, start, end);
    }
}
function syncZoomBar() {
    const bar = byId("tl-zoom-bar");
    const br = state.brushRange;
    if (!br) {
        bar.hidden = true;
        byId("tl-zoom-label").textContent = "";
        return;
    }
    bar.hidden = false;
    byId("tl-zoom-label").textContent = t("tl.zoom_range", {
        from: fmtTimeShort(new Date(br[0]).toISOString()),
        to: fmtTimeShort(new Date(br[1]).toISOString()),
    });
}
/** Clears active brush-zoom on the Sessions timeline and optionally redraws + notifies listeners. */
export function resetBrushZoom(redraw = true) {
    const had = state.brushRange !== null;
    state.brushRange = null;
    overlay.dragBand = null;
    syncZoomBar();
    if (had) {
        if (redraw)
            renderTimelines();
        bus.dispatchEvent(new Event("brush-change"));
    }
}
function attachTimelineHandlers(cv, mode, name, infoId) {
    let drag = null;
    const clientToT = (clientX, g) => {
        const r = cv.getBoundingClientRect();
        const frac = Math.max(0, Math.min(1, (clientX - r.left - g.L) / Math.max(1, g.pw)));
        return g.start + frac * (g.end - g.start);
    };
    const inspectAtX = (clientX) => {
        const g = views.get(cv);
        if (!g || !g.buckets.length)
            return;
        const tm = clientToT(clientX, g);
        let best = null, bd = Infinity;
        for (const b of g.buckets) {
            const d = Math.abs(tOf(b) + 30e3 - tm);
            if (d < bd) {
                bd = d;
                best = b;
            }
        }
        const maxSnap = Math.max(5 * 60e3, (g.end - g.start) / 40);
        if (best && bd < maxSnap) {
            state.tlInspected = true;
            g.hoverT = tOf(best);
            redrawTimelineCanvas(cv);
            byId(infoId).textContent = bucketInfo(name, best);
        }
    };
    cv.addEventListener("pointerdown", (ev) => {
        const g = views.get(cv);
        if (!g)
            return;
        if (mode === "sessions" && ev.button === 0 && g.buckets.length) {
            drag = { id: ev.pointerId, x: ev.clientX, t: clientToT(ev.clientX, g), active: false };
            try {
                cv.setPointerCapture(ev.pointerId);
            }
            catch { /* ignore */ }
        }
        inspectAtX(ev.clientX);
    });
    cv.addEventListener("pointermove", (ev) => {
        const g = views.get(cv);
        if (!g)
            return;
        if (drag && drag.id === ev.pointerId && Math.abs(ev.clientX - drag.x) >= 6) {
            drag.active = true;
            const curT = clientToT(ev.clientX, g);
            overlay.dragBand = [Math.min(drag.t, curT), Math.max(drag.t, curT)];
            g.hoverT = null;
            redrawAllSessionCanvases();
            byId(infoId).textContent = fmtTimeShort(new Date(overlay.dragBand[0]).toISOString()) + " – " + fmtTimeShort(new Date(overlay.dragBand[1]).toISOString());
            return;
        }
        if (!drag)
            inspectAtX(ev.clientX);
    });
    const endDrag = (ev) => {
        if (!drag || drag.id !== ev.pointerId)
            return;
        const d = drag;
        drag = null;
        try {
            if (cv.hasPointerCapture(ev.pointerId))
                cv.releasePointerCapture(ev.pointerId);
        }
        catch { /* ignore */ }
        const g = views.get(cv);
        if (d.active && g) {
            const curT = clientToT(ev.clientX, g);
            const t0 = Math.min(d.t, curT);
            const t1 = Math.max(d.t, curT);
            overlay.dragBand = null;
            if (t1 - t0 >= 2 * 60e3) {
                state.brushRange = [t0, t1];
                syncZoomBar();
                renderTimelines();
                bus.dispatchEvent(new Event("brush-change"));
                return;
            }
            redrawAllSessionCanvases();
            clearInfoText(infoId);
        }
    };
    cv.addEventListener("pointerup", endDrag);
    cv.addEventListener("pointercancel", endDrag);
    cv.addEventListener("pointerleave", () => {
        if (drag)
            return;
        const g = views.get(cv);
        if (g?.hoverT) {
            g.hoverT = null;
            redrawTimelineCanvas(cv);
            clearInfoText(infoId);
        }
    });
    cv.addEventListener("keydown", (ev) => {
        const g = views.get(cv);
        if (!g)
            return;
        if (ev.key === "Escape") {
            if (g.hoverT !== null) {
                g.hoverT = null;
                redrawTimelineCanvas(cv);
                clearInfoText(infoId);
            }
            else if (mode === "sessions" && state.brushRange) {
                resetBrushZoom();
            }
            return;
        }
        if (ev.key !== "ArrowLeft" && ev.key !== "ArrowRight")
            return;
        if (!g.buckets.length)
            return;
        ev.preventDefault();
        const step = ev.shiftKey ? 10 : 1;
        const dir = ev.key === "ArrowLeft" ? -step : step;
        let idx = g.hoverT !== null ? g.buckets.findIndex((b) => tOf(b) === g.hoverT) : -1;
        if (idx < 0)
            idx = dir < 0 ? g.buckets.length - 1 : 0;
        else
            idx = Math.max(0, Math.min(g.buckets.length - 1, idx + dir));
        const chosen = g.buckets[idx];
        if (!chosen)
            return;
        state.tlInspected = true;
        g.hoverT = tOf(chosen);
        redrawTimelineCanvas(cv);
        byId(infoId).textContent = bucketInfo(name, chosen);
    });
}
export function renderTimelines() {
    const box = byId("timelines");
    syncZoomBar();
    const names = Object.keys(state.minutes);
    const lan = state.lanSeries;
    if (!names.length && !lan.length) {
        sessionCanvases = [];
        box.replaceChildren(el("div", { class: "empty", text: t("tl.no_data") }));
        return;
    }
    const [start, end] = sessionTimeWindow(state.minutes, lan, state.hours);
    const hours = (end - start) / 3600e3;
    const canvases = names.map((name) => {
        const cv = el("canvas", {
            tabindex: 0,
            "data-iface": name,
            "aria-label": t("tl.aria", { n: name }) + ". " + t("tl.aria_keys"),
            role: "img",
        });
        attachTimelineHandlers(cv, "sessions", name, "tl-info");
        return { cv, name, isLan: false };
    });
    const nodes = canvases.map(({ cv, name }) => el("div", { class: "tl" }, el("div", { class: "tl-title", text: name }), cv));
    if (lan.length) {
        const lanCv = el("canvas", {
            tabindex: 0,
            "aria-label": t("tl.lan_title") + ". " + t("tl.aria_keys"),
            role: "img",
        });
        attachLanHandlers(lanCv, () => resetBrushZoom());
        canvases.push({ cv: lanCv, name: "", isLan: true });
        nodes.push(el("div", { class: "tl tl-lan" }, el("div", { class: "tl-title", text: t("tl.lan_title") }), lanCv));
    }
    sessionCanvases = canvases;
    box.replaceChildren(...nodes);
    const allBuckets = Object.values(state.minutes).flat();
    for (const item of canvases) {
        if (item.isLan)
            drawLanTimeline(item.cv, lan, allBuckets, hours, start, end);
        else
            drawTimeline(item.cv, "sessions", item.name, "tl-info", state.minutes[item.name] ?? [], hours, start, end);
    }
}
/** Compact 1-hour timeline rendered on the Now view. */
export function renderNowTimeline() {
    const box = byId("now-timelines");
    const names = Object.keys(state.liveMinutes);
    if (!names.length) {
        nowCanvases = [];
        box.replaceChildren(el("div", { class: "empty small", text: t("tl.no_data") }));
        return;
    }
    const [start, end] = nowTimeWindow();
    nowCanvases = names.map((name) => {
        const cv = el("canvas", {
            tabindex: 0,
            "data-iface": name,
            "aria-label": t("tl.aria", { n: name }) + ". " + t("tl.aria_keys"),
            role: "img",
        });
        attachTimelineHandlers(cv, "now", name, "now-tl-info");
        return { cv, name };
    });
    box.replaceChildren(...nowCanvases.map(({ cv, name }) => el("div", { class: "tl tl-compact" }, el("div", { class: "tl-title", text: name }), cv)));
    for (const { cv, name } of nowCanvases) {
        drawTimeline(cv, "now", name, "now-tl-info", state.liveMinutes[name] ?? [], 1, start, end);
    }
}
export function focusTimestamp(iso) {
    const tm = new Date(iso).getTime();
    if (!isFinite(tm))
        return;
    state.highlightTs = tm;
    if (state.brushRange && (tm < state.brushRange[0] || tm > state.brushRange[1])) {
        resetBrushZoom(false);
    }
    if (pulseRaf !== null) {
        cancelAnimationFrame(pulseRaf);
        pulseRaf = null;
    }
    if (window.matchMedia("(prefers-reduced-motion: reduce)").matches) {
        overlay.pulse = null;
        renderTimelines();
    }
    else {
        renderTimelines();
        const t0 = performance.now();
        const step = (now) => {
            const p = Math.min(1, (now - t0) / 600);
            overlay.pulse = p;
            redrawAllSessionCanvases();
            if (p < 1) {
                pulseRaf = requestAnimationFrame(step);
            }
            else {
                pulseRaf = null;
                overlay.pulse = null;
                redrawAllSessionCanvases();
            }
        };
        pulseRaf = requestAnimationFrame(step);
    }
    byId("tl-info").textContent = t("tl.focused", { t: fmtTime(iso) });
    byId("h-timeline").scrollIntoView({ behavior: "smooth", block: "start" });
}
export async function loadMinutes() {
    const r = await fetchMinutes(state.selectedSession, state.hours);
    if (!r) {
        if (!Object.keys(state.minutes).length) {
            byId("timelines").replaceChildren(errorState(t("tl.load_err"), () => void loadMinutes()));
        }
        return;
    }
    state.minutes = r.ifaces;
    state.lanSeries = r.lan;
    renderTimelines();
    if (state.selectedSession === LIVE && state.hours === 1) {
        state.liveMinutes = r.ifaces;
        renderNowTimeline();
    }
}
/** Loads the last hour of minute buckets for the Now view. */
export async function loadLiveMinutes() {
    const r = await fetchMinutes(LIVE, 1);
    if (!r) {
        if (!Object.keys(state.liveMinutes).length) {
            byId("now-timelines").replaceChildren(errorState(t("tl.load_err"), () => void loadLiveMinutes()));
        }
        return;
    }
    state.liveMinutes = r.ifaces;
    renderNowTimeline();
}
