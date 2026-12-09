// Task 0453: one clock format in every language (24-hour "14:05"), never "2:05 PM".

/** Runs the checks of `fmtClock`, `fmtTime` and `fmtTimeShort`; `fail(msg)` counts a failure. */
export function checkClock(ui, fail) {
  const { i18n, format } = ui;
  const at = (h, m, s) => new Date(2026, 0, 5, h, m, s);
  // [hour, minute, second, short, long]: afternoon, midnight and morning, with leading zeros.
  const cases = [[14, 5, 9, "14:05", "14:05:09"], [0, 5, 0, "00:05", "00:05:00"], [9, 30, 7, "09:30", "09:30:07"]];
  for (const lang of ["en", "uk"]) {
    i18n.setLang(lang);
    for (const [h, m, s, short, long] of cases) {
      const when = at(h, m, s);
      const got = [format.fmtClock(when), format.fmtClock(when, true), format.fmtTimeShort(when.toISOString()), format.fmtTime(when.toISOString())];
      // On another day the text starts with the date; the clock is its end.
      if (got[0] !== short || got[1] !== long) fail(`clock ${lang} ${h}:${m}: fmtClock gave ${got[0]} and ${got[1]}`);
      if (!got[2].endsWith(short) || /AM|PM|дп|пп/i.test(got[2])) fail(`clock ${lang} ${h}:${m}: fmtTimeShort gave ${got[2]}`);
      if (!got[3].endsWith(long) || /AM|PM|дп|пп/i.test(got[3])) fail(`clock ${lang} ${h}:${m}: fmtTime gave ${got[3]}`);
    }
  }
  i18n.setLang("en");
}
