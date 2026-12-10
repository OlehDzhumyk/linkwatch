// One table of thresholds for every colour the UI gives a number. The ⓘ tips describe the
// same limits, so the colour and the explanation always agree. The limits that the colours
// and tips use come from the server (`GET /api/limits`, the Rust constants): until they
// arrive, a number gets no tone and a text shows "…" in place of the limit.
const valid = (v) => v !== null && v !== undefined && isFinite(v);
let limits = null;
export const hasLimits = () => limits !== null;
export function setLimits(l) {
    limits = l;
}
export function limitVars() {
    const num = (v) => (v === undefined ? "…" : String(v).replace("-", "−"));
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
/**
 * Whole number as Rust `{:.0}` prints it: a tie rounds to the even neighbour (-74.5 to -74),
 * where `toFixed(0)` rounds it away from zero. A float with a fraction of .5 is exact, so the
 * tie test is exact.
 */
function wholeHalfEven(x) {
    const lo = Math.floor(x);
    const frac = x - lo;
    const n = frac > 0.5 ? lo + 1 : frac < 0.5 ? lo : lo % 2 === 0 ? lo : lo + 1;
    return String(n);
}
/** One decimal step: the smallest change that a value printed with one decimal shows. */
const ONE_DECIMAL_DB = 0.1;
/**
 * A Wi-Fi signal in dBm, without the unit, as `lw_core::verdict::printed_dbm` prints it (task
 * 0361): whole dBm, except where rounding would move a signal that is not weak onto the weak
 * limit; such a value gets one decimal (-74.6 prints as -74.6), at least one step above the limit.
 * A UI copy of the Rust rule (task 0377, owner decision: keep it): the table
 * `src/web/ui/test/dbm-parity.json` holds the two equal (a Rust test and `checkPrintedDbmParity`).
 */
export function printedDbm(dbm) {
    const whole = wholeHalfEven(dbm);
    if (!limits)
        return whole;
    const weak = limits.signal_weak_dbm;
    if (dbm <= weak || Number(whole) > weak)
        return whole;
    // Only values in (weak, weak + 0.5) get here; their one exact tie at one decimal (-74.75)
    // rounds to the same digit both ways (-74.8), so `toFixed(1)` matches Rust `{:.1}` there.
    return Math.max(dbm, weak + ONE_DECIMAL_DB).toFixed(1);
}
/** Availability: from the good limit good, from the poor limit some problems, else bad. */
export function availTone(a) {
    if (!limits || !valid(a))
        return null;
    return a >= limits.avail_good_pct ? "ok" : a >= limits.avail_poor_pct ? "warn" : "bad";
}
/** Drops per hour: below the noticeable limit good, below the bad limit some problems, else bad. */
export function dropsTone(d) {
    if (!limits || !valid(d))
        return null;
    return d < limits.drops_noticeable_per_h ? "ok" : d < limits.drops_bad_per_h ? "warn" : "bad";
}
/** Wi-Fi signal: from the good limit good, above the weak limit usable, else weak (the weak
 * limit itself is weak, as in `lw_model::limits::is_weak_signal`). */
export function sigTone(dbm) {
    if (!limits || !valid(dbm))
        return null;
    return dbm >= limits.signal_good_dbm ? "ok" : dbm > limits.signal_weak_dbm ? "warn" : "bad";
}
/** Channel airtime busy: below the crowded limit good, below the congested limit crowded,
 * else congested. */
export function busyTone(p) {
    if (!limits || !valid(p))
        return null;
    return p < limits.busy_crowded_pct ? "ok" : p < limits.busy_congested_pct ? "warn" : "bad";
}
/** Incident count of a session: none good, only micro-drops some problems, else bad. */
export function incidentsTone(network, micro) {
    if (network > 0)
        return "bad";
    if (!limits)
        return null;
    return micro > limits.micro_drops_tolerated ? "warn" : "ok";
}
