# One pass for the web UI

Status: accepted by the owner, 2026-12-23, with the mockup and the five recommendations of section 13. Tasks 0805 to 0814. UI work is last.
Mockup: [ui-pass.html](ui-pass.html). Open the file in a browser. It has 40 scenarios, 4 readers, 2 languages, 2 themes and a phone view. All data is invented.
Rules of the present UI stay: [UI-DESIGN.md](../UI-DESIGN.md). Not in this document: the editor of the home plan, the upload test.

## 1. Result in short

1. The UI keeps its four views: Now, Sessions, Map, Diagnostics. No planned feature gets its own view.
2. Now answers three questions: does it work, what do I do, can I trust it. A new feature changes a sentence there; it does not add a block.
3. One new card comes to Now, "Other meters". It exists only after the owner adds a second computer.
4. Diagnostics gets six sections in words of a person: What to do, Wi-Fi, Router, This computer, Devices, Events. It has fewer cards than today.
5. One set of ten states has one word and one shape in every place. "Not known" is never green and never red.

## 2. Each feature and its place

Default: the smallest place that answers a question of a person. "Tap" means behind a fold or in a dialog.

| Feature | Screen? | Place | Not shown, and why |
|---|---|---|---|
| New headline sentences (0655, 0658, 0659, 0645, 0227) | no new one | Headline and the one next step in the hero | Codes and thresholds: they help nobody at home |
| Incident evidence (0656, 0657) | no | Row of the outage: at most 3 lines, then "Details" | A list of all candidates |
| "Not read", "not possible" (0629 to 0632, 0667) | no | The state mark beside the value; one line on Now | Raw `reader_state` rows: only in JSON |
| Quality of this computer (0660 to 0663, 0666) | row | Diagnostics, card "This computer", tap "All values" | A score, a grade, "Usual here" on Now: a number without a question |
| Pair test (0664, 0665) | row | Comparison, one text under the signal row. Start: command line | A wizard: the person stands at the other computer |
| Devices at home (0691 to 0697) | card | Diagnostics, card "Devices"; the list is a tap | A chart or calendar per device: it is a record of people |
| The yes, delete, hide | dialog | From that card. The first question also comes after home mode is on | A banner on Now: a private question must not push |
| Meters and console (0717 to 0725) | card | Now, card "Other meters", only with one meter or more | An empty console; add and remove by button |
| Test between two devices (0708 to 0715) | dialog | Meter detail → question → run → result. Last result: a row in "Speed tests" | A schedule; a word such as "good" |
| Load notice (0727) | no | Nothing; an event line if it is built | – |
| Sign-in page of a network (0674) | line | One line in the hero, only while it is true | A portal card; the address of the page |
| DNS, addresses, second router (0670 to 0672) | rows | Diagnostics, card "Router": five rows | Router identity over IPv6, addresses of others |
| Who refused, late answers, failed target (0668, 0669) | rows | "Details" of one outage | Packets out of order: no person can act on them |
| Failed Wi-Fi connections (0673) | row | Diagnostics, card "Wi-Fi", with the reason in words | The number of the reason code |
| HTTP probe (0675) | no | Command line and settings file | It is off by default |
| Firmware CVE (0620, 0621) | part | Diagnostics, card "Router", after the rows | The model form; the free search; a long hit list |
| Card and picture of Now (0855, 0814) | no | A document and one command | — |
| Open findings (0537, 0767) | no | Repairs in the present places (step 1) | — |
| Plan editor | place | Map, button "Edit plan" | Another design |

A fact without a finding stays small. Groups A to D store facts and make no judgement. A row gives the fact in words and no colour.

## 3. The question that each place answers

| Place | Question | Українською |
|---|---|---|
| Now, hero | Does it work? What do I do? | Чи все працює? Що робити? |
| Now, "Other meters" | Is it only here, or in the whole home? | Це лише тут чи в усьому домі? |
| Sessions, report | What happened, and who was it? | Що сталося і через що? |
| Sessions, comparison | Is it this place, or the whole home? | Це саме тут чи в усьому домі? |
| Diagnostics, Wi-Fi | Is the Wi-Fi the reason? | Чи винен Wi-Fi? |
| Diagnostics, Router | Is it my router or the provider? | Це мій роутер чи провайдер? |
| Diagnostics, This computer | Can I trust what linkwatch says? | Чи можна вірити тому, що каже linkwatch? |
| Diagnostics, Devices | What is in my home network? | Що є в моїй мережі? |

The question is a small grey line under the card title. The hero has no such line, because its headline is the answer.

