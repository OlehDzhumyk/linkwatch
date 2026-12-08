# What linkwatch cannot see

This is the list of known limits. A good result from linkwatch does not cover these points.

The Markdown report (`linkwatch analyze`) and the support pack show a line only when the limit
applies to the session. The line is a note. It names no cause and changes no verdict.

| Limit | What it means | Line in the report |
|---|---|---|
| IPv6 is not probed yet (planned, task 0228). | A fault that hits only IPv6 does not show. | No. The session data holds no IPv6 address. |
| With one path, linkwatch cannot separate the router from the link of that path (Wi-Fi radio or cable). | A layer beyond the router can be named, but the router itself is not excluded ([ADR 0010](adr/0010-one-path-names-a-layer-with-gateway-evidence.md)). Measure Wi-Fi and cable at the same time to separate them. | Yes, when only one path measured. A path that never had a link does not count. |
| A DNS server that fails only part of the time, while another server answers, does not show. | The report names only a server that answered none of its queries. | No. |
| linkwatch does not check that the paths of one session are on the same network. | A cable on one router and Wi-Fi on a second router or a phone hotspot give a wrong comparison. Connect all paths to the same network. | No. The comparison of two or more sessions warns about different networks. |
| Sessions longer than about 30 days are not supported yet (continuous mode is planned, task 0326). | The memory that the analysis uses grows with the session. | Yes, when the session is longer than 30 days. |
