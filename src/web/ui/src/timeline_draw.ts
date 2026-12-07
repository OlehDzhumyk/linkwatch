// Drawing of one per-interface timeline (Sessions full range or Now compact view): failures,
// RTT lines, Wi-Fi signal and busy bars, overlay, crosshair and value bubble.

import type { MinuteBucket } from "./api/MinuteBucket.js";
import { type BubbleLine, axisLabel, drawCrosshair, drawTimeGrid, drawValueBubble } from "./chart_draw.js";
import { cssVar, prepareCanvas } from "./dom.js";
import { fmtTimeShort, ms, stateLabel } from "./format.js";
import { t } from "./i18n.js";
import { drawBrushBand, drawHighlight, overlay } from "./timeline_overlay.js";

export type TimelineMode = "sessions" | "now";

export interface TimelineView {
  mode: TimelineMode;
  name: string;
  infoId: string;
  start: number;
  end: number;
  hours: number;
  L: number;
  pw: number;
  buckets: readonly MinuteBucket[];
  hoverT: number | null;
}

export const views = new WeakMap<HTMLCanvasElement, TimelineView>();

export const tOf = (b: MinuteBucket): number => new Date(b.t).getTime();

function bucketBubbleLines(b: MinuteBucket): BubbleLine[] {
  const [sLbl] = stateLabel(b.worst);
  const lines: BubbleLine[] = [
    { text: fmtTimeShort(b.t) + " · " + sLbl, color: cssVar("--fg"), bold: true },
    { text: ms(b.gw_rtt_avg) + " / " + ms(b.net_rtt_avg), color: cssVar("--net") },
  ];
  if (b.gw_fail || b.net_fail) {
    lines.push({ text: t("tl.fail", { gw: b.gw_fail, net: b.net_fail }), color: cssVar("--bad") });
  } else if (b.signal_dbm !== null || b.busy_pct !== null) {
    const extra: string[] = [];
    if (b.signal_dbm !== null) extra.push(b.signal_dbm + " dBm");
    if (b.busy_pct !== null) extra.push(Math.round(b.busy_pct) + "%");
    lines.push({ text: extra.join(" · "), color: cssVar("--sig") });
  }
  return lines;
}

export function drawTimeline(
  canvas: HTMLCanvasElement,
  mode: TimelineMode,
  name: string,
  infoId: string,
  allBuckets: readonly MinuteBucket[],
  hours: number,
  start: number,
  end: number,
): void {
  const hoverT = views.get(canvas)?.hoverT ?? null;
  const cv = prepareCanvas(canvas);
  if (!cv) return;
  const { c, W, H } = cv;

  const L = 46, R = 6;
  const pw = W - L - R;
  const compact = mode === "now";
  const failTop = 2, failH = compact ? 12 : 16;
  const rttTop = compact ? 18 : 22;
  const rttH = Math.round((H - rttTop - 16) * 0.56);
  const wTop = rttTop + rttH + 5, wH = Math.max(12, H - wTop - 16);
  const spanMin = Math.max(1, (end - start) / 60e3);
  const colWidth = Math.max(1.5, pw / spanMin);

  const buckets = allBuckets.filter((b) => {
    const tm = tOf(b);
    return tm + 60e3 >= start && tm <= end;
  });

  const x = drawTimeGrid(c, W, H, L, pw, start, end, hours, rttTop);
  axisLabel(c, t("tl.fail_axis"), L, failTop + (compact ? 10 : 12));

  const rtts: number[] = [];
  for (const b of buckets) {
    if (b.net_rtt_avg !== null) rtts.push(b.net_rtt_avg);
    if (b.gw_rtt_avg !== null) rtts.push(b.gw_rtt_avg);
  }
  rtts.sort((a, b) => a - b);
  const p98 = rtts[Math.floor(rtts.length * 0.98)] ?? 50;
  const rttMax = Math.min(1000, Math.max(20, Math.ceil(p98 / 10) * 10));
  const yR = (v: number): number => rttTop + rttH - (Math.min(v, rttMax) / rttMax) * rttH;
  axisLabel(c, rttMax + "ms", L, rttTop + 8);
  axisLabel(c, "0", L, rttTop + rttH);
  c.beginPath(); c.moveTo(L, rttTop + rttH + 0.5); c.lineTo(W - R, rttTop + rttH + 0.5); c.stroke();

  const hasWifi = buckets.some((b) => b.signal_dbm !== null || b.busy_pct !== null);
  if (hasWifi) {
    axisLabel(c, "-30", L, wTop + 8);
    axisLabel(c, "-90", L, wTop + wH);
    c.fillStyle = cssVar("--busy");
    for (const b of buckets) {
      if (b.busy_pct === null) continue;
      const h = (Math.min(100, b.busy_pct) / 100) * wH;
      c.fillRect(x(tOf(b)), wTop + wH - h, colWidth, h);
    }
  }

  c.fillStyle = cssVar("--bad");
  for (const b of buckets) {
    const f = Math.max(b.gw_fail, b.net_fail);
    if (!f || !b.ticks) continue;
    const h = Math.max(4, (f / b.ticks) * failH);
    c.fillRect(x(tOf(b)), failTop + failH - h, Math.max(1.5, colWidth), h);
  }

  const line = (key: "gw_rtt_avg" | "net_rtt_avg" | "signal_dbm", color: string, yf: (v: number) => number): void => {
    c.strokeStyle = color;
    c.lineWidth = 1.5;
    c.beginPath();
    let prevT: number | null = null;
    for (const b of buckets) {
      const v = b[key];
      const tm = tOf(b);
      if (v === null) { prevT = null; continue; }
      const px = x(tm) + colWidth / 2, py = yf(v);
      if (prevT === null || tm - prevT > 120e3) c.moveTo(px, py); else c.lineTo(px, py);
      prevT = tm;
    }
    c.stroke();
  };
  line("gw_rtt_avg", cssVar("--gw"), yR);
  line("net_rtt_avg", cssVar("--net"), yR);
  if (hasWifi) {
    const yS = (v: number): number => wTop + wH - ((Math.max(-90, Math.min(-30, v)) + 90) / 60) * wH;
    line("signal_dbm", cssVar("--sig"), yS);
  }

  if (mode === "sessions") {
    drawBrushBand(c, x, L, W, R, failTop, H - 14);
    drawHighlight(c, x, start, end, L, W, R, failTop, H - 14, overlay.pulse);
  }
  if (hoverT !== null) {
    const hx = x(hoverT) + colWidth / 2;
    drawCrosshair(c, hx, L, W, R, failTop, H - 14);
    const hovered = buckets.find((b) => tOf(b) === hoverT);
    if (hovered) drawValueBubble(c, W, H, L, R, hx, bucketBubbleLines(hovered));
  }
  views.set(canvas, { mode, name, infoId, start, end, hours, L, pw, buckets, hoverT });
}

export function redrawTimelineCanvas(cv: HTMLCanvasElement): void {
  const g = views.get(cv);
  if (!g) return;
  drawTimeline(cv, g.mode, g.name, g.infoId, g.buckets, g.hours, g.start, g.end);
}