## 4. States

One component makes all marks. Each mark has a word, a sign and an edge. The colour is the fourth signal, not the first.

| State | English | Українською | Sign | Edge |
|---|---|---|---|---|
| Good | works / looks right | працює / схоже на правильне | ✓ in a circle | filled, green |
| Problem | the fact itself | сам факт | ! in a square | filled, amber |
| Error | the fact itself | сам факт | × in a square | filled, red |
| In doubt | in doubt | під сумнівом | ? | solid amber line, no fill |
| Partly known | partly known | відомо частково | ◐ | solid grey line |
| No data yet | no data yet / not tested yet | даних ще немає / ще не перевірено | ○ | dashed grey |
| Not read | not read | не прочитано | – | dashed grey |
| Not possible | not possible on this computer; short: not possible here | неможливо на цьому комп'ютері; коротко: тут неможливо | ⊘ | dashed grey |
| Old data | from {time} | дані за {time} | ↺ | dashed grey |
| No right to see it | hidden for you | приховано для вас | ⊖ | dashed grey |

Rules:

1. **Dashed means "linkwatch does not know".** A dashed mark is never green, amber or red.
2. "Not read" says that a try failed or did not occur. It adds the reason in words, for example "No permission to read the system log". "Not possible" says that this system never gives the value.
3. Below a missing value, one line says what this blinds: "A busy channel cannot be excluded."
4. The hero has a dashed grey edge when the reason is not proved or the data is old. Its title then has no colour.
5. "No devices" and "the list cannot be read" are two texts and two marks.
6. A device mark ("seen now", "not seen since 20 Dec") is grey. A device that is not seen is not a problem. The words "left" and "off" are not used.
7. "Looks right" is not "correct". The word "good" is not used for a measuring value.

## 5. The screens

### 5.1 Now

Order in the hero: headline, sentence, (sign-in line), what to do, this computer, path, details.

- **The line "This computer"** replaces the present canary line. It has four forms: OK, problem, partly known, old.
- **On macOS** the headline stays "All OK" when no outage came. The line says "Some checks are not possible on this computer." The sentence is `all_ok_limited`. So the page is honest and does not alarm.
- **Sign-in page**: the headline stays what the core says ("Internet problem"). The line is `.msg.info`. The next step changes to "Open a browser on this computer and sign in". The next step needs one rule in the core; a page must not invent it.
- **Old data**: path cards, values and signs lose their colour and get "from 13:41". The list of outages says "None up to 13:41. After it: not known."
- **Other meters**: one row for each meter, with one mark and one line. No answer is dashed, not red: the meter can measure alone. Tap opens the detail with three actions: test between the two devices, copy the last finished session, close.
- **Speed tests**: two parts, "Internet" and "Inside the home". The second part exists only with a meter. The two numbers never stand in one column, because they do not measure the same thing.

### 5.2 Test between two devices

One dialog, four steps: question → countdown with "Stop" → result → closed. "Do not start" has the focus. The result has one bold line with both directions, one line for the slow part, one line for the internet, and the delay under "Details". "Cannot tell" has the grey mark ◐, not an amber one. After "Stop" the text is "Not measured": no half number.

### 5.3 Sessions

- The report starts with the headline, then the line "This computer". An old session has a dashed line with the list of values that it does not have.
- An outage has at most three lines: what failed, the evidence, what linkwatch cannot say. Other facts are in "Details".
- The comparison has the text about the difference of the two devices directly under the signal row. Without a pair test it says so in the same place and gives the command under a tap.
- A copied session has the text "copied from this meter".

### 5.4 Diagnostics

- **What to do**: the present recommendations and "I have this problem" in one card.
- **Wi-Fi**: the present cards stay. A row "Failed connections in 24 h" is new.
- **Router**: five rows, then firmware vulnerabilities, then the audit as a tap. A CVE result keeps the order of [cve-analyzer.html](cve-analyzer.html): verdict, next step, counts, list, what the check sends.
- **This computer**: one sentence; "All values" as a tap; "Make the evidence stronger" as a tap (the present card "Evidence level" and `calibrate`).
- **Devices**: off, on, hidden, paused, no data yet, cannot be read, not possible. The number and the list are separate, so a person who looks over a shoulder sees only a number.

### 5.5 Map

This proposal keeps the view and the name of the button "Edit plan / Змінити план". The rest belongs to the design of the editor.

## 6. Who sees what

