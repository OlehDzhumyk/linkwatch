// Channel spectrum of the neighbour networks: one canvas per band, with hover details.

import { byId, cssVar, el, prepareCanvas } from "./dom.js";
import { type BssMeta, type ClassifiedBss, fmtDur, missingNow } from "./format.js";
import { t } from "./i18n.js";
import { maskedMac } from "./mac.js";
import { state } from "./state.js";

/** The spectrum label of a network: its SSID, else the end of its BSSID in brackets. A guest
 * scan has neither (task 0486 r3): no label, not empty brackets. */
export function bssLabel(b: { readonly ssid?: string | null; readonly bssid: string }): string {
  return b.ssid || (b.bssid ? "(" + b.bssid.slice(-5) + ")" : "");
}

/** The BSSID cell of the networks table; a dash for the empty BSSID of a guest scan. */
export function bssidCell(bssid: string): HTMLElement | string {
  return bssid ? maskedMac(bssid) : "–";
}

type CenterTable = { readonly [ch: number]: number };
const CENTER_CH_5GHZ_40: CenterTable = {
  36: 38, 40: 38, 44: 46, 48: 46, 52: 54, 56: 54, 60: 62, 64: 62,
  100: 102, 104: 102, 108: 110, 112: 110, 116: 118, 120: 118,
  124: 126, 128: 126, 132: 134, 136: 134, 140: 142, 144: 142,
  149: 151, 153: 151, 157: 159, 161: 159,
};
const CENTER_CH_5GHZ_80: CenterTable = {
  36: 42, 40: 42, 44: 42, 48: 42, 52: 58, 56: 58, 60: 58, 64: 58,
  100: 106, 104: 106, 108: 106, 112: 106, 116: 122, 120: 122, 124: 122, 128: 122,
  132: 138, 136: 138, 140: 138, 144: 138, 149: 155, 153: 155, 157: 155, 161: 155,
};
const CENTER_CH_5GHZ_160: CenterTable = {
  36: 50, 40: 50, 44: 50, 48: 50, 52: 50, 56: 50, 60: 50, 64: 50,
  100: 114, 104: 114, 108: 114, 112: 114, 116: 114, 120: 114, 124: 114, 128: 114,
};

interface Span {
  center: number;
  lo: number;
  hi: number;
  w: number;
}

/** Channels covered by a network of the given primary channel and width. */
function spectrumSpan(ch: number, widthMhz: number | undefined, bBand: string): Span {
  const w = widthMhz || 20;
  let center = ch;
  if (bBand === "5 GHz") {
    const c160 = CENTER_CH_5GHZ_160[ch], c80 = CENTER_CH_5GHZ_80[ch], c40 = CENTER_CH_5GHZ_40[ch];
    if (w >= 160 && c160) center = c160;
    else if (w >= 80 && c80) center = c80;
    else if (w >= 40 && c40) center = c40;
  }
  const half = Math.max(2, Math.round(w / 10));
  return { center, lo: center - half, hi: center + half, w };
}

function roleColorVar(metaId: BssMeta["id"]): string {
  if (metaId === "connected") return "--ok";
  if (metaId === "same_router_band" || metaId === "same_router_vap") return "--info";
  if (metaId === "same_ssid_other" || metaId === "adjacent") return "--warn";
  if (metaId === "co_channel") return "--bad";
  return "--muted";
}

interface SpecCfg {
  bandName: string;
  minCh: number;
  maxCh: number;
  ticks: readonly number[];
  items: readonly ClassifiedBss[];
}

interface Drawn {
  item: ClassifiedBss & { b: { signal_dbm: number } };
  ch: number;
  sp: Span;
  cx: number;
  yPeak: number;
}

/** What the last draw of a spectrum canvas showed, for pointer lookups. */
interface SpecView {
  cfg: SpecCfg;
  L: number;
  pw: number;
  drawn: readonly Drawn[];
  hoverCh: number | null;
}

const specViews = new WeakMap<HTMLCanvasElement, SpecView>();

function hasSignal(x: ClassifiedBss): x is ClassifiedBss & { b: { signal_dbm: number } } {
  return x.b.signal_dbm !== undefined;
}

