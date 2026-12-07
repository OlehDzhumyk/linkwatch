// Canvas drawing helpers shared by the timeline charts: time grid, crosshair, axis labels and
// the value bubble that shows the hovered values.

import { cssVar } from "./dom.js";
import { getLang } from "./i18n.js";

export interface BubbleLine {
  text: string;
  color?: string;
  bold?: boolean;
}

export function drawTimeGrid(
  c: CanvasRenderingContext2D,
  W: number, H: number, L: number, pw: number,
  start: number, end: number, hours: number, gridTop: number,
): (tm: number) => number {
  const x = (tm: number): number => L + ((tm - start) / (end - start)) * pw;
  c.font = "10px " + cssVar("--mono");
  c.fillStyle = cssVar("--muted");
  c.strokeStyle = cssVar("--grid");
  c.lineWidth = 1;

  const pxPerMin = pw / Math.max(1, hours * 60);
  const stepMin = [1, 2, 3, 5, 10, 15, 30, 60, 120, 180, 360, 720, 1440].find((m) => m * pxPerMin >= 48) ?? 1440;
  const stepMs = stepMin * 60e3;
  const firstT = Math.ceil(start / stepMs) * stepMs;
  const lang = getLang();
  for (let tm = firstT; tm <= end; tm += stepMs) {
    const d = new Date(tm);
    const px = Math.round(x(tm)) + 0.5;
    c.beginPath(); c.moveTo(px, gridTop); c.lineTo(px, H - 14); c.stroke();
    const lbl = d.getHours() === 0 && d.getMinutes() === 0
      ? d.toLocaleDateString(lang, { day: "numeric", month: "short" })
      : String(d.getHours()).padStart(2, "0") + ":" + String(d.getMinutes()).padStart(2, "0");
    if (px + 2 + c.measureText(lbl).width <= W) c.fillText(lbl, px + 2, H - 3);
  }
  return x;
}

export function drawCrosshair(
  c: CanvasRenderingContext2D,
  hx: number, L: number, W: number, R: number, top: number, bottom: number,
): void {
  if (hx < L || hx > W - R) return;
  c.save();
  c.strokeStyle = cssVar("--crosshair");
  c.setLineDash([3, 3]);
  c.beginPath();
  c.moveTo(hx, top);
  c.lineTo(hx, bottom);
  c.stroke();
  c.restore();
}

function roundBox(c: CanvasRenderingContext2D, x: number, y: number, w: number, h: number, r: number): void {
  const rr = Math.min(r, w / 2, h / 2);
  c.beginPath();
  c.moveTo(x + rr, y);
  c.arcTo(x + w, y, x + w, y + h, rr);
  c.arcTo(x + w, y + h, x, y + h, rr);
  c.arcTo(x, y + h, x, y, rr);
  c.arcTo(x, y, x + w, y, rr);
  c.closePath();
}

export function drawValueBubble(
  c: CanvasRenderingContext2D,
  W: number, H: number, L: number, R: number,
  anchorX: number,
  lines: readonly BubbleLine[],
): void {
  if (!lines.length || W < L + R + 90) return;
  const mono = cssVar("--mono");
  const sans = cssVar("--sans");
  const px = 8, py = 6, lineH = 14;
  let maxW = 0;
  for (const ln of lines) {
    c.font = ln.bold ? "600 11px " + sans : "11px " + mono;
    maxW = Math.max(maxW, c.measureText(ln.text).width);
  }
  const bw = Math.min(W - L - R - 6, Math.ceil(maxW + px * 2));
  const bh = py * 2 + lines.length * lineH - 2;
  let bx = anchorX + 10;
  if (bx + bw > W - R) bx = anchorX - 10 - bw;
  bx = Math.max(L + 2, Math.min(W - R - bw, bx));
  const by = Math.min(4, Math.max(2, H - 18 - bh));

  c.save();
  roundBox(c, bx, by, bw, bh, 6);
  c.fillStyle = cssVar("--panel");
  c.fill();
  c.strokeStyle = cssVar("--border");
  c.lineWidth = 1;
  c.stroke();
  c.clip();
  c.textAlign = "left";
  c.textBaseline = "top";
  lines.forEach((ln, idx) => {
    c.font = ln.bold ? "600 11px " + sans : "11px " + mono;
    c.fillStyle = ln.color ?? cssVar("--fg");
    c.fillText(ln.text, bx + px, by + py + idx * lineH);
  });
  c.restore();
}

/** Y-axis label, right-aligned 4 px left of the plot so it never touches the lines. */
export function axisLabel(c: CanvasRenderingContext2D, text: string, left: number, y: number): void {
  const a = c.textAlign;
  c.textAlign = "right";
  c.fillText(text, left - 4, y);
  c.textAlign = a;
}
