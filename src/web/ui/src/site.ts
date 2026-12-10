// Site plan as a status map: building switcher, a side view of the building (floors stacked,
// one cell per flat) and the selected flat drawn in detail with walls, doors, vertical neighbors,
// and adjacent-floor overlay.
// SVG parts: site_draw.ts; pan and zoom: site_zoom.ts; live RF matches: site_live.ts.

import type { AreaView } from "./api/AreaView.js";
import type { BuildingView } from "./api/BuildingView.js";
import type { PointView } from "./api/PointView.js";
import type { UnitView } from "./api/UnitView.js";
import type { VerticalNeighbor } from "./api/VerticalNeighbor.js";
import type { WallMaterial } from "./api/WallMaterial.js";
import { fetchSessions, fetchSite } from "./client.js";
import { byId, el, sv } from "./dom.js";
import {
  availTone, dropsTone, planItem, pointClass, pointLabel, progressText,
  resultText, sessionList, statusChip, statusText,
} from "./points.js";
import { renderSessionList } from "./sessions.js";
import { ADJ_FLOORS, COLOR_MODES, bus, oneOf, state } from "./state.js";
import { type MsgKey, t, tDyn } from "./i18n.js";
import { maskedMac } from "./mac.js";
import { tip } from "./tips.js";
import { appendAdjOverlay, appendDoor, appendRfRay, floorName, pointShape } from "./site_draw.js";
import { pointInPoly, polyPoints } from "./site_geom.js";
import { liveBssidMap, pointMatches } from "./site_live.js";
import { limitVars } from "./status.js";
import { type ZoomBox, boxStr, wireMapPanZoom, zoomFor } from "./site_zoom.js";

const WALL_LOSS: { readonly [M in WallMaterial]: MsgKey } = {
  concrete: "wall.concrete",
  brick: "wall.brick",
  drywall: "wall.drywall",
  glass: "wall.glass",
  wood: "wall.wood",
};


/** Enter and Space activate a focusable SVG shape like a button. */
function keyActivate(fn: () => void): (ev: Event) => void {
  return (ev: Event) => {
    if (ev instanceof KeyboardEvent && (ev.key === "Enter" || ev.key === " ")) {
      ev.preventDefault();
      fn();
    }
  };
}

function allUnits(b: BuildingView): UnitView[] {
  return [...b.floors].sort((x, y) => x.floor - y.floor).flatMap((f) => f.units);
}

/** Building and flat of a point id (`B1/F2/R3` -> `B1`, `B1/F2`). */
function unitOf(point: string | null | undefined): [string, string] | null {
  const parts = (point ?? "").split("/");
  return parts.length >= 3 && parts[0] && parts[1] ? [parts[0], parts[0] + "/" + parts[1]] : null;
}

const UNIT_RANK: { readonly [k: string]: number } = { "st-none": 0, "st-todo": 1, "st-done": 2, "st-partial": 3, "st-active": 4, "res-none": 0, "res-ok": 1, "res-warn": 2, "res-bad": 3 };

function unitClass(u: UnitView): string {
  const items = (state.plan?.items ?? []).filter((i) => i.point.startsWith(u.full_id + "/"));
  if (state.colorMode !== "status") {
    let best = "res-none";
    for (const i of items) {
      const t = state.colorMode === "availability" ? availTone(i.availability_pct) : dropsTone(i.drops_per_h);
      const c = "res-" + (t ?? "none");
      if ((UNIT_RANK[c] ?? 0) > (UNIT_RANK[best] ?? 0)) best = c;
    }
    return best;
  }
  if (items.some((i) => i.status === "active")) return "st-active";
  const planned = items.filter((i) => i.planned);
  if (planned.length && planned.every((i) => i.status === "done")) return "st-done";
  if (items.some((i) => i.measured_s > 0)) return "st-partial";
  return planned.length ? "st-todo" : "st-none";
}

function unitSummary(u: UnitView): string {
  const items = (state.plan?.items ?? []).filter((i) => i.point.startsWith(u.full_id + "/"));
  const planned = items.filter((i) => i.planned);
  const parts: string[] = [];
  if (items.some((i) => i.status === "active")) parts.push(t("plan.active"));
  if (planned.length) parts.push(t("map.unit_done", { a: planned.filter((i) => i.status === "done").length, b: planned.length }));
  else if (items.length) parts.push(t("map.unit_measured", { n: items.length }));
  return parts.join(" · ");
}

