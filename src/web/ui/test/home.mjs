// Task 0572: home mode in the UI (docs/design/home-mode.md §3, §6, §8 item 8). The fake service below
// keeps the home network, so a check reads what a person sees and what the page sends.
//
// State table (written before the code). State: that of this request (`GET /api/home`). Choice: "full
// access for everyone" is on. The menu entry "Home mode" opens the same card as the badge.
//
// | State | Choice | host | full key | view key | no key |
// |---|---|---|---|---|---|
// | off | off | no badge. Now: the offer, if there is one and the person did not say "No". Card: "Turn on", or the reason of each network and no button | no badge, no offer. Card: only the measuring computer turns it on; "Devices" | no badge, no menu entry | cannot be (E1) |
// | off | on | cannot be: "off" ends the choice | as host | as host | cannot be |
// | home | off | "Home". Card: names, day, "Turn off", "Devices", the choice ("Only devices that you let in" is selected) | "Home". Card: "Turn off", "Devices"; no choice | "Home". Card without details and buttons | cannot be (E1) |
// | home | on | "Home · open to all". As above with "Full access for everyone" selected and its own "Turn off" | "Home · open to all". Both "Turn off", "Devices" | "Home · open to all". Card: who gets in, no button | "Home · open to all". Both "Turn off", the text that this browser then gets the sign-in page; no "Devices" |
// | away | off | "Not home". Card: paused; "Turn off", "Devices"; "Add this Wi-Fi" for a new name of the home router | "Not home". Card: this device is not in the home network; "Turn off", "Devices" | "Not home", no button | cannot be (E2) |
// | away | on | "Home · open to all", with "Not home" beside it. Card: also that nobody gets in without a sign-in now; the choice, its "Turn off" | the same badge; "Turn off" of the choice | the same badge, no button | cannot be (E2) |
// | router_changed | off | "Router changed". Now and card: "Yes, this is my new router", "This is not my router" | "Router changed". Card: only the measuring computer confirms; "Turn off", "Devices" | "Router changed", no button | cannot be (E2) |
// | router_changed | on | "Home · open to all", with "Router changed" beside it. The question says that "Yes" turns the choice off | the same badge; "Turn off" of the choice | the same badge, no button | cannot be (E2) |
// | unknown | off | no badge, no offer. Card (menu): not known now, the reasons, "Turn off", "Devices", the choice | no badge. Card (menu): not known now, "Turn off", "Devices" | nothing | cannot be (E2) |
// | unknown | on | "Home · open to all", with "Not known now" beside it; the choice | the same badge; "Turn off" of the choice | the same badge, no button | cannot be (E2) |
// | no home mode (server without a token, `view = "open"` without a key) | – | nothing, and no request that sends an open reader to the sign-in page | | | |
//
// Hard cases:
//
// | # | Case | The page |
// |---|---|---|
// | 1 | The network changes while the question is open | "Yes" is off and a text says why; the same network again: "Yes" is back |
// | 2 | It changes between the last look and "Yes" (409) | one request with the `seen` of the question; the state of now and a text; no second request |
// | 3 | Two host tabs, the other one turns the mode off | the open card shows "off"; an open question cannot be confirmed |
// | 4 | "No", then a reload | no offer; the card still has "Turn on" |
// | 5 | "Yes" pressed twice; a slow answer | one request |
// | 6 | No answer to a POST | the text says that it can have worked; the state is read again |
// | 7 | An answer to a GET that is older than a POST | dropped |
// | 8 | Access without a key stops and comes back in 30 s | a line on the page, no sign-in page; then the live stream starts again |
// | 9 | It does not come back | the sign-in page once, after 30 s; no request after it |
// | 10 | No answer (Wi-Fi fault of the host) for longer than 30 s | no sign-in page without a 401 |
// | 11 | The person without a key turns the choice off | the sign-in page at the next 401, without a wait |
// | 12 | `view = "open"`: the choice ends | the page stays, as an open reader |
// | 13 | A browser with a key gets a 401 | the sign-in page at once, as before |
// | 14 | A Wi-Fi name with markup | text, no element |
// | 15 | "Yes" for a new router, or a new Wi-Fi name, while the choice is on | the text before and after "Yes" says that the choice ends |
// | 16 | "Full access for everyone" is selected, then "Cancel" | nothing is sent; "Only devices that you let in" is selected again |
// | 17 | A browser without a key opens `#access` | "Now", no menu entry, no `/api/pair*` and no `/api/credentials*` |
// | 18 | A hidden page | no request; back: one at once |
// | 19 | 360 px, dark, keyboard | pictures and a browser run; native buttons and dialog |
