---
# SPDX-FileCopyrightText: 2026 Andreas Strasser
# SPDX-License-Identifier: CC-BY-4.0
issue: 423
added: 2026-12-04T13:30
---

**Taktloft starts even when the graphics driver lets it down**: on Linux it starts again by
itself with software rendering when the driver offers no WebGL2 (often in a virtual machine
with 3D acceleration on), and if even that fails, the start page, the mixer and the rest still
work while the score area says why it is empty, instead of a window where nothing works
([Install Taktloft](/getting-started/install/#linux)).
