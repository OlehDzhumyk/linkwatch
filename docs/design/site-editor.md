# Editor of the apartment plan

Status: draft for the owner, 2026-12-23. No code exists. The web UI is built last (owner 2026-12-22).
Tasks: 0780 (todo); 0778, 0779, 0781, 0782 and 0783 (blocked).
Mockup: [site-editor.html](site-editor.html) (open the file in a browser). The numbers with "proposed" are not measured.

## Result in short

1. **A list of room names comes first.** It gives most of the value, and it needs no drawing.
2. The drawing is a second, optional step. Each named room becomes a block. The person drags the block to its place.
3. The browser writes to linkwatch's own file in the data folder. It never writes to a file that a person wrote.
4. A room has an id that never changes. A new name or a new place does not break old sessions.
5. A saved plan never stops a measurement. Today a plan without the configured point stops the start of the service.
6. The page gives a loss in dB only after the person names the wall material.

## 1. Who and why

The reader is a person at home. The person knows the rooms, but not TOML, dB or coordinates.

| What a plan gives today | Needs names | Needs a drawing |
|---|---|---|
| Choice of a place from a list before a measurement | yes | no |
| Comparison of places under one correct name | yes | no |
| Progress ("4 of 6 rooms measured"), from `[[plan]]` | yes | no |
| Colour of each room on the map | yes | yes |
| Count of walls and loss between the router and a room | yes | yes, plus router and material |

**Is a list enough for many people? Yes.** Three of the five results need only names. No verdict reads the plan.
A list also repairs a fault of today: without a site file a place accepts only Latin letters, digits and
`_ . / -` and space (`control.rs`), so "Спальня" is refused.

**Smallest useful plan:** two room names. **Smallest useful drawing:** the router and two rooms.

### Ways to begin

| Way | For | Against | Decision |
|---|---|---|---|
| A. List of names, then blocks | One minute. Works on a phone and with a screen reader. Useful without a drawing | The first drawing is not the shape of the home | **Recommended, first** |
| B. Ready blocks on an empty grid | Looks like a plan at once | The person must draw before the first result | Is the second half of A |
| C. Trace over a photo of a plan | Correct shape | Needs a plan on paper, a scale line and exact work; hard on a phone | Later, step 7 |
| D. Draw each wall | Free shape | Slow; open corners; the person must understand walls | Never. Walls come from rooms |

For C the image stays in the memory of the page. A `data:` image agrees with the present CSP (`img-src 'self' data:`).
linkwatch does not get, store or send it. After a reload the person selects the image again.

### Known programs (pages read 2026-12-23)

