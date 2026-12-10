# What linkwatch cannot see

This is the list of known limits. A good result from linkwatch does not cover these points.

The Markdown report (`linkwatch analyze`) and the support pack show a line only when the limit
applies to the session. The line is a note. It names no cause and changes no verdict.

| Limit | What it means | Line in the report |
|---|---|---|
| IPv6 is not probed yet (planned, task 0228). | A fault that hits only IPv6 does not show. | No. The session data holds no IPv6 address. |
| With one path, linkwatch cannot separate the router from the link of that path (Wi-Fi radio or cable). | A layer beyond the router can be named, but the router itself is not excluded ([ADR 0010](adr/0010-one-path-names-a-layer-with-gateway-evidence.md)). Measure Wi-Fi and cable at the same time to separate them. | Yes, when only one path measured. A path that never had a link does not count. |
| The report of one session does not use a concurrent session. | The support pack or the comparison of two or more sessions on one network can correct the cause of a one-path outage (for example to a Wi-Fi fault, when a cable session stayed up). `linkwatch analyze` of one session keeps the layer with the router caveat. So the two can name a different cause for the same outage. | Yes in the one-session report: the router caveat on the row. The corrected row in the pack has no caveat. |
| A DNS server that fails only part of the time, while another server answers, does not show. | The report names only a server that answered none of its queries. | No. |
| linkwatch does not check that the paths of one session are on the same network. | A cable on one router and Wi-Fi on a second router or a phone hotspot give a wrong comparison. Connect all paths to the same network. | No. The comparison of two or more sessions warns about different networks. |
| Without retention, a session longer than about 30 days is not supported. | The memory that the analysis uses grows with the session. With retention on (continuous mode, `[storage.retention]`, ADR 0013), the live report reads only the last 7 days (3 days below 384 MiB of RAM), so this limit does not apply; an outage that started before the kept data shows as "before <time>", with less confidence. | Without retention: yes, when the session is longer than 30 days. With retention: the line "kept data starts" with the time and the rule, and the first line of the outage list. |
| A path trace (level `deep`) waits at most 300 ms for each echo. | A router that answers later than that shows as silent at its hop in the `path_trace` event. On a slow route (an RTT over 300 ms beyond the router, for example a loaded LTE or satellite link), a trace of a `degraded` path ends `silent` with the same rows as a dead internet link. | No. No rule reads the trace before 1.0; an analysis that reads traces comes after 1.0. |
| The web UI uses plain HTTP, with no encryption (HTTPS is not in 1.0). | A device that can see the traffic of your network can capture the web token. With it, it can start a new session, run the router check and the CVE lookup, and read all that the UI shows. A new token (`sudo linkwatch web token --new`) does not close a live data feed that is already open ([INSTALL, web UI security](INSTALL.md#web-ui-security-plain-http)). | No. It is not a limit of a measurement. |
