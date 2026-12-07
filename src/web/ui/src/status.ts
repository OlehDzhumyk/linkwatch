// One table of thresholds for every colour the UI gives a number. The ⓘ tips describe the
// same limits, so the colour and the explanation always agree. The limits that the colours
// and tips use come from the server (`GET /api/limits`, the Rust constants): until they
// arrive, a number gets no tone and a text shows "…" in place of the limit.

import type { Limits } from "./api/Limits.js";
import type { Tone } from "./format.js";

type Good = Exclude<Tone, "neutral" | "info">;

const valid = (v: number | null | undefined): v is number => v !== null && v !== undefined && isFinite(v);

let limits: Limits | null = null;

export const hasLimits = (): boolean => limits !== null;

export function setLimits(l: Limits): void {
  limits = l;
}

/** The limits as the `{…}` values of tip, legend and advice texts (with a true minus sign). */
export function limitVars(): Readonly<Record<string, string>> {
  const num = (v: number | undefined): string => (v === undefined ? "…" : String(v).replace("-", "−"));
  return {
    avail_good: num(limits?.avail_good_pct),
    avail_poor: num(limits?.avail_poor_pct),
    avail_poor_1: limits ? limits.avail_poor_pct.toFixed(1) : "…",
    sig_good: num(limits?.signal_good_dbm),
    sig_weak: num(limits?.signal_weak_dbm),
    busy_crowded: num(limits?.busy_crowded_pct),
    busy_congested: num(limits?.busy_congested_pct),
    drops_noticeable: num(limits?.drops_noticeable_per_h),
    drops_bad: num(limits?.drops_bad_per_h),
  };
}

/** Availability: from the good limit good, from the poor limit some problems, else bad. */
export function availTone(a: number | null | undefined): Good | null {
  if (!limits || !valid(a)) return null;
  return a >= limits.avail_good_pct ? "ok" : a >= limits.avail_poor_pct ? "warn" : "bad";
}

/** Drops per hour: below the noticeable limit good, below the bad limit some problems, else bad. */
export function dropsTone(d: number | null | undefined): Good | null {
  if (!limits || !valid(d)) return null;
  return d < limits.drops_noticeable_per_h ? "ok" : d < limits.drops_bad_per_h ? "warn" : "bad";
}

/** Wi-Fi signal: from the good limit good, above the weak limit usable, else weak (the weak
 * limit itself is weak, as in `lw_model::limits::is_weak_signal`). */
export function sigTone(dbm: number | null | undefined): Good | null {
  if (!limits || !valid(dbm)) return null;
  return dbm >= limits.signal_good_dbm ? "ok" : dbm > limits.signal_weak_dbm ? "warn" : "bad";
}

/** Channel airtime busy: below the crowded limit good, below the congested limit crowded,
 * else congested. */
export function busyTone(p: number | null | undefined): Good | null {
  if (!limits || !valid(p)) return null;
  return p < limits.busy_crowded_pct ? "ok" : p < limits.busy_congested_pct ? "warn" : "bad";
}

/** Incident count of a session: none good, only micro-drops some problems, else bad. */
export function incidentsTone(network: number, micro: number): Good | null {
  if (network > 0) return "bad";
  if (!limits) return null;
  return micro > limits.micro_drops_tolerated ? "warn" : "ok";
}