| Place | Owner on the measuring computer | Other browser, full access | View key (guest) | Everyone at home |
|---|---|---|---|---|
| Headline, next step, paths | yes | yes | yes | yes |
| This computer | yes, with commands | yes, no commands | yes, no name of a device | as the guest |
| Router: facts | yes | yes | no model, no address | as the guest |
| Router: vulnerabilities, audit | yes | yes | nothing | nothing |
| Devices: the list | yes | yes | nothing | nothing |
| Devices: turn on, show again, keep longer | yes | a text says where | nothing | nothing |
| Devices: turn off, hide, delete, name | yes | yes | nothing | nothing |
| Other meters; test at home | yes | yes, no add or remove | nothing | nothing |
| Names of places in Sessions | yes | yes | "this session", "older session" (accepted 2026-12-24, task 0840) | as the guest |

- **Nothing** means: no card, no section button, no count, no text "hidden". A text about a hidden list tells a guest that the list exists.
- "Hidden for you" is only for a value in a row that the guest sees anyway, for example the address of the router.
- The server refuses too (403). The page is not the lock.
- A page that is not on the measuring computer says once, in the hero: `"This computer" is anchor, the computer that measures. It is not the device in your hands.` A guest gets the text without the name.

## 7. One device; macOS and Linux

**One device.** No card, no row, no hint speaks about a second one. The one exception: when a reason is not found, the headline may say that a cable or a second device can show it.

| | Linux | macOS |
|---|---|---|
| Headline | all sentences | the same; a missing signal gives `inconclusive_signal` or `all_ok_limited` |
| This computer | usually "no problem seen" | "partly known" each day; this is not a warning |
| Channel load, state of the adapter | value | not possible here |
| Devices | yes | not possible: the system does not show the MAC address of the router |
| Firmware CVE | yes | yes, if the check runs there; not checked |

Do not make a page for a platform. The same page shows other marks. The browser does not test the platform: the reason comes from the server (`reader_state`, signal set).

## 8. Main sentences

The headline comes only from `verdict::headline`. Its texts are in [feature-interaction.md](feature-interaction.md) section 9 and are used here without a change. The texts of the devices, the meters and the test are in their own documents. New or changed here:

| Place | English | Українською |
|---|---|---|
| This computer, OK (now) | It measures in time. No problem of this computer is seen. | Він вимірює вчасно. Проблем із самим комп'ютером не видно. |
| This computer, partly | linkwatch works. Some checks are not possible on this computer. | linkwatch працює. Деякі перевірки на цьому комп'ютері неможливі. |
| Hero title, no proof | Outages, the reason is not proved | Були збої, причину не доведено |
| Header pill, no proof | Reason not proved | Причину не доведено |
| Hero, old data | The last measurement is from {time}, {n} minutes ago. What the network does now is not known. | Останнє вимірювання було о {time}, {n} хвилин тому. Що з мережею зараз, невідомо. |
| Hero, sign-in | This network wants a sign-in page. Before the sign-in, the internet can be closed. | Ця мережа просить увійти через вебсторінку. До входу інтернет може бути закритий. |
| Sign-in, next step | Open a browser on this computer and sign in to the network. | Відкрийте браузер на цьому комп'ютері й увійдіть у мережу. |
| Meters, title | Other meters | Інші вимірювачі |
| Meters, start | New measurement on all | Нове вимірювання на всіх |
| Devices, off | linkwatch does not keep a list of the devices in this network. | linkwatch не веде список пристроїв цієї мережі. |
| Devices, no right to say yes | Only the measuring computer can turn this on. Open linkwatch there. | Увімкнути це можна лише на вимірювальному комп'ютері. Відкрийте linkwatch на ньому. |
| Devices, file broken | The file with the list is damaged. linkwatch stores no devices now. This does not say that there are none. | Файл зі списком пошкоджено. Зараз linkwatch не зберігає пристроїв. Це не означає, що їх немає. |
| Delete all, new line | the names and addresses of the other meters that you added. Remove a meter to delete them; | назви й адреси інших вимірювачів, які ви додали. Щоб видалити їх, вилучіть вимірювач; |

Plural: `{n} хвилин` needs the three Ukrainian forms.

## 9. Conflicts between the documents

"Wins" is a proposal.

