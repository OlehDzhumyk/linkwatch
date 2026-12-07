// The LAN device chart under the Sessions timelines: ARP and ping counts over time, failure
// marks of all interfaces, and its hover and keyboard handlers.
import { axisLabel, drawCrosshair, drawTimeGrid, drawValueBubble } from "./chart_draw.js";
import { byId, cssVar, prepareCanvas } from "./dom.js";
import { fmtTime, fmtTimeShort } from "./format.js";
import { t } from "./i18n.js";
import { state } from "./state.js";
import { tOf } from "./timeline_draw.js";
import { clearInfoText, drawBrushBand, drawHighlight, overlay } from "./timeline_overlay.js";
const lanViews = new WeakMap();
export const pOf = (p) => new Date(p.t).getTime();
export function drawLanTimeline(canvas, points, allBuckets, hours, start, end) {
    const hoverT = lanViews.get(canvas)?.hoverT ?? null;
    const cv = prepareCanvas(canvas);
    if (!cv)
        return;
    const { c, W, H } = cv;
    const L = 46, R = 6;
    const pw = W - L - R;
    const failTop = 2, failH = 12;
    const chartTop = 18, chartH = H - chartTop - 16;
    const spanMin = Math.max(1, (end - start) / 60e3);
    const colWidth = Math.max(1.5, pw / spanMin);
    const x = drawTimeGrid(c, W, H, L, pw, start, end, hours, chartTop);
    axisLabel(c, t("tl.fail_axis"), L, failTop + 10);
    const failFrac = new Map();
    for (const b of allBuckets) {
        const f = Math.max(b.gw_fail, b.net_fail);
        if (!f || !b.ticks)
            continue;
        const tm = tOf(b);
        if (tm < start || tm > end)
            continue;
        failFrac.set(tm, Math.max(failFrac.get(tm) ?? 0, Math.min(1, f / b.ticks)));
    }
    c.fillStyle = cssVar("--bad");
    for (const [tm, frac] of failFrac) {
        const h = Math.max(4, frac * failH);
        c.fillRect(x(tm), failTop + failH - h, Math.max(1.5, colWidth), h);
    }
    const pts = [...points]
        .filter((p) => pOf(p) >= start && pOf(p) <= end)
        .sort((a, b) => pOf(a) - pOf(b));
    const maxArp = pts.reduce((m, p) => Math.max(m, p.arp_alive, p.ping_alive), 0);
    const maxY = Math.max(10, Math.ceil(maxArp / 5) * 5);
    const y = (v) => chartTop + chartH - (Math.min(v, maxY) / maxY) * chartH;
    c.fillStyle = cssVar("--muted");
    axisLabel(c, String(maxY), L, chartTop + 8);
    axisLabel(c, "0", L, chartTop + chartH);
    c.strokeStyle = cssVar("--grid");
    c.beginPath();
    c.moveTo(L, chartTop + chartH + 0.5);
    c.lineTo(W - R, chartTop + chartH + 0.5);
    c.stroke();
    if (pts.length) {
        const maxGapMs = 35 * 60e3;
        const segments = [];
        for (const p of pts) {
            const seg = segments[segments.length - 1];
            const prev = seg?.[seg.length - 1];
            if (!seg || !prev || pOf(p) - pOf(prev) > maxGapMs)
                segments.push([p]);
            else
                seg.push(p);
        }
        const base = chartTop + chartH;
        c.save();
        for (const seg of segments) {
            if (seg.length >= 2) {
                c.fillStyle = cssVar("--info-bg");
                c.beginPath();
                const first = seg[0];
                const last = seg[seg.length - 1];
                if (first && last) {
                    c.moveTo(x(pOf(first)), base);
                    for (const p of seg)
                        c.lineTo(x(pOf(p)), y(p.arp_alive));
                    c.lineTo(x(pOf(last)), base);
                    c.closePath();
                    c.fill();
                }
                c.strokeStyle = cssVar("--info");
                c.lineWidth = 1.8;
                c.beginPath();
                seg.forEach((p, i) => {
                    const px = x(pOf(p)), py = y(p.arp_alive);
                    if (i === 0)
                        c.moveTo(px, py);
                    else
                        c.lineTo(px, py);
                });
                c.stroke();
            }
            c.strokeStyle = cssVar("--muted");
            c.lineWidth = 1.2;
            c.setLineDash([3, 3]);
            c.beginPath();
            seg.forEach((p, i) => {
                const px = x(pOf(p)), py = y(p.ping_alive);
                if (i === 0)
                    c.moveTo(px, py);
                else
                    c.lineTo(px, py);
            });
            c.stroke();
            c.setLineDash([]);
        }
        c.fillStyle = cssVar("--info");
        for (const p of pts) {
            c.beginPath();
            c.arc(x(pOf(p)), y(p.arp_alive), 2.2, 0, Math.PI * 2);
            c.fill();
        }
        c.restore();
    }
    drawBrushBand(c, x, L, W, R, failTop, H - 14);
    drawHighlight(c, x, start, end, L, W, R, failTop, H - 14, overlay.pulse);
    if (hoverT !== null) {
        const hx = x(hoverT);
        drawCrosshair(c, hx, L, W, R, failTop, H - 14);
        const hovered = pts.find((p) => pOf(p) === hoverT);
        if (hovered) {
            drawValueBubble(c, W, H, L, R, hx, [
                { text: fmtTimeShort(hovered.t), color: cssVar("--fg"), bold: true },
                { text: "ARP " + hovered.arp_alive + " · ping " + hovered.ping_alive, color: cssVar("--info") },
            ]);
        }
    }
    lanViews.set(canvas, { infoId: "tl-info", start, end, hours, L, pw, points: pts, allBuckets, hoverT });
}
function redrawLanCanvas(cv) {
    const g = lanViews.get(cv);
    if (!g)
        return;
    drawLanTimeline(cv, g.points, g.allBuckets, g.hours, g.start, g.end);
}
/** Hover and keyboard handlers of the LAN chart; `resetZoom` clears the brush zoom on Escape. */
export function attachLanHandlers(cv, resetZoom) {
    const inspectAtX = (clientX) => {
        const g = lanViews.get(cv);
        if (!g || !g.points.length)
            return;
        const r = cv.getBoundingClientRect();
        const tm = g.start + ((clientX - r.left - g.L) / Math.max(1, g.pw)) * (g.end - g.start);
        let best = null, bd = Infinity;
        for (const p of g.points) {
            const d = Math.abs(pOf(p) - tm);
            if (d < bd) {
                bd = d;
                best = p;
            }
        }
        const maxSnap = Math.max(10 * 60e3, (g.end - g.start) / 25);
        if (best && bd < maxSnap) {
            state.tlInspected = true;
            g.hoverT = pOf(best);
            redrawLanCanvas(cv);
            byId("tl-info").textContent =
                t("tl.lan_info", { t: fmtTime(best.t), arp: best.arp_alive, ping: best.ping_alive, seen: best.unique_seen });
        }
    };
    cv.addEventListener("pointermove", (ev) => inspectAtX(ev.clientX));
    cv.addEventListener("pointerdown", (ev) => inspectAtX(ev.clientX));
    cv.addEventListener("pointerleave", () => {
        const g = lanViews.get(cv);
        if (g?.hoverT) {
            g.hoverT = null;
            redrawLanCanvas(cv);
            clearInfoText("tl-info");
        }
    });
    cv.addEventListener("keydown", (ev) => {
        const g = lanViews.get(cv);
        if (!g)
            return;
        if (ev.key === "Escape") {
            if (g.hoverT !== null) {
                g.hoverT = null;
                redrawLanCanvas(cv);
                clearInfoText("tl-info");
            }
            else if (state.brushRange) {
                resetZoom();
            }
            return;
        }
        if (ev.key !== "ArrowLeft" && ev.key !== "ArrowRight")
            return;
        if (!g.points.length)
            return;
        ev.preventDefault();
        const dir = ev.key === "ArrowLeft" ? -1 : 1;
        let idx = g.hoverT !== null ? g.points.findIndex((p) => pOf(p) === g.hoverT) : -1;
        if (idx < 0)
            idx = dir < 0 ? g.points.length - 1 : 0;
        else
            idx = Math.max(0, Math.min(g.points.length - 1, idx + dir));
        const chosen = g.points[idx];
        if (!chosen)
            return;
        state.tlInspected = true;
        g.hoverT = pOf(chosen);
        redrawLanCanvas(cv);
        byId("tl-info").textContent =
            t("tl.lan_info", { t: fmtTime(chosen.t), arp: chosen.arp_alive, ping: chosen.ping_alive, seen: chosen.unique_seen });
    });
}
