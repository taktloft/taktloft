---
# SPDX-FileCopyrightText: 2026 Andreas Strasser
# SPDX-License-Identifier: CC-BY-4.0
issue: 330
added: 2026-11-28T16:03
---

**Linux: playback without dropouts.** Taktloft now plays in blocks of 1024 frames and gets
real-time priority for its audio threads through rtkit, which most desktops run; before, it
used a block size PipeWire couldn't keep up with and ran at normal priority, so playback
stuttered ([Sound on Linux](/getting-started/install/#linux)).