| # | Conflict | Wins, and why |
|---|---|---|
| U1 | Six names for the measuring computer: canary, observer, measuring host, measuring computer, this computer, this device | **"This computer / цей комп'ютер"** in the page and the headline. "Measuring computer / вимірювальний комп'ютер" only when the text must name it from another device ([home-mode.md](home-mode.md) section 8). "Canary" and "observer" leave the UI; the code keeps them |
| U2 | The path starts with "This device", the line below says "This computer" | "This computer" in both. "Device" is a thing in the home |
| U3 | "This device" in the texts of the test at home is wrong when a phone with full access starts it | The dialog adds one line with the name of the computer. The accepted texts stay |
| U4 | [console-and-meters.md](console-and-meters.md): `view` sees masked meters. Rule of the owner: names of devices never for a guest | The rule. The guest sees no meters. A row "Meter 1" answers no question |
| U5 | Delete all in [home-devices.md](home-devices.md) 6.3 has no word about the names in `meters.toml` | The dialog names them (0697). It does not promise that nothing stays |
| U6 | "Speed test" can be the internet or the home | "Internet" and "Inside the home" in one card. The document name "load test" is not used in the UI |
| U7 | [first-screen.md](first-screen.md) has an extra next step for a canary that is not healthy; the page behaves differently (0767) | One next step for the person. The fault of the computer is in its own line with a link "Show why" |
| U8 | [measurer-quality.md](measurer-quality.md): the quality blocks no verdict. [feature-interaction.md](feature-interaction.md): a value in doubt is not named as a cause | Both. The verdict stays; the page shows "in doubt" at the value and in the line of the outage |
| U9 | [platform-signals.md](platform-signals.md) section 8 puts the surfaces (0631) before the guard (0632); a later decision puts 0632 first | 0632 first. Without it a Mac could blame the router, and this UI would show it well |
| U10 | [lan-and-web-collection.md](lan-and-web-collection.md): facts have no finding and no text. This design shows a line for the sign-in page | The line is a fact, not a verdict. It needs `portal`; with `check: off` there is no line |
| U11 | "Сеанс" and "сесія" for one thing (0537) | "Сеанс" |
| U12 | [CVE-ANALYZER.md](../CVE-ANALYZER.md) puts a card after the audit; the audit is folded | The result stands in the card "Router" and is open. The audit is a tap after it |

## 10. Accessibility

- **Keyboard.** Tabs move with the arrow keys. All folds are `<details>`; all rows that open are buttons. A dialog keeps the focus inside, closes with Esc, and gives the focus back.
- **Focus on the safe answer**: "No", "Do not start", "Cancel". The exception is the running test: "Stop".
- **Screen reader.** The sign of a mark is `aria-hidden`; the word is read. The countdown is not a live region: it speaks at the start and at the end only. A change of the hero is `role="status"`; a new outage stays `role="alert"` as today.
- **Contrast.** Calculated from the present tokens: grey text on a card 6.07 (light) and 6.93 (dark); filled marks 5.0 to 6.7. The limit is 4.5.
- **Targets.** 44 px high under 600 px. A script checked all buttons and folds of the mockup.
- **Motion.** No new animation. The present rule for reduced motion stays.
- **Colour.** Print the page in grey: each state is still readable, because the word and the edge stay.

## 11. What goes away

| Removed or folded | Reason |
|---|---|
| Card "LAN sweep" with ARP and ping counts | "Devices" answers the question behind it. The counts stay in JSON |
| Card "Observer & session" as a list of numbers | Becomes one sentence and a tap |
| Card "Evidence level" | A tap in "This computer" |
| Title "Router (UPnP IGD)" and the section button "Router & observer" | Names of protocols and parts of the program |
| Separate cards "Recommendations" and "I have this problem" | One card "What to do" |
| Section button "Audit" | The audit is a tap in "Router" |
| Old CVE form with vendor, model and hit list (0620) | It cannot match a version |
| The canary line, and the canary words in events and report | U1 |
| A header pill that says something else than the hero (0537) | Both read the same value |
| Colours of old data (0767) | Decision 5 |

Diagnostics today has 10 cards. After this design it has 7: one for each section, and Wi-Fi keeps two.

## 12. Steps

Each step is useful alone. Steps 1 to 3 wait for no feature. "Files" are under `src/web/ui/` if no other path is given.

