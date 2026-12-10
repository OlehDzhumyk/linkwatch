// Task 0486 r3 (r2 f5): a guest scan has no SSID and an empty BSSID. The spectrum label shows no
// empty brackets, and the BSSID cell of the networks table shows a dash, not an empty button.

const BSSID = "02:00:00:00:00:aa";

/** [case, network, label]. */
const LABELS = [
  ["an SSID", { ssid: "net-a", bssid: BSSID }, "net-a"],
  ["no SSID: the end of the BSSID", { ssid: null, bssid: BSSID }, "(00:aa)"],
  ["a guest: no SSID, no BSSID", { ssid: null, bssid: "" }, ""],
];

/** Runs the label and cell checks of `spectrum.ts`; `fail(msg)` counts a failure. */
export async function checkSpectrumLabels(ui, fail) {
  const spectrum = await ui.dist("spectrum");
  for (const [name, b, want] of LABELS) {
    const got = spectrum.bssLabel(b);
    if (got !== want) fail(`spectrum label, ${name}: "${got}", not "${want}"`);
  }
  const text = (c) => (typeof c === "string" ? c : c.textContent);
  if (text(spectrum.bssidCell("")) !== "–") fail(`BSSID cell of a guest scan: "${text(spectrum.bssidCell(""))}", not "–"`);
  if (!text(spectrum.bssidCell(BSSID)).endsWith("00:aa")) fail(`BSSID cell: "${text(spectrum.bssidCell(BSSID))}" lost the BSSID`);
}