function renderBuildingButtons(site: readonly BuildingView[]): void {
  byId("site-buildings").replaceChildren(...site.map((b) => el("button", {
    type: "button",
    class: b.id === state.building ? "on" : "",
    "aria-pressed": b.id === state.building ? "true" : "false",
    text: b.name,
    onclick: () => { state.building = b.id; state.unit = null; renderSite(); },
  })));
}

/** Side view: top floor first, one button per flat; highlights vertical stack peers. */
function renderBuildingView(b: BuildingView): void {
  const selUnit = allUnits(b).find((u) => u.full_id === state.unit) ?? null;
  const floors = [...b.floors].sort((x, y) => y.floor - x.floor);
  byId("site-building").replaceChildren(...floors.map((f) => el("div", { class: "bv-floor" },
    el("div", { class: "bv-label small muted", text: floorName(f.floor) }),
    el("div", { class: "bv-units" }, ...[...f.units].sort((x, y) => x.x - y.x).map((u) => {
      const sel = u.full_id === state.unit;
      const inStack = selUnit !== null && !sel && u.x < selUnit.x + selUnit.width_m - 0.1 && u.x + u.width_m > selUnit.x + 0.1;
      const summary = unitSummary(u);
      return el("button", {
        type: "button",
        class: "bv-unit " + unitClass(u) + (sel ? " sel" : inStack ? " stack-rel" : ""),
        "aria-pressed": sel ? "true" : "false",
        "aria-label": u.label + (summary ? ", " + summary : "") + (sel ? ", " + t("map.shown") : inStack ? ", " + t("map.stacked") : ""),
        onclick: () => { state.unit = u.full_id; renderSite(); },
      }, el("span", { class: "bv-name", text: u.label }), summary ? el("span", { class: "bv-sum", text: summary }) : null);
    })))));
}

function renderLegend(): void {
  const lim = limitVars();
  const sw = (cls: string, text: string): HTMLElement => el("span", null, el("i", { class: "sw-room " + cls }), text);
  const items = state.colorMode === "status"
    ? [sw("st-none", t("plan.not_planned")), sw("st-todo", statusText("todo")), sw("st-active", statusText("active")), sw("st-partial", statusText("partial")), sw("st-done", statusText("done"))]
    : state.colorMode === "availability"
      ? [sw("res-ok", "≥ " + lim.avail_good + " %"), sw("res-warn", "≥ " + lim.avail_poor + " %"), sw("res-bad", "< " + lim.avail_poor + " %"), sw("res-none", t("plan.no_result"))]
      : [sw("res-ok", t("map.lt_drops", { n: lim.drops_noticeable })), sw("res-warn", t("map.lt_drops", { n: lim.drops_bad })), sw("res-bad", t("map.ge_drops", { n: lim.drops_bad })), sw("res-none", t("plan.no_result"))];
  byId("site-legend").replaceChildren(
    ...items,
    el("span", null, el("i", { class: "ico-diamond" }), t("pk.router")),
    el("span", null, el("i", { class: "ico-sq" }), t("pk.ap")),
    el("span", null, el("i", { class: "ico-tri" }), t("pk.booster")),
    el("span", null, el("i", { class: "ico-dot" }), t("pk.probe")),
    el("span", { class: "tip-lbl" }, el("i", { class: "sw-wall concrete" }), t("wm.concrete"), el("i", { class: "sw-wall brick" }), t("wm.brick"), el("i", { class: "sw-wall drywall" }), t("wm.drywall"), tip("walls")),
  );
  for (const b of byId("site-color").querySelectorAll<HTMLButtonElement>("button")) {
    const on = b.dataset["c"] === state.colorMode;
    b.classList.toggle("on", on);
    b.setAttribute("aria-pressed", on ? "true" : "false");
  }
  for (const b of byId("site-adj").querySelectorAll<HTMLButtonElement>("button")) {
    const on = b.dataset["adj"] === state.adjFloor;
    b.classList.toggle("on", on);
    b.setAttribute("aria-pressed", on ? "true" : "false");
  }
}