function drawSpectrum(canvas: HTMLCanvasElement, cfg: SpecCfg): void {
  const hoverCh = specViews.get(canvas)?.hoverCh ?? null;
  const cv = prepareCanvas(canvas);
  if (!cv) return;
  const { c, W, H } = cv;

  const L = 32, R = 10, T = 10, B = 20;
  const pw = W - L - R, ph = H - T - B;
  const xOf = (ch: number): number => L + ((ch - cfg.minCh) / (cfg.maxCh - cfg.minCh)) * pw;
  const yOf = (dbm: number): number => T + ph - ((Math.max(-95, Math.min(-30, dbm)) + 95) / 65) * ph;

  c.font = "10px " + cssVar("--mono");
  c.strokeStyle = cssVar("--grid");
  c.fillStyle = cssVar("--muted");
  c.lineWidth = 1;

  for (const dbm of [-40, -60, -80]) {
    const py = Math.round(yOf(dbm)) + 0.5;
    c.beginPath(); c.moveTo(L, py); c.lineTo(W - R, py); c.stroke();
    c.fillText(String(dbm), 2, py + 3);
  }
  for (const ch of cfg.ticks) {
    const px = Math.round(xOf(ch)) + 0.5;
    c.beginPath(); c.moveTo(px, T); c.lineTo(px, T + ph); c.stroke();
    c.fillText(String(ch), px - c.measureText(String(ch)).width / 2, H - 5);
  }
  c.beginPath(); c.moveTo(L, T + ph + 0.5); c.lineTo(W - R, T + ph + 0.5); c.stroke();

  const prio = (x: ClassifiedBss): number =>
    x.meta.id === "connected" ? 4 : x.meta.group === "ours" ? 3 : x.meta.group === "interfering" ? 2 : 1;
  const ordered = [...cfg.items].sort((a, b) => prio(a) - prio(b) || (a.b.signal_dbm ?? -100) - (b.b.signal_dbm ?? -100));

  const drawn: Drawn[] = [];
  for (const item of ordered) {
    const ch = item.meta.ch;
    if (!ch || !hasSignal(item)) continue;
    const sp = spectrumSpan(ch, item.b.width_mhz, cfg.bandName);
    const x1 = Math.max(L, xOf(sp.lo)), x2 = Math.min(W - R, xOf(sp.hi));
    if (x2 <= x1) continue;
    const yPeak = yOf(item.b.signal_dbm);
    const yBase = T + ph;
    const inset = Math.min(10, (x2 - x1) * 0.16);
    const col = cssVar(roleColorVar(item.meta.id));

    c.save();
    c.beginPath();
    c.moveTo(x1, yBase);
    c.lineTo(x1 + inset, yPeak);
    c.lineTo(x2 - inset, yPeak);
    c.lineTo(x2, yBase);
    c.closePath();
    // A network that the last scan lacks: faint and dashed, so the chart does not claim it is there.
    const gone = missingNow(item);
    c.globalAlpha = (item.meta.id === "connected" ? 0.24 : item.meta.group === "neighbour" ? 0.08 : 0.16) * (gone ? 0.4 : 1);
    c.fillStyle = col;
    c.fill();
    c.globalAlpha = (item.meta.id === "connected" ? 1 : item.meta.group === "neighbour" ? 0.65 : 0.92) * (gone ? 0.5 : 1);
    if (gone) c.setLineDash([4, 3]);
    c.strokeStyle = col;
    c.lineWidth = item.meta.id === "connected" ? 2.4 : 1.5;
    c.stroke();
    c.restore();

    drawn.push({ item, ch, sp, cx: (x1 + x2) / 2, yPeak });
  }

  // Labels for own / top APs (avoid crowding)
  const placed: { x: number; y: number; w: number }[] = [];
  for (const d of [...drawn].reverse()) {
    if (placed.length >= 7) break;
    const name = bssLabel(d.item.b);
    if (!name) continue;
    const lbl = name.length > 14 ? name.slice(0, 13) + "…" : name;
    const tw = c.measureText(lbl).width + 6;
    const lx = Math.max(L + tw / 2, Math.min(W - R - tw / 2, d.cx));
    const ly = Math.max(T + 10, d.yPeak - 4);
    if (placed.some((p) => Math.abs(p.x - lx) < (p.w + tw) * 0.45 && Math.abs(p.y - ly) < 12)) continue;
    c.fillStyle = cssVar(roleColorVar(d.item.meta.id));
    c.fillText(lbl, lx - tw / 2 + 3, ly);
    placed.push({ x: lx, y: ly, w: tw });
  }

  if (hoverCh !== null) {
    const hx = xOf(hoverCh);
    if (hx >= L && hx <= W - R) {
      c.save();
      c.strokeStyle = cssVar("--crosshair");
      c.setLineDash([3, 3]);
      c.beginPath(); c.moveTo(hx, T); c.lineTo(hx, T + ph); c.stroke();
      c.restore();
    }
  }
  specViews.set(canvas, { cfg, L, pw, drawn, hoverCh });
}