| Program | What it does | What we take |
|---|---|---|
| [Home Assistant, areas](https://www.home-assistant.io/docs/organizing/areas/) | An area is a name, with an optional floor. No drawing | The list first |
| [NetSpot, new map](https://www.netspotapp.com/help/how-do-i-draw-a-new-map/) | Lines and rectangles; tells the person to measure with a tape | Rectangles, numbers for exact size |
| [NetSpot, change map](https://www.netspotapp.com/help/change-map) | After a scan the map cannot change; the person makes a new zone | The opposite: ids stay, so a plan can change |
| [Sweet Home 3D, guide](https://www.sweethome3d.com/userGuide.html) | Image as background, a line of known length sets the scale; a door turns to its wall | Door snaps to a wall; the scale line for step 7 |
| [UniFi Design Center](https://blog.ui.com/article/introducing-the-next-generation-of-unifi-design-center) | Image or PDF; the program finds the walls | Nothing now: too large for this service |
| [Floorplanner manual (PDF)](https://cdn.floorplanner.com/static/brochures/Floorplanner+editor+manual+version+050718.pdf) | Room by room or wall by wall; items snap to others | Room by room; snap to the neighbour |

## 2. States

| State | The person sees | Rule |
|---|---|---|
| No plan | "Name the rooms of your home", one button | Measurements work as today |
| List only | Names, "Draw the plan" | No map and no estimate: `drawn = false` |
| First drawing | Each room as a 3 × 3 m block, side by side | The blocks are not saved as a drawing before "Save the plan" |
| Not saved | "Not saved" near the title | Draft in `localStorage` with its base revision; removed after save, discard or 7 days |
| Saved | "The plan is saved. The measurement goes on." + "Undo this save" | New sessions use it at once, without a restart |
| Error at save | What failed, "Try again" | The old file stays complete. The draft stays in the browser |
| Two browsers | "The plan was changed in another browser" | Three buttons: save mine, use the other, go back. No automatic merge |
| File by hand | The map as today, and why the editor does not change it | Next table |

### A file that a person wrote by hand

Such a file can hold comments, unit types, several buildings, polygons and turned flats.

| Way | For | Against |
|---|---|---|
| Editor changes the file | One source | The service cannot write `/etc`. Comments and layout go away |
| Editor merges its part into the file | One source | Two owners of one file; a defect loses the person's work |
| Editor refuses | Nothing is lost | A person with a simple file cannot use the editor |
| **Own file; import a copy, or refuse** | Nothing is lost | Two files. The page must name the one in use |

**Recommendation: own file.** Rules:

1. The editor never writes, moves or deletes the file by hand.
2. Import takes the whole model or nothing. It never leaves out a part without a message.
3. Import is possible with one building, one flat, one floor and rectangular rooms. Ids, notes, device addresses, thickness
   and `[[plan]]` go into the copy. Comments do not; the page says so and names the file that still has them.
4. For other files the page says: "It has 2 buildings. The editor draws one flat, so it does not change this file."
5. The page says which plan is in use. "Use the file again" goes back in one step.
6. The editor file stores the SHA-256 of the imported file. If that file changes later, the page tells the owner.
7. A field that the editor cannot show stays in the copy and returns at each save.

## 3. Where the plan is stored

`/etc/linkwatch/site.toml` belongs to root. The unit has `ProtectSystem=strict`, `User=linkwatch` and no
`ReadWritePaths`. Thus the service can write only `/var/lib/linkwatch`.

| Way | For | Against |
|---|---|---|
| **1. Own file `<data_dir>/site-plan.toml`** | One click. No new right. Same pattern as `web-guests.toml` (ADR 0017) | A second place for a plan |
| 2. Only export | No write | The person must use a terminal and root. This is not the goal |
| 3. A command (`sudo linkwatch site apply`) | Root stays the owner | Terminal again; the browser cannot finish the work |
| 4. Write access to `/etc` for the service | One place | Weakens the unit for one file. Refused |

**Recommendation: 1, with export as an extra button.**

- **Which file wins:** the editor file, if it exists. Then `[site] file`. Precedent: `control.json` wins over `[site]`.
- **Format:** the site format of today, plus one table `[editor]` (version, next id, `drawn`, removed rooms, old names,
  default material, date of the router place). Export removes `[editor]`: `Site::parse` refuses unknown tables.
- **Rights:** 0600, written with `write_atomic`. No value from the file goes into an error text.
- **Undo after save:** the last 10 versions stay as `site-plan.<n>.toml` (proposed; at most about 320 KiB in all).
  "Undo this save" and "Earlier plans" use them. To restore makes a new version, so a restore can also be undone.
- **Backup:** the file is in the data folder. A copy of that folder has the plan. An uninstall that removes the data removes it.
- **Downgrade:** an older linkwatch does not read the file. It shows no map from it, or the file from `/etc`. After an
  upgrade the plan is back. The older version treats a room id in `control.json` as text, or ignores it with a warning
  if `/etc` has a plan; the measurement goes on. A file with a newer `[editor] version` is read-only: message, no write.
- **Broken file:** the service logs one line, uses the newest good version, and tells the owner. Measurement goes on.
- **One resolver:** service, `check` and the CLI support report call one function that selects the file. Today each reads `[site] file`.

## 4. Identity: names change, ids stay

A session stores its place as text. New rooms get the id `home/flat/r<n>`. The number comes from `next_id` and is
never used again. The id has no room name, so the folder of a session does not show one.

| Case | What the person does | Id | Old sessions |
|---|---|---|---|
| Rename | "Office" becomes "Children's room" | same | Stay, with the new name. The page of a session has the name of that time as a note |
| Move or resize the room | Drags the block | same | Stay. The drawing was corrected, not the home |
| Move the router | Drags the marker | same | Stay. The page asks: "Did you move the router, or correct the drawing?" If moved, no loss is shown for sessions before that date |
| Split | "Split this room" | The part that the person selects keeps it; the other part gets a new id | Stay with the first part |
| Join | "Join with …" | The room where the person starts keeps it; the other id is removed | Both sets stay. They are not mixed: they were different places |
| Delete | Confirms | goes to the list of removed ids | Stay as "Office (removed)". A new "Office" does not get them |
| Undo a delete | Undo, or an earlier plan | same id again | Connected again |
| Old free text ("Desk") | "You measured here before. Add as a room" | new id, with `was = "Desk"` | Shown under the room. The stored session does not change |
| Change of the use of a room | Same as rename | same | If the person wants a new start: delete, then add |

Rules:

- No stored session is rewritten. One function gives the canonical id; map, session list, comparison and support report use it.
- **A saved plan never stops a measurement.** `lw-run` has `ensure!(s.point(p).is_some())`: with `point = "Desk"` in
  the config, a first plan would stop the next start. With an editor plan an unknown point is a warning and is measured as text.
- A removed id is still valid for the running session and for `control.json`. The page asks for a room before the next session.

## 5. Who may edit, and who sees the plan

| Caller | See the drawing | Edit | Versions, removed rooms, file |
|---|---|---|---|
| Owner token, full key of a browser or host | yes | yes | yes |
| "Everyone at home" ([home-mode.md](home-mode.md)) | yes | yes (decision 3) | yes |
| View key, guest | names and results only (decision 4) | no | no |
| No sign-in, `view = "open"` | names and results only (decision 4) | no | no |
| No token set | as `view` permits | no: control is off, as today | no |
| Read-only or locked | as today | no, with the reason | as today |

**Today a guest and an open view get the drawing**: `strip_site` removes addresses, device addresses and notes, but not shapes and names.
A drawing shows how a home is built and where people sleep. For the measurement a guest needs only the name.

| Output | What it has |
|---|---|
| Support report, `standard` | Room name of the session, as today. Count of walls and loss only with a known material. Never the drawing |
| Support report, `strict` | "Point A". No name, no id |
| Log | "Plan saved, revision 1a2b…, 6 rooms". No names, no error text from the file |
| Evidence bundle (ADR 0018) | Nothing |
| Alert | Nothing new |

## 6. Geometry

| Subject | Rule | Reason |
|---|---|---|
| Units | Metres. The page shows "3,5 м" in Ukrainian | The format has metres |
| Shape | Rectangles. L shape in step 7: "Join with" of two blocks | Most rooms; simple with a finger |
| Grid | 0.25 m for drag and arrow keys; 0.05 m in number fields | Replaces "0.1 m, Alt = no snap" in UI-DESIGN 11.3: Alt does not exist on a phone |
| Snap | An edge within 0.3 m of a neighbour's edge goes to it. This wins over the grid | No gaps of 5 cm, no double walls |
| Overlap | More than 0.05 m is refused. Red during the drag; at release the room goes back, with a message | Two rooms in one place have no meaning |
| Gap between rooms | Permitted | An unknown cupboard is not an error |
| Walls | Made from the edges of rooms. A common edge is one wall | A double wall counts two times in the estimate |
| Door | Sits on a wall, moves only along it, 0.8 m. It stays with its room | A door in the air has no meaning |
| Points | Must be inside a room. They move with the room | |
| Limits (proposed) | Room side 0.5 to 30 m; plan 60 × 60 m; 40 rooms; 40 points; 80 doors; name 40 characters | Bounded file, page and body |
| Origin | The server moves the plan so that no coordinate is below 0 | `Site::parse` refuses negative values |

**Wall material.** One question: "Walls inside the home". The default is "Not sure". One wall can be different.

**What the estimate may say.** `estimate_rf` counts walls on a straight line to the centre of the room, for 5 GHz.
It does not know furniture, pipes, reflections or doors.

| May | May not |
|---|---|
| "2 walls between the router and this room, by the drawing" | A loss in dB while the material of a wall on the line is "Not sure" |
| "Estimated wall loss ≈ 18 dB. This comes from the drawing, not from a measurement" | "The wall is the cause", or any effect on a verdict |
| Nothing, if there is no router, no drawing, or the router moved after the session | "0 walls, 0 dB" for a plan without walls. **`estimate_rf` says this today** |

"Not sure" needs a value that is not `drywall`. The format gives `drywall` to a wall without a material. The editor
file therefore stores "not sure" in `[editor]`. An export loses it: today's version then counts such a wall as
drywall. The export dialog says so. In a file by hand, a wall without a material stays drywall, as documented.

## 7. Input

| Action | Mouse | Touch | Keyboard, and list next to the drawing |
|---|---|---|---|
| Select | Click | Tap | Tab, Enter; or the button in the list |
| Add a room | "Room", then drag or click | "Room", then drag or tap | "Room", then a name and numbers |
| Move | Drag | Select first, then drag | Arrows 0.25 m; "Put it next to: Hall, on the right" |
| Resize | Drag a corner | Drag a grip outside the corner | Width and depth fields; Shift + arrows on the drawing |
| Router, point | Button, then click | Button, then tap | Select "Room" in the panel; arrows |
| Door | Button, then click a wall | Button, then tap | "Door in this room": side, then arrows |
| Undo, redo | Buttons | Buttons | Ctrl/Cmd+Z, Shift+Ctrl/Cmd+Z |
| Stop | Esc | "Stop" (the same tool button) | Esc: first the drag, then the tool, then the selection |

- **A finger covers the target.** The grip is outside the corner, the hit area is 44 px, and the size is shown above the drawing.
- **A finger that scrolls does not move a room.** Only a selected thing moves. The page scrolls from each other place.
- **Screen reader:** each shape is a button with name and size. The list does each action. One live region tells the result.
- **Reduced motion:** nothing moves by itself. A refused room returns at once in both modes.
- **Colour is not the only sign:** an overlap has a dashed line and text.

### Main sentences

| English | Ukrainian |
|---|---|
| Name the rooms of your home | Назвіть кімнати свого дому |
| Then you choose a room from the list before each measurement, and linkwatch compares the rooms. You do not need a drawing. | Тоді перед кожним заміром ви обираєте кімнату зі списку, а linkwatch порівнює кімнати. Малювати план не обов’язково. |
| You measured here before. Add as a room: | Тут ви вже вимірювали. Додати як кімнату: |
| Drag a room to move it. Drag a corner to change its size. | Перетягніть кімнату, щоб перемістити її. Потягніть за кут, щоб змінити розмір. |
| Two rooms cannot overlap. The room is back in its last place. | Кімнати не можуть перекриватися. Кімнату повернуто на попереднє місце. |
| The plan is saved. The measurement goes on. | План збережено. Замір триває. |
| Not saved: linkwatch cannot write its data folder. Your drawing stays in this browser. | Не збережено: linkwatch не може писати у свою папку даних. Малюнок залишається в цьому браузері. |
| The plan was changed in another browser | План змінено в іншому браузері |
| The old measurements stay. They will show "{r} (removed)". | Старі заміри залишаться з позначкою «{r} (прибрано)». |
| Did you move the router, or correct the drawing? | Ви перенесли роутер чи виправили малюнок? |
| The material is not known, so there is no estimate of the loss. | Матеріал невідомий, тому оцінки втрат немає. |
| This plan is a file that somebody wrote by hand | Цей план – файл, який хтось написав вручну |

The mockup has these sentences, but not the router question. It also does not show split, join, import and the
total size limit. A person who speaks Ukrainian must read them before step 1.

## 8. Floors and buildings

| | Decision | Reason |
|---|---|---|
| One floor | now | Most homes |
| Several floors of one home | later, step 8 | The format has `floor`. The editor needs a floor switch and a common corner |
| Several flats or buildings | never in the editor | This is the work of an engineer. The file by hand does it |
| Several meters in one home ([console-and-meters.md](console-and-meters.md)) | later | First each device has its own plan |

## 9. API (proposal)

| Route | Body | Answer |
|---|---|---|
| `GET /api/site/plan` | – | `{source: none\|editor\|hand, rev, plan, editable, why_not, before: [free-text places], versions}` |
| `POST /api/site/plan` | `{base, plan, check}` | `{rev, plan, toml}`. `check: true` validates and writes nothing |
| `POST /api/site/plan/restore` | `{base, to}` | As above. `to: "hand"` uses the file by hand again |

- All three are for a caller who may edit. `GET /api/site` stays for the map; decision 4 changes what a guest gets from it.
- Guards as in `marks.rs`: `control_off`, `require_post_auth`, `Origin` for a cookie, `deny_unknown_fields`.
- The body is a JSON model, not TOML. The server gives the ids and makes the TOML. Then `Site::parse` must accept it before the write.
- Body limit 32 KiB (proposed). At 40 rooms with long names, measure it in step 1. `BODY_READ_TIMEOUT` is 10 s: 32 KiB needs about 26 kbit/s.
- `rev` is the first 16 hex digits of the SHA-256 of the file. One lock covers read, compare and write.
- Order of a write: check `base`, validate, write the old version, `write_atomic`, exchange the plan in memory. If a step fails, the old plan stays in use.

| Status | When |
|---|---|
| 400 | Not JSON, or an unknown field |
| 401, 403 | As for the other POST routes |
| 409 | `base` is not the present `rev`. The answer has the present `rev` and plan |
| 413 | Body over the limit |
| 422 | A rule of section 6: `{code, room}`; the UI has the sentence |
| 500 | Write failed. A code, no path |

## 10. Tests: behaviour to prove

| # | Behaviour | Red if |
|---|---|---|
| 1 | Config has `point = "Desk"`; a plan without "Desk" is saved; the service starts again | The start fails, or the place of the session changes |
| 2 | Rename a room with 3 sessions | A surface shows 0 sessions, or the old name as a second place |
| 3 | Delete a room, add one with the same name | The new room shows old sessions |
| 4 | Save with an old `base` | The answer is not 409, or the file changes |
| 5 | The disk is full, or the process stops between the two writes | The next start has no plan, or a half file |
| 6 | Import a file with a polygon, a second building or a second flat | An import with fewer parts succeeds |
| 7 | Import, change, save | One byte of the file by hand changes, or a note or device address is lost |
| 8 | Each plan that the editor accepts goes through `Site::parse`; the export goes through the parser of 1.1 | One is refused |
| 9 | A plan with "Not sure", without a router, or without a drawing | A surface shows a value in dB. A file by hand without walls, too |
| 10 | Two rooms with a common edge, one longer than the other | The estimate counts the wall two times |
| 11 | POST as guest, without sign-in, without `Origin`, over the limit | One changes the file |
| 12 | GET as guest | The answer has a shape, a removed name or a device address |
| 13 | Log, `strict` report and bundle after a save with the name "ZZROOM" | "ZZROOM" is in one of them |
| 14 | Keyboard only: list, drawing, router, door, save | A step needs a pointer |
| 15 | Touch: a swipe that starts on a room that is not selected | The room moves, or the page does not scroll |

## 11. Steps

| # | Title | Size | Depends | Done when | Files |
|---|---|---|---|---|---|
| 1 | Room list: names in the browser, own file | L | – | A person adds "Спальня", selects it and measures; tests 1, 4, 5, 11, 13 | `lw-site`, `lw-config`, `lw-run`, `lw-web/src/api`, `src/web/ui/src/rooms.ts`, ADR |
| 2 | Names and ids over time | M | 1 | Rename, delete, old free text; tests 2, 3 on each surface | `lw-site`, `lw-session`, `lw-web`, `lw-support-report`, `points.ts` |
| 3 | An honest estimate | S | – | Tests 9, 10 and 12, for a file by hand too | `lw-site`, `lw-web/src/api`, `site.ts` |
| 4 | Drawing: rooms, router, points, undo | L | 1, 2 | Tests 8, 14, 15; 390 px and 1440 px | `src/web/ui/src/plan_*.ts`, `lw-site` |
| 5 | Doors and wall material | M | 3, 4 | A wall and a door by keyboard; dB only with a material | same |
| 6 | Import, earlier plans, export | M | 2, 4 | Tests 6, 7; go back to the file in one step | `lw-site`, `lw-web/src/api`, UI |
| 7 | L shape and trace over an image | M | 4 | An image makes no request; the file has no image | UI, `lw-site` |
| 8 | Several floors of one home | M | 6 | A floor switch; the estimate counts the floor | UI, `lw-site` |

Step 1 is useful alone. Step 3 repairs a false statement of today and can come before the editor.
Steps 7 and 8 start only if a person asks for them. If steps 1 to 3 are enough for the owner, stop there.

## 12. Decisions for the owner

| # | Question | Options and price | Recommendation |
|---|---|---|---|
| 1 | How far do we go? | a) List only: steps 1 to 3. b) List, then drawing: steps 1 to 6; the drawing is the larger part. c) Nothing | **b, with a stop after step 3.** The list gives most of the value. Then you see if the drawing is necessary |
| 2 | Which file is in use when both exist? | a) The editor file; the page must name it. b) The file in `/etc`; then a save in the browser has no effect | **a.** The last clear action of the person wins, as with `control.json` |
| 3 | May "Everyone at home" change the plan? | a) Yes; a child can spoil it, and "Earlier plans" repairs it. b) No; one more exception in the rights table | **a.** They may start and stop measurements already, and the plan can be restored |
| 4 | What does a guest see? | a) Names and results. b) The drawing, as today | **a.** The drawing is private and the guest does not need it. Price: the map of a guest becomes a list |
| 5 | What is the default for wall material? | a) "Not sure": count of walls, no dB. b) Drywall: a number at once, often false (concrete is 14 dB, drywall 3 dB) | **a.** A missing number is better than a false one |

## 13. Against this design

1. **No verdict uses the plan.** The question "where does the connection fail" has the same answer without it.
2. **A free-text place already gives a comparison.** A smaller repair (permit Ukrainian letters, offer the last places) costs
   perhaps a tenth of steps 1 to 6. This number is a guess.
3. **Most people draw a plan one time.** The editor is a large part of UI code for a few minutes of use. Its touch,
   keyboard and screen reader behaviour must be tested for years.
4. **The estimate is weak.** A nice drawing makes a weak number look exact. The measurement gives the true answer.
5. **Two places for a plan** make each question "why does the map show this" harder.
6. **More private data on the disk**: a drawing of a home, which today most installations do not have.
7. **A collector task gives more.** The owner put the collector first. This work must not come before it.

The answer to 1 to 3 is the order of the steps: names first, a stop, and the drawing only if people use the list.