/** The selected flat in detail. */
function renderUnit(b: BuildingView, u: UnitView, floor: number): void {
  const liveMap = liveBssidMap();
  const pad = 0.45, top = 0.35;
  const base: ZoomBox = { x: u.x - pad, y: u.y - top, w: u.width_m + 2 * pad, h: u.depth_m + top + pad };
  const zoomBox = zoomFor(u.full_id);
  const svg = sv("svg", {
    class: "plan",
    viewBox: boxStr(zoomBox ?? base),
    role: "group",
    "aria-label": b.name + ", " + u.label + ", " + floorName(floor),
  });
  const defs = sv("defs");
  const pat = sv("pattern", { id: "hatch", width: 0.5, height: 0.5, patternUnits: "userSpaceOnUse", patternTransform: "rotate(45)" });
  pat.append(sv("line", { x1: 0, y1: 0, x2: 0, y2: 0.5, class: "hatch-line" }));
  defs.append(pat);
  svg.append(defs);

  for (const r of u.rooms) {
    const rid = r.full_id ?? "";
    const it = planItem(rid);
    const pick = (): void => selectPoint(rid, r.name, null, r);
    const desc = r.name + ", " + (it ? resultText(it) : state.colorMode === "status" ? t("plan.not_planned") : t("plan.no_result"));
    const poly = sv("polygon", {
      points: polyPoints(r.poly),
      class: ["room", pointClass(rid), state.selected === rid ? "sel" : ""].join(" ").trim(),
      tabindex: 0,
      role: "button",
      "aria-label": desc,
      onclick: pick,
      onkeydown: keyActivate(pick),
    });
    poly.append(sv("title", { text: rid + " · " + desc }));
    svg.append(poly);
    svg.append(sv("text", { x: r.centroid[0], y: r.centroid[1] - 0.2, class: "room-name", text: r.name }));
    svg.append(sv("text", { x: r.centroid[0], y: r.centroid[1] + 0.25, class: "room-sub", text: it ? (state.colorMode === "status" ? progressText(it) : resultText(it)) : (r.id ?? "") }));
  }

  for (const fx of u.fixed) {
    const poly = sv("polygon", { points: polyPoints(fx.poly), class: "fixed" });
    poly.append(sv("title", { text: fx.name + " (" + t("map.not_tested") + ")" }));
    svg.append(poly);
    svg.append(sv("text", { x: fx.centroid[0], y: fx.centroid[1], class: "room-sub", text: fx.name }));
  }

  svg.append(sv("rect", { x: u.x, y: u.y, width: u.width_m, height: u.depth_m, class: "unit-outline" }));

  for (const w of u.walls) {
    const ln = sv("line", {
      x1: w.from[0], y1: w.from[1], x2: w.to[0], y2: w.to[1],
      class: "wall wall-" + w.material,
    });
    ln.append(sv("title", { text: t(WALL_LOSS[w.material]) + (w.thickness_cm !== undefined ? " · " + w.thickness_cm + " cm" : "") }));
    svg.append(ln);
  }
  for (const d of u.doors) appendDoor(svg, d);

  appendAdjOverlay(svg, b, u, floor);

  for (const p of u.points) {
    const hits = pointMatches(p, liveMap);
    const isConn = hits.some((h) => h.connected);
    const liveCls = isConn ? " live-conn" : hits.length ? " live-seen" : "";
    const measured = planItem(p.full_id);
    const cls = "pt " + p.kind + (measured ? " " + pointClass(p.full_id) : "") + liveCls;
    const hostRoom = u.rooms.find((r) => pointInPoly(r.poly, p.at)) ?? null;
    const pick = (): void => selectPoint(p.full_id, p.name, p, hostRoom);
    const shape = pointShape(p, cls, pick);
    shape.setAttribute("tabindex", "0");
    shape.setAttribute("role", "button");
    shape.setAttribute("aria-label", p.name + " (" + tDyn("pk." + p.kind, p.kind) + ")");
    shape.addEventListener("keydown", keyActivate(pick));
    let title = p.full_id + " · " + p.name;
    const best = hits[0];
    if (best) {
      const sig = best.sig ?? best.b?.signal_dbm;
      title += " · " + t("map.live") + (sig !== undefined ? " " + Math.round(sig) + " dBm" : "") + (best.ch ? " ch " + best.ch : "");
    }
    shape.append(sv("title", { text: title }));
    svg.append(shape);
    if (isConn) svg.append(sv("circle", { cx: p.at[0], cy: p.at[1], r: 0.42, class: "cur live" }));
    if (state.site?.current_point === p.full_id) svg.append(sv("circle", { cx: p.at[0], cy: p.at[1], r: 0.5, class: "cur" }));
  }
  appendRfRay(svg, u);
  const title = b.name + " · " + u.label + " · " + floorName(floor);
  const fitBtn = el("button", { type: "button", text: t("map.zoom_fit"), "aria-label": t("map.zoom_fit") });
  const zoomCtl = wireMapPanZoom(svg, base, fitBtn);
  const outBtn = el("button", { type: "button", text: "\u2212", "aria-label": t("map.zoom_out"), onclick: () => zoomCtl.stepZoom(1 / 0.75) });
  fitBtn.addEventListener("click", () => zoomCtl.applyZoom(null));
  const inBtn = el("button", { type: "button", text: "+", "aria-label": t("map.zoom_in"), onclick: () => zoomCtl.stepZoom(0.75) });
  const head = el("div", { class: "floor-head" },
    el("span", { class: "floor-title", text: title }),
    el("div", { class: "seg map-zoom", role: "group", "aria-label": t("map.zoom_fit") }, outBtn, fitBtn, inBtn));
  byId("site").replaceChildren(el("div", { class: "floor" }, head, svg));
}

