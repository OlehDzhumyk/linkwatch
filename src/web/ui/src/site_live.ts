// What the monitor sees live of the plan's access points: BSSIDs from the scans and the
// connected interfaces, matched against the points of the plan.

import type { PointView } from "./api/PointView.js";
import type { ScanBss } from "./api/ScanBss.js";
import { band, freqToChannel } from "./format.js";
import { state } from "./state.js";

/** What the monitor sees live of one BSSID / MAC. */
export interface LiveHit {
  b: ScanBss | undefined;
  connected: boolean;
  ch: number | null | undefined;
  band: string | undefined;
  sig: number | undefined;
}

export function liveBssidMap(): Map<string, LiveHit> {
  const map = new Map<string, LiveHit>();
  for (const s of Object.values(state.scan)) {
    const our = (s.our_bssid ?? "").toLowerCase();
    for (const [i, b] of s.report.bss.entries()) {
      const k = b.bssid.toLowerCase();
      // A network that the last scan lacks is not live on the plan (task 0515).
      if (!k || s.sightings[i]?.in_last === false) continue;
      const connected = Boolean(b.associated || (our && our === k));
      const ch = b.channel ?? freqToChannel(b.freq_mhz);
      map.set(k, { b, connected, ch, band: band(b.freq_mhz), sig: undefined });
    }
  }
  for (const i of Object.values(state.status?.ifaces ?? {})) {
    const w = i.wifi;
    if (w && w.connected && w.bssid) {
      const k = w.bssid.toLowerCase();
      const prev = map.get(k);
      map.set(k, {
        b: prev?.b,
        connected: true,
        ch: w.channel ?? prev?.ch,
        band: band(w.freq_mhz) || prev?.band,
        sig: w.signal_avg_dbm ?? w.signal_dbm,
      });
    }
  }
  return map;
}

export function pointMatches(p: PointView, liveMap: Map<string, LiveHit>): (LiveHit & { mac: string })[] {
  const macs = [...(p.bssids ?? []), p.mac ?? ""].filter(Boolean).map((m) => m.toLowerCase());
  const hits: (LiveHit & { mac: string })[] = [];
  for (const m of macs) {
    const h = liveMap.get(m);
    if (h) hits.push({ mac: m, ...h });
  }
  return hits;
}
