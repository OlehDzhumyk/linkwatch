// SVG parts of the flat plan: point shapes, doors, the adjacent-floor overlay and the RF ray.

import type { BuildingView } from "./api/BuildingView.js";
import type { DoorView } from "./api/DoorView.js";
import type { PointView } from "./api/PointView.js";
import type { UnitView } from "./api/UnitView.js";
import { sv } from "./dom.js";
import { t } from "./i18n.js";
import { polyPoints, segHit } from "./site_geom.js";
import { state } from "./state.js";

/** Floor name: "Ground floor" for 0, else "Floor n". */
export function floorName(n: number): string {
  // `n` counts from 0 (ground). EN says "Ground floor", "Floor 1"; UK counts from 1, so
  // locales get both numbers (`n` and `n1`).
  return n === 0 ? t("map.ground") : t("map.floor_n", { n, n1: n + 1 });
}

export function pointShape(p: PointView, cls: string, onClick: (() => void) | null): SVGElement {
  const [x, y] = p.at;
  const attrs = onClick ? { onclick: onClick } : {};
  if (p.kind === "router") {
    return sv("rect", { x: x - 0.22, y: y - 0.22, width: 0.44, height: 0.44, class: cls, transform: "rotate(45 " + x + " " + y + ")", ...attrs });
  }
  if (p.kind === "ap") {
    return sv("rect", { x: x - 0.22, y: y - 0.22, width: 0.44, height: 0.44, rx: 0.08, class: cls, ...attrs });
  }
  if (p.kind === "booster") {
    const pts = [[x, y - 0.28], [x + 0.26, y + 0.2], [x - 0.26, y + 0.2]].map((q) => q.join(",")).join(" ");
    return sv("polygon", { points: pts, class: cls, ...attrs });
  }
  return sv("circle", { cx: x, cy: y, r: p.kind === "probe" ? 0.25 : 0.21, class: cls, ...attrs });
}

export function appendDoor(svg: SVGSVGElement, d: DoorView): void {
  const [x1, y1] = d.from;
  const [x2, y2] = d.to;
  const dx = x2 - x1;
  const dy = y2 - y1;
  const len = Math.hypot(dx, dy);
  if (len <= 1e-4) return;

  const kindCls = " door-" + d.kind;
  svg.append(sv("line", { x1, y1, x2, y2, class: "door-gap" }));

  if (d.swing === "sliding") {
    const ux = (-dy / len) * 0.06;
    const uy = (dx / len) * 0.06;
    svg.append(sv("line", { x1: x1 + ux, y1: y1 + uy, x2: x2 + ux, y2: y2 + uy, class: "door-leaf" + kindCls }));
    svg.append(sv("line", { x1: x1 - ux, y1: y1 - uy, x2: x2 - ux, y2: y2 - uy, class: "door-leaf" + kindCls }));
  } else if (d.swing === "double") {
    const hx = dx / 2;
    const hy = dy / 2;
    const hr = len / 2;
    const o1x = x1 + hy;
    const o1y = y1 - hx;
    const o2x = x2 + hy;
    const o2y = y2 - hx;
    const mx = (x1 + x2) / 2;
    const my = (y1 + y2) / 2;
    svg.append(sv("path", { d: `M ${mx} ${my} A ${hr} ${hr} 0 0 0 ${o1x} ${o1y}`, class: "door-arc" + kindCls }));
    svg.append(sv("path", { d: `M ${mx} ${my} A ${hr} ${hr} 0 0 1 ${o2x} ${o2y}`, class: "door-arc" + kindCls }));
    svg.append(sv("line", { x1, y1, x2: o1x, y2: o1y, class: "door-leaf" + kindCls }));
    svg.append(sv("line", { x1: x2, y1: y2, x2: o2x, y2: o2y, class: "door-leaf" + kindCls }));
  } else {
    const open = d.swing === "left" ? [x1 + dy, y1 - dx] : [x1 - dy, y1 + dx];
    const sweep = d.swing === "left" ? 0 : 1;
    svg.append(sv("path", { d: `M ${x2} ${y2} A ${len} ${len} 0 0 ${sweep} ${open[0]} ${open[1]}`, class: "door-arc" + kindCls }));
    svg.append(sv("line", { x1, y1, x2: open[0], y2: open[1], class: "door-leaf" + kindCls }));
  }

  const label = d.label ?? (d.kind === "exit" ? t("map.exit") : null);
  if (label) {
    const mx = (x1 + x2) / 2;
    const my = (y1 + y2) / 2;
    const ox = d.swing === "left" ? dy / len : -dy / len;
    const oy = d.swing === "left" ? -dx / len : dx / len;
    svg.append(sv("text", { x: mx + ox * 0.52, y: my + oy * 0.52, class: "door-lbl" + kindCls, text: label }));
  }
}

export function appendAdjOverlay(svg: SVGSVGElement, b: BuildingView, u: UnitView, floor: number): void {
  if (state.adjFloor === "off") return;
  const targetFloor = state.adjFloor === "above" ? floor + 1 : floor - 1;
  const fl = b.floors.find((x) => x.floor === targetFloor);
  if (!fl) return;
  const prefix = (state.adjFloor === "above" ? "↑ " : "↓ ") + floorName(targetFloor);
  for (const adj of fl.units) {
    if (adj.x >= u.x + u.width_m || adj.x + adj.width_m <= u.x || adj.y >= u.y + u.depth_m || adj.y + adj.depth_m <= u.y) {
      continue;
    }
    for (const r of adj.rooms) {
      svg.append(sv("polygon", { points: polyPoints(r.poly), class: "ghost-room" }));
    }
    for (const p of adj.points) {
      if (p.kind !== "router" && p.kind !== "ap" && p.kind !== "booster") continue;
      const g = pointShape(p, "ghost-pt " + p.kind, null);
      svg.append(g);
      svg.append(sv("text", { x: p.at[0], y: p.at[1] - 0.36, class: "ghost-lbl", text: prefix + ": " + p.name }));
    }
  }
}

/** Line from the router to the selected room, with marks where it crosses walls (RF estimate). */
export function appendRfRay(svg: SVGSVGElement, u: UnitView): void {
  const room = u.rooms.find((r) => r.full_id === state.selected);
  const rf = room?.rf;
  if (!room || !rf) return;
  const router = u.points.find((p) => p.full_id === rf.router_point);
  if (!router) return;
  const a = router.at;
  const b = room.centroid;
  // The ray goes under the room names (inserted before the first label), the wall marks and
  // the dB label on top. The label sits next to the router, away from the room text.
  svg.append(sv("line", { x1: a[0], y1: a[1], x2: b[0], y2: b[1], class: "rf-ray" }));
  // Room names go back on top of the ray (they have a halo, so the line passes under them).
  for (const tx of svg.querySelectorAll("text.room-name, text.room-sub")) svg.append(tx);
  for (const w of u.walls) {
    const hit = segHit(a, b, w.from, w.to);
    if (hit) svg.append(sv("circle", { cx: hit[0], cy: hit[1], r: 0.11, class: "rf-hit" }));
  }
  const len = Math.hypot(b[0] - a[0], b[1] - a[1]) || 1;
  const k = Math.min(0.9, 1.4 / len);
  const nx = -(b[1] - a[1]) / len;
  const ny = (b[0] - a[0]) / len;
  svg.append(sv("text", {
    x: a[0] + (b[0] - a[0]) * k + nx * 0.35,
    y: a[1] + (b[1] - a[1]) * k + ny * 0.35,
    class: "rf-lbl",
    text: "≈ " + rf.obstacle_loss_db.toFixed(0) + " dB",
  }));
}
