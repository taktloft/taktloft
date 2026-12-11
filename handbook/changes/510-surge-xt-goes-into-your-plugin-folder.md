---
# SPDX-FileCopyrightText: 2026 Andreas Strasser
# SPDX-License-Identifier: CC-BY-4.0
issue: 510
added: 2026-12-11T12:00
area: sound
---

**Surge XT goes into your plugin folder.** Taktloft now installs Surge XT into your standard
plugin folder (`~/.clap` on Linux, `%LOCALAPPDATA%\Programs\Common\CLAP` on Windows), where
your other music programs find it too, instead of a folder of its own. If an earlier Taktloft
downloaded it already, it moves over without downloading it again. If another Surge XT is on
the computer, Taktloft leaves it as it is and says where it is, because its version may
differ: in the settings, in the question at the first start, in the instrument picker and in
the Windows installer ([Install free instruments](/how-to/install-free-instruments/)).
