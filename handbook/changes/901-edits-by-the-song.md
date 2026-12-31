---
# SPDX-FileCopyrightText: 2026 Taktloft contributors
# SPDX-License-Identifier: CC-BY-4.0
issue: 901
added: 2026-12-31T19:00
---

**Drum grid: every edit goes by the hits the song has.** After an undo the grid shows the old hits for a
moment. An edit made in that moment could do nothing, or change hits that were already gone: pressing
<kbd>7</kbd>, undoing it and pressing <kbd>7</kbd> again at once left the hits as they were. Now every
click, key, stroke and drag does what it does once the grid has caught up.
