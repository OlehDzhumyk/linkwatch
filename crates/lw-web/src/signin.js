// linkwatch sign-in page: asks every 2 s (`data-poll-ms`, limits::PAIR_POLL_S) whether the owner approved this browser (task 0443,
// docs/design/web-pairing.md §2). On "approved" it opens the claim link; the server sets the cookie.
// It reads only a state word and a number: the token never reaches this script.
(function () {
  "use strict";
  var box = document.getElementById("pair");
  var line = document.getElementById("pair-state");
  var next = document.getElementById("pair-next");
  if (!box || !line || !next) {
    return;
  }
  var timer = null;
  function stop(text) {
    clearInterval(timer);
    line.textContent = text;
    next.setAttribute("href", "/signin?lang=" + document.documentElement.lang);
    next.textContent = "↻";
  }
  function show(s) {
    if (s.state === "approved") {
      clearInterval(timer);
      window.location.assign(next.getAttribute("href"));
    } else if (s.state === "waiting") {
      line.textContent = box.getAttribute("data-waiting").replace("{min}", String(Math.ceil(s.left_s / 60)));
    } else if (s.state === "rejected" || s.state === "expired" || s.state === "gone") {
      stop(box.getAttribute("data-" + s.state));
    }
  }
  function tick() {
    if (document.hidden) {
      return;
    }
    fetch("/signin/pair/status", { credentials: "same-origin", cache: "no-store" })
      .then(function (r) { return r.ok ? r.json() : null; })
      .then(function (s) { if (s) { show(s); } })
      .catch(function () {});
  }
  timer = setInterval(tick, Number(box.getAttribute("data-poll-ms")) || 2000);
})();