export function renderSite(): void {
  const site = state.site;
  if (!site) return;
  byId("site-panel").hidden = false;
  byId("map-workspace").classList.remove("no-site");
  const cur = unitOf(site.current_point);
  if (!state.building || !site.buildings.some((b) => b.id === state.building)) {
    state.building = (site.buildings.find((b) => b.id === cur?.[0]) ?? site.buildings[0])?.id ?? null;
  }
  renderBuildingButtons(site.buildings);
  renderLegend();
  const b = site.buildings.find((x) => x.id === state.building);
  if (!b) {
    byId("site-building").replaceChildren();
    byId("site").replaceChildren(el("div", { class: "empty", text: t("map.no_buildings") }));
    return;
  }
  const units = allUnits(b);
  if (!state.unit || !units.some((u) => u.full_id === state.unit)) {
    state.unit = (units.find((u) => u.full_id === cur?.[1]) ?? units[0])?.full_id ?? null;
  }
  renderBuildingView(b);
  const f = b.floors.find((fl) => fl.units.some((u) => u.full_id === state.unit));
  const u = f?.units.find((x) => x.full_id === state.unit);
  if (f && u) renderUnit(b, u, f.floor);
  else byId("site").replaceChildren(el("div", { class: "empty", text: t("map.no_flats") }));
}

function neighborRow(arrow: string, list: readonly VerticalNeighbor[]): HTMLElement | null {
  if (!list.length) return null;
  const btns = list.map((n) => {
    const it = planItem(n.point);
    const sub = n.kind === "room" && it ? " · " + resultText(it) : n.kind !== "room" ? " (" + n.kind + ")" : "";
    return el("button", {
      type: "button",
      class: "ctrl vstack-btn",
      text: n.unit_label + " · " + n.name + sub,
      onclick: () => focusPoint(n.point),
    });
  });
  return el("div", { class: "vstack-row" }, el("span", { class: "small muted", text: arrow }), ...btns);
}

