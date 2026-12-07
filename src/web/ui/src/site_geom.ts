// Plane geometry of the site plan: segment crossing, polygon test and SVG point lists.

/** Crossing point of segments a–b and c–d, or null. */
export function segHit(a: readonly [number, number], b: readonly [number, number], c: readonly [number, number], d: readonly [number, number]): [number, number] | null {
  const r = [b[0] - a[0], b[1] - a[1]];
  const q = [d[0] - c[0], d[1] - c[1]];
  const den = (r[0] ?? 0) * (q[1] ?? 0) - (r[1] ?? 0) * (q[0] ?? 0);
  if (Math.abs(den) < 1e-9) return null;
  const tt = ((c[0] - a[0]) * (q[1] ?? 0) - (c[1] - a[1]) * (q[0] ?? 0)) / den;
  const uu = ((c[0] - a[0]) * (r[1] ?? 0) - (c[1] - a[1]) * (r[0] ?? 0)) / den;
  if (tt <= 0.01 || tt >= 0.99 || uu < 0 || uu > 1) return null;
  return [a[0] + tt * (r[0] ?? 0), a[1] + tt * (r[1] ?? 0)];
}

export const polyPoints = (poly: readonly (readonly [number, number])[]): string => poly.map((p) => p.join(",")).join(" ");

export function pointInPoly(poly: readonly (readonly [number, number])[], p: readonly [number, number]): boolean {
  let inside = false;
  for (let i = 0, j = poly.length - 1; i < poly.length; j = i++) {
    const a = poly[i];
    const b = poly[j];
    if (!a || !b) continue;
    if ((a[1] > p[1]) !== (b[1] > p[1]) && p[0] < ((b[0] - a[0]) * (p[1] - a[1])) / (b[1] - a[1]) + a[0]) {
      inside = !inside;
    }
  }
  return inside;
}
