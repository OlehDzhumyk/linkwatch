---
screen: PAIR
covers.web: crates/lw-web/src/pairing_pages.rs
enter.web: open /pair
---

# Approve a browser (server page)

The owner allows a new browser. A browser gives view access; only the host gives full access.
Texts are in Rust.
Design: [web-pairing.md](../design/web-pairing.md).

## States

All states: no demo data.

- PAIR-allow: the choice of access, a name, the allow button.
- PAIR-done: the browser got access.
- PAIR-refused: not the owner, request not found or already answered, bad code, only on the host, not at home, or load again.

## Scenarios

- PAIR-S1 Before the owner approves, the page shows the code, the user agent, the address and the age of the waiting browser.
  also: rust the_allow_page_escapes_the_user_agent
- PAIR-S2 View access is preselected. The full-access choice is there only for a request from the host.
  also: rust the_allow_page_approves_view_only_by_default
- PAIR-S3 The name the owner gives goes into the list of keys, with who approved it.
  also: rust the_allow_page_approves_view_only_by_default
- PAIR-S4 A visitor who is not the owner sees the command for the measuring computer, not the address of the waiting browser.
  also: rust the_allow_page_escapes_the_user_agent
- PAIR-S5 The approval works over plain HTTP from the address of the page.
  also: rust a_plain_http_approval_with_the_real_origin_is_accepted

## Must not happen

- PAIR-N1 A page of another site approves a browser.
  also: rust a_cross_site_approval_is_refused
- PAIR-N2 The user agent of the waiting browser runs as code on the owner's page.
  also: rust the_allow_page_escapes_the_user_agent
- PAIR-N3 A person without the owner credential approves a browser.
  also: rust only_the_owner_approves
- PAIR-N4 An approval given before a change of the token still lets the browser in.
  also: rust an_approval_before_a_token_change_cannot_claim