| # | Title | Size | Depends | Done when | Files |
|---|---|---|---|---|---|
| 1 | Small faults and one word for each thing | m | — (0537, 0767) | Each finding is repaired or refused with a reason; no "canary", "observer" or "сесія" in a visible text; the pill and the hero agree | `src/locale_en.ts`, `src/locale_uk.ts`, `src/now.ts`, `src/events.ts` |
| 2 | One component for the states | s | — | The ten marks exist with a test for word and class; old data has no colour; no dashed mark has a state colour | new `src/state_mark.ts`, `style.css`, `src/now.ts` |
| 3 | Six sections in Diagnostics | m | 2 | The present values are in the new cards; no value is lost (list in the task); a link to an old section still works | `index.html`, `src/system.ts` |
| 4 | New sentences, the line "This computer", three lines per outage | m | 2; 0655, 0658; 0631 for macOS | Each new code shows its text in both languages; a Mac session has no green line for the computer | `src/now.ts`, `src/report.ts`, locales |
| 5 | Card "This computer" with all values | s | 3; 0660 | A value in doubt, not read and not possible are three marks; no green mark without a value | `src/system.ts` |
| 6 | Firmware vulnerabilities in "Router" | m | 3; replaces the UI part of 0620 | The five states of the mockup; green only with 0 unknown and fresh data; the old form is gone | `src/system.ts`, new `src/cve.ts` |
| 7 | Facts of the network in words | s | 3; any of 0668 to 0674 | A row exists only for a built collector; the sign-in line comes and goes with the state | `src/system.ts`, `src/now.ts`, `src/report.ts` |
| 8 | Devices: question, list, hide, delete | l | 3; 0696, 0697 | All states of the mockup; a guest gets no trace in the page and 403 from the server; the list is gone 60 s after the last good answer | new `src/devices.ts`, `index.html` |
| 9 | Other meters and the test at home | l | 2; 0711, 0719, 0723; the console is accepted | With no meter the page has no change; the test shows all six results; "Stop" works | new `src/meters.ts`, `src/now.ts` |
| 10 | Comparison with the pair, and the card of Now | s | 4; 0665 | The text stands under the signal row in both cases; one command makes the picture of Now from demo data | `src/sessions.ts`, `scripts/ui-demo.mjs` |

Order: 1, 2, 3, then each other step when its data exists. Steps 8 and 9 are large: the brief divides each into the read part and the action part.

## 13. Decisions for the owner

| # | Question | Options | Recommendation |
|---|---|---|---|
| 1 | One name for the computer that measures? | a) "this computer"; b) "measuring computer" everywhere; c) keep "canary" | **a.** The accepted headline sentences already say it, and a person understands it without help |
| 2 | Where is the list of devices? | a) card in Diagnostics; b) a fifth view; c) command line only | **a.** Few people open it each day, and it is private. A fifth view makes it a main topic |
| 3 | Where are the other meters? | a) card on Now, only when a meter exists; b) Diagnostics | **a.** "Only here or in the whole home?" is a question of the moment of a fault |
| 4 | What does a guest see of the meters? | a) nothing; b) "Meter 1" with a state | **a.** This changes the draft of the console, so it needs your yes |
| 5 | Do path cards keep their colours when the data is old? (0767) | a) no; b) yes, with a mark "old" | **a.** Green says "works now", and this is not known |

## 14. Against this design

1. **"This computer" is wrong in the hand.** On a phone it means the phone. One grey line explains it, and people skip grey lines. Option b of decision 1 is longer but never wrong.
2. **Diagnostics hides much.** "Devices" is two taps away, and an owner can think that the feature does not exist. The question after home mode helps only once.
3. **Ten states are many.** A person will not learn ⊘ against –. The word does the work; the sign only says "not known". If the owner finds it too much, join "not read" and "not possible" and keep the reason line.
4. **A Mac says "partly known" each day.** This can train a person to skip the line. Then a true problem of the computer is skipped too.
5. **The sign-in line is near a verdict.** It is a fact with a next step beside a headline that blames the internet. A finding in the core would be cleaner, but no collector task has one.
6. **The card "Other meters" follows the console design, accepted 2026-12-23.** The pairing (4 digits, new each minute) is only on the command line; a page for it is not drawn.
7. **The mockup is not the product.** It has 5 devices, not 40, and short names. Long lists, the real event texts and a real screen reader are not tested.

## 15. What was checked

- Mockup in a headless Chromium browser that was present (Brave): 40 scenarios × 4 readers × (390 px Ukrainian, 390 px English, 1440 px Ukrainian) = 480 states. No script error, no network request, no sideways scroll, no target under 44 px at 390 px. No invented address, name or model appeared for a guest.
- Seen with the eyes: 16 pictures, light and dark, both widths.
- Not checked: Firefox and Safari, a screen reader, a real phone, zoom 200 %, the text with a person who does not know linkwatch. The present HTML and CSS were read in full; of the code only `system.ts`, `home_text.ts` and the texts were read, not `now.ts`, `sessions.ts` and `site.ts`. A guest saw names of places (read in `guest_view.rs` and `guest_sessions.rs`, 2026-12-24): task 0840. Since then 0840 is done: a guest does not see them.