function selectPoint(id: string, name: string, pt: PointView | null, area: AreaView | null): void {
  state.selected = id;
  renderSite();
  const box = byId("site-info");
  const extra: HTMLElement[] = [];
  if (pt) {
    const macs = [pt.mac, ...(pt.bssids ?? [])].filter((m): m is string => Boolean(m));
    extra.push(el("div", { class: "small muted row-wrap" },
      el("span", { text: tDyn("pk." + pt.kind, pt.kind) }),
      ...macs.map((m) => maskedMac(m)),
      pt.notes ? el("span", { text: pt.notes }) : null));
    for (const h of pointMatches(pt, liveBssidMap())) {
      const sig = h.sig ?? h.b?.signal_dbm;
      extra.push(el("div", {
        class: "small",
        text: t("map.live_rf") + ": " + t(h.connected ? "bss.connected" : "map.seen") +
          (sig !== undefined ? " · " + Math.round(sig) + " dBm" : "") +
          (h.ch ? " · ch " + h.ch : "") +
          (h.b?.width_mhz ? " / " + h.b.width_mhz + " MHz" : ""),
      }));
    }
  }
  const vRows = [
    neighborRow("↑ " + t("map.above"), area?.above ?? []),
    neighborRow("↓ " + t("map.below"), area?.below ?? []),
  ].filter((x): x is HTMLElement => x !== null);
  const vstack = vRows.length ? el("div", { class: "vstack" }, ...vRows) : null;
  if (area?.rf) {
    extra.push(el("div", { class: "rf-box" },
      el("strong", { text: t("map.rf_title", { loss: area.rf.obstacle_loss_db.toFixed(0) }) }),
      el("span", {
        text: t("map.rf_est", {
          router: pointLabel(area.rf.router_point),
          dist: area.rf.distance_m.toFixed(1),
          walls: area.rf.walls_crossed,
          floors: area.rf.floors_crossed,
        }),
      })));
  }

  const it = planItem(id);
  const head = el("h3", { text: (it ? pointLabel(id) : name) });
  const facts = el("div", { class: "row-wrap" },
    el("span", { class: "mono small muted", text: id }),
    it ? statusChip(it.status) : el("span", { class: "pill small neutral", text: t("plan.not_planned") }),
    it ? el("span", { class: "small", text: progressText(it) }) : null,
    it?.note ? el("span", { class: "small note", text: it.note }) : null);
  const actions: HTMLElement[] = [];
  if (state.control?.enabled && state.control.point !== id && (!pt || pt.kind === "probe" || pt.kind === "other")) {
    actions.push(el("button", {
      type: "button",
      class: "ctrl primary",
      text: t("map.measure_next"),
      onclick: () => bus.dispatchEvent(new CustomEvent<string>("pick-point", { detail: id })),
    }));
  }
  box.replaceChildren(head, facts, ...extra, ...(vstack ? [vstack] : []), ...actions, el("h4", { text: t("map.sessions_here") }), ...sessionList(id));
}

/** Shows a point on the map (from the plan list or vertical stack): its building, flat and sessions. */
/** Re-draws the selected point's details (after a language change). */
export function refreshSelection(): void {
  if (state.selected) focusPoint(state.selected, false);
}

export function focusPoint(point: string, scroll = true): boolean {
  const site = state.site;
  const where = unitOf(point);
  if (!site || !where) return false;
  const b = site.buildings.find((x) => x.id === where[0]);
  const u = b ? allUnits(b).find((x) => x.full_id === where[1]) : undefined;
  if (!u) return false;
  state.building = where[0];
  state.unit = where[1];
  const room = u.rooms.find((r) => r.full_id === point) ?? null;
  const pt = u.points.find((p) => p.full_id === point) ?? null;
  selectPoint(point, room?.name ?? pt?.name ?? point, pt, room);
  if (scroll && window.innerWidth < 960) byId("site-panel").scrollIntoView({ behavior: "smooth", block: "start" });
  return true;
}

export function initSiteControls(): void {
  for (const b of byId("site-color").querySelectorAll<HTMLButtonElement>("button")) {
    b.addEventListener("click", () => {
      const c = b.dataset["c"];
      if (!oneOf(COLOR_MODES, c)) return;
      state.colorMode = c;
      renderSite();
    });
  }
  for (const b of byId("site-adj").querySelectorAll<HTMLButtonElement>("button")) {
    b.addEventListener("click", () => {
      const adj = b.dataset["adj"];
      if (!oneOf(ADJ_FLOORS, adj)) return;
      state.adjFloor = adj;
      renderSite();
    });
  }
}

export async function loadSite(): Promise<void> {
  const r = await fetchSite();
  if (!r) {
    byId("site-panel").hidden = true;
    byId("map-workspace").classList.add("no-site");
    return;
  }
  state.site = r;
  renderSite();
}

export async function loadSessions(): Promise<void> {
  const r = await fetchSessions();
  if (r) {
    state.sessions = r.sessions;
    state.sessionsLoaded = true;
    renderSessionList();
    if (state.site) renderSite();
    bus.dispatchEvent(new Event("sessions-loaded"));
  }
}