function onSpecPointer(cv: HTMLCanvasElement, ev: PointerEvent): void {
  const g = specViews.get(cv);
  if (!g) return;
  const r = cv.getBoundingClientRect();
  const ch = Math.round(g.cfg.minCh + ((ev.clientX - r.left - g.L) / g.pw) * (g.cfg.maxCh - g.cfg.minCh));
  if (ch < g.cfg.minCh || ch > g.cfg.maxCh) return;
  g.hoverCh = ch;
  drawSpectrum(cv, g.cfg);
  const hits = (specViews.get(cv)?.drawn ?? g.drawn)
    .filter((d) => ch >= d.sp.lo && ch <= d.sp.hi)
    .sort((a, b) => b.item.b.signal_dbm - a.item.b.signal_dbm);
  const txt = hits.length
    ? g.cfg.bandName + " ch " + ch + ": " + hits.slice(0, 4).map((d) =>
        (d.item.b.ssid || t("wifi.hidden")) + " ch " + d.ch + "/" + d.sp.w + " MHz " +
        Math.round(d.item.b.signal_dbm) + " dBm [" + d.item.meta.label + "]" +
        (missingNow(d.item) ? " (" + t("wifi.seen_ago", { age: fmtDur(d.item.sight?.age_s) }) + ")" : "")
      ).join(" · ") + (hits.length > 4 ? " " + t("wifi.more", { n: hits.length - 4 }) : "")
    : g.cfg.bandName + " ch " + ch + ": " + t("wifi.clear");
  byId("scan-spec-info").textContent = txt;
}

function onSpecLeave(cv: HTMLCanvasElement): void {
  const g = specViews.get(cv);
  if (g && g.hoverCh !== null) {
    g.hoverCh = null;
    drawSpectrum(cv, g.cfg);
  }
}

export function renderSpectrum(allClassified: readonly ClassifiedBss[]): void {
  const box = byId("scan-spectrum");
  const b24 = allClassified.filter((x) => x.meta.bBand === "2.4 GHz");
  const b5 = allClassified.filter((x) => x.meta.bBand === "5 GHz");
  const panels: SpecCfg[] = [];
  if (state.scanFilter !== "5" && b24.length) {
    panels.push({
      bandName: "2.4 GHz",
      minCh: -1,
      maxCh: 15,
      ticks: [1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13],
      items: b24,
    });
  }
  if (state.scanFilter !== "2.4" && b5.length) {
    panels.push({
      bandName: "5 GHz",
      minCh: 30,
      maxCh: 170,
      ticks: [36, 52, 64, 100, 116, 132, 149, 165],
      items: b5,
    });
  }
  box.className = "spec-grid" + (panels.length >= 2 ? " two" : "");
  const canvases = panels.map((cfg) => {
    const cv = el("canvas", { role: "img", "aria-label": t("wifi.spectrum", { band: cfg.bandName }) });
    cv.addEventListener("pointermove", (ev) => onSpecPointer(cv, ev));
    cv.addEventListener("pointerdown", (ev) => onSpecPointer(cv, ev));
    cv.addEventListener("pointerleave", () => onSpecLeave(cv));
    return [cv, cfg] as const;
  });
  box.replaceChildren(...canvases.map(([cv, cfg]) => el("div", { class: "spec-card" },
    el("div", { class: "spec-title" },
      el("span", { text: t("wifi.spectrum", { band: cfg.bandName }) }),
      el("span", { text: t("wifi.n_aps", { n: cfg.items.length }) })),
    cv)));
  for (const [cv, cfg] of canvases) drawSpectrum(cv, cfg);
}
