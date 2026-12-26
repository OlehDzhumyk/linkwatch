---
screen: SIGNIN
covers.web: crates/lw-web/src/signin.rs, crates/lw-web/src/pairing_pages.rs
enter.web: open /signin
---

# Sign in (server page)

A browser without access signs in with the token, or shows a code that the owner approves.
The page is in English or Ukrainian. Its texts are in Rust, not in the UI locale files.
Design: [web-token.md](../design/web-token.md), [web-pairing.md](../design/web-pairing.md).

## States

All states: no demo data (the demo has no server pages).

- SIGNIN-form: the token field.
- SIGNIN-wrong: the token is wrong.
- SIGNIN-nokey: the server has no token or cannot read it.
- SIGNIN-code: the pairing code with the command and a QR code.
- SIGNIN-wait: waiting, rejected, blocked, expired or gone request.

## Scenarios

- SIGNIN-S1 A browser with no access gets the sign-in page in place of the app, and the API refuses it.
  also: rust without_token_a_page_gets_the_sign_in_page_and_the_api_gets_401
- SIGNIN-S2 A person signs in with the token and lands on the page they asked for. The form also takes a pasted config line or command output. A link with the right token works too.
  also: rust the_sign_in_form_sets_the_cookie_and_goes_back, a_right_token_in_the_url_redirects_to_the_same_url_without_it
- SIGNIN-S3 A wrong token or an old cookie gets the page again, which says why.
  also: rust a_wrong_token_sets_no_cookie_and_is_not_shown
- SIGNIN-S4 The page follows the language of the browser.
  also: rust the_page_speaks_the_language_of_the_browser
- SIGNIN-S5 A browser that waits sees a code and how to approve it. A reload keeps the code. For a home-network address a closed QR code is there too.
  also: rust a_reload_keeps_the_code_and_a_typed_code_matches, the_page_shows_a_qr_for_a_lan_address_only
- SIGNIN-S6 After approval the waiting browser enters once, with its own key and not the owner token.
  also: rust the_approved_browser_gets_its_own_key_once
- SIGNIN-S7 A rejected browser reads why and can still use the token. Away from the host, its address gets no new code for 10 minutes.
  also: rust a_rejected_browser_reads_why_and_can_use_the_token, a_reject_blocks_the_whole_address_for_ten_minutes
- SIGNIN-S8 With open view, a browser reads without sign-in and can still sign in for control.
  also: rust open_view_and_no_token_behave_as_before

## Must not happen

- SIGNIN-N1 The token stays in the address bar, or a wrong token comes back in the page.
  also: rust a_token_in_the_signin_url_never_stays_in_the_url, a_wrong_token_sets_no_cookie_and_is_not_shown
- SIGNIN-N2 Sign-in sends the browser to another host.
  also: rust get_signin_keeps_a_local_next_and_never_another_host
- SIGNIN-N3 Another browser takes the approval of the one that waits.
  also: rust another_browser_cannot_claim_the_approval
- SIGNIN-N4 A page opened by a foreign host name gets a code.
  also: rust a_foreign_host_gets_no_code
