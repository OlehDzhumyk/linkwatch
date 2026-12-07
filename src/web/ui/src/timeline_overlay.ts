// What the Sessions timelines draw on top of the data: the brush band while the user drags,
// the highlight of a focused timestamp (with its pulse), and the hint text under the charts.

import { byId, cssVar } from "./dom.js";
import { t } from "./i18n.js";
import { state } from "./state.js";

/** Mutable overlay state: the band of an active brush drag and the progress of the highlight pulse. */
export const overlay: { dragBand: readonly [number, number] | null; pulse: number | null } = {
  dragBand: null,
  pulse: null,
};

export function drawBrushBand(
  c: CanvasRenderingContext2D,
  x: (tm: number) => number,
  L: number, W: number, R: number, top: number, bottom: number,
): void {
  const band = overlay.dragBand;
  if (!band) return;
  const x0 = Math.max(L, Math.min(W - R, x(band[0])));
  const x1 = Math.max(L, Math.min(W - R, x(band[1])));
  const left = Math.min(x0, x1);
  const w = Math.max(2, Math.abs(x1 - x0));
  c.save();
  c.globalAlpha = 0.55;
  c.fillStyle = cssVar("--info-bg");
  c.fillRect(left, top, w, bottom - top);
  c.globalAlpha = 1;
  c.strokeStyle = cssVar("--accent");
  c.lineWidth = 1.5;
  c.beginPath();
  c.moveTo(left, top); c.lineTo(left, bottom);
  c.moveTo(left + w, top); c.lineTo(left + w, bottom);
  c.stroke();
  c.restore();
}

export function drawHighlight(
  c: CanvasRenderingContext2D,
  x: (tm: number) => number,
  start: number, end: number, L: number, W: number, R: number, top: number, bottom: number,
  pulse: number | null,
): void {
  const ht = state.highlightTs;
  if (ht === null || ht < start || ht > end) return;
  const px = x(ht);
  if (px < L || px > W - R) return;
  c.save();
  c.fillStyle = cssVar("--warn-bg");
  c.fillRect(Math.max(L, px - 5), top, Math.min(10, W - R - Math.max(L, px - 5)), bottom - top);
  c.strokeStyle = cssVar("--warn");
  c.lineWidth = 2;
  c.beginPath();
  c.moveTo(px, top);
  c.lineTo(px, bottom);
  c.stroke();
  if (pulse !== null) {
    const cy = (top + bottom) / 2;
    c.globalAlpha = Math.max(0, 1 - pulse);
    c.strokeStyle = cssVar("--accent");
    c.lineWidth = 2;
    c.beginPath();
    c.arc(px, cy, 4 + pulse * 18, 0, Math.PI * 2);
    c.stroke();
  }
  c.restore();
}

export function clearInfoText(infoId: string): void {
  byId(infoId).textContent = state.tlInspected ? "" : t("live.tl_hint");
}
