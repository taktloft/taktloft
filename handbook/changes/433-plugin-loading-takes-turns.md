---
# SPDX-FileCopyrightText: 2026 Andreas Strasser
# SPDX-License-Identifier: CC-BY-4.0
issue: 433
added: 2026-12-05T08:53
area: plugins
---

**A crash while Taktloft looks for plugins is fixed**: loading a plugin while the search for
installed plugins was still running could take Taktloft down. They now take turns.
