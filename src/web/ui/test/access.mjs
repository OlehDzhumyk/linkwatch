// Task 0569: the access page (`#access`, docs/design/home-mode.md §5). The fake service below keeps
// the waiting devices and the keys, so a check reads what a person sees and what the page sends.
//
// Hard cases (written before the code). "Let in" = the button; "off" = disabled.
//
// | # | Case | The page |
// |---|---|---|
// | 1 | Two devices wait, no code typed | both in the list with "Reject"; no "Let in" in the list; the one "Let in" is off |
// | 2 | Two devices wait, the code of the second | names the second only; approve sends the `id` of the second |
// | 3 | The matched device leaves before "Let in" (the next list lacks its id) | no match, "Let in" off, text "does not wait any more" |
// | 4 | It leaves between two lists | approve answers 404: the text says so, no match, nobody is let in, no second request |
// | 5 | A list that was asked for before the match lacks the device | the match stays (the list is older) |
// | 6 | The code changes after a match | no match and "Let in" off in the same event |
// | 7 | The answer for the old code comes after the change | ignored |
// | 8 | "Let in" is pressed twice | one request |
// | 9 | match 404 or 400 | "No waiting device shows this code." |
// | 10 | approve 409 | the text names both causes (it has access already, the list is full) |
// | 11 | approve 403 | full: only the measuring computer; view: load the page again |
// | 12 | 429 (plain text body) | "wait a minute" |
// | 13 | 401 | the sign-in page, once (`client.signInOn`) |
// | 14 | No network | the text says so; the last list stays; the next poll clears it |
// | 15 | `K7MQ`, `k7 mq`, `k7mq-`, `o` for `0` | one match request; the service reads the letters |
// | 16 | 3, 5, 6 or 7 characters | no request |
// | 17 | A phone (own key `full`) | no "Full access"; the text says who gives it; "Revoke" for view keys and the own key only |
// | 18 | The host (own key `host`) | "Full access" is a choice, "View only" is the default and comes back after each device |
// | 19 | A person revokes the own key | the request names it; the next list answers 401: the sign-in page |
// | 20 | "Revoke all" | one question, then one request; "Cancel" sends nothing; the host key stays in the list |
// | 21 | A list with 1 key (the own) and with 36 | a text for "no other device"; 36 rows |
// | 22 | No key is the own one (an old cookie that works on) | the text says that the list is full |
// | 23 | The page is left or hidden | no request; back: one list at once |
// | 24 | A guest or no key types `#access` | the view "Now", no menu entry, no request for a list |
// | 25 | A label, name or Wi-Fi name with markup | text, no element |
// | 26 | An answer with a `code` (a proxy that adds the token) | the code is not on the page |
// | 27 | Long name at 360 px; keyboard only | CSS `overflow-wrap`; native buttons, form and dialog; each button names its device |
