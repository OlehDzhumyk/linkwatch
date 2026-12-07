// Pan and zoom of the flat plan: mouse wheel, drag, pinch, and the zoom box kept while the
// same flat stays shown.

/** Floor-plan pan/zoom box for the currently displayed flat (`null` = fit whole unit). */
export interface ZoomBox {
  x: number;
  y: number;
  w: number;
  h: number;
}

let zoomUnitId: string | null = null;
let zoomBox: ZoomBox | null = null;

function clampZoom(z: ZoomBox, base: ZoomBox): ZoomBox {
  const w = Math.max(base.w / 4, Math.min(base.w, z.w));
  const h = Math.max(base.h / 4, Math.min(base.h, z.h));
  const x = Math.max(base.x, Math.min(base.x + base.w - w, z.x));
  const y = Math.max(base.y, Math.min(base.y + base.h - h, z.y));
  return { x, y, w, h };
}

const isZoomed = (z: ZoomBox, base: ZoomBox): boolean => z.w < base.w - 1e-3;
export const boxStr = (z: ZoomBox): string => [z.x, z.y, z.w, z.h].map((v) => v.toFixed(3)).join(" ");

/** The zoom box for `unitId`; a different flat than last time starts unzoomed. */
export function zoomFor(unitId: string): ZoomBox | null {
  if (zoomUnitId !== unitId) {
    zoomUnitId = unitId;
    zoomBox = null;
  }
  return zoomBox;
}

export function wireMapPanZoom(
  svg: SVGSVGElement,
  base: ZoomBox,
  fitBtn: HTMLButtonElement,
): { applyZoom: (next: ZoomBox | null) => void; stepZoom: (factor: number, fx?: number, fy?: number) => void } {
  const applyZoom = (next: ZoomBox | null): void => {
    const clamped = next ? clampZoom(next, base) : null;
    zoomBox = clamped && isZoomed(clamped, base) ? clamped : null;
    const cur = zoomBox ?? base;
    svg.setAttribute("viewBox", boxStr(cur));
    const zoomed = zoomBox !== null;
    svg.classList.toggle("zoomed", zoomed);
    fitBtn.disabled = !zoomed;
  };

  const stepZoom = (factor: number, fx = 0.5, fy = 0.5): void => {
    const cur = zoomBox ?? base;
    const nw = cur.w * factor;
    const nh = cur.h * factor;
    if (nw >= base.w - 1e-3) {
      applyZoom(null);
      return;
    }
    const ax = cur.x + cur.w * fx;
    const ay = cur.y + cur.h * fy;
    applyZoom({ x: ax - nw * fx, y: ay - nh * fy, w: nw, h: nh });
  };

  const pointers = new Map<number, { x: number; y: number }>();
  let panAnchor: { x: number; y: number; box: ZoomBox; moved: boolean } | null = null;
  let pinchDist = 0;
  let suppressClick = false;

  svg.addEventListener("click", (ev) => {
    if (suppressClick) {
      suppressClick = false;
      ev.stopPropagation();
      ev.preventDefault();
    }
  }, true);

  svg.addEventListener("pointerdown", (ev) => {
    if (ev.button !== 0 && ev.pointerType === "mouse") return;
    pointers.set(ev.pointerId, { x: ev.clientX, y: ev.clientY });
    if (pointers.size === 2) {
      const pts = [...pointers.values()];
      if (pts[0] && pts[1]) pinchDist = Math.hypot(pts[1].x - pts[0].x, pts[1].y - pts[0].y);
      panAnchor = null;
    } else if (pointers.size === 1 && zoomBox) {
      panAnchor = { x: ev.clientX, y: ev.clientY, box: zoomBox, moved: false };
    }
  });

  svg.addEventListener("pointermove", (ev) => {
    if (!pointers.has(ev.pointerId)) return;
    pointers.set(ev.pointerId, { x: ev.clientX, y: ev.clientY });
    const rect = svg.getBoundingClientRect();
    if (!rect.width || !rect.height) return;
    if (pointers.size === 2 && pinchDist > 0) {
      const pts = [...pointers.values()];
      const p0 = pts[0], p1 = pts[1];
      if (!p0 || !p1) return;
      const d = Math.hypot(p1.x - p0.x, p1.y - p0.y);
      if (d > 4) {
        const fx = ((p0.x + p1.x) / 2 - rect.left) / rect.width;
        const fy = ((p0.y + p1.y) / 2 - rect.top) / rect.height;
        stepZoom(pinchDist / d, Math.max(0, Math.min(1, fx)), Math.max(0, Math.min(1, fy)));
        pinchDist = d;
        suppressClick = true;
      }
      return;
    }
    if (panAnchor && zoomBox) {
      const dx = ev.clientX - panAnchor.x;
      const dy = ev.clientY - panAnchor.y;
      if (!panAnchor.moved && Math.hypot(dx, dy) >= 6) {
        panAnchor.moved = true;
        suppressClick = true;
        svg.classList.add("panning");
      }
      if (panAnchor.moved) {
        applyZoom({
          x: panAnchor.box.x - (dx / rect.width) * panAnchor.box.w,
          y: panAnchor.box.y - (dy / rect.height) * panAnchor.box.h,
          w: panAnchor.box.w,
          h: panAnchor.box.h,
        });
      }
    }
  });

  const endPointer = (ev: PointerEvent): void => {
    pointers.delete(ev.pointerId);
    if (pointers.size < 2) pinchDist = 0;
    if (pointers.size === 0) {
      panAnchor = null;
      svg.classList.remove("panning");
    }
  };
  svg.addEventListener("pointerup", endPointer);
  svg.addEventListener("pointercancel", endPointer);

  svg.addEventListener("wheel", (ev) => {
    if (!ev.ctrlKey && !zoomBox) return;
    ev.preventDefault();
    const rect = svg.getBoundingClientRect();
    const fx = rect.width ? (ev.clientX - rect.left) / rect.width : 0.5;
    const fy = rect.height ? (ev.clientY - rect.top) / rect.height : 0.5;
    stepZoom(ev.deltaY < 0 ? 0.82 : 1 / 0.82, Math.max(0, Math.min(1, fx)), Math.max(0, Math.min(1, fy)));
  }, { passive: false });

  applyZoom(zoomBox);
  return { applyZoom, stepZoom };
}
