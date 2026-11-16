<!--
SPDX-FileCopyrightText: 2026 Andreas Strasser
SPDX-License-Identifier: GPL-3.0-or-later
-->

# Built-in cabinets

Impulse responses embedded in `crates/amp` (`src/builtin/cabinet.rs`). All three come from
Guitarix and are GPL-2.0-or-later, combined into Taktloft under GPL-3.0-or-later.

| File | Guitarix source | Samples | SHA-256 |
|---|---|---|---|
| `guitarix-1x12.wav` | `cab_data_1x12` | 768 | `59c4866d6eb4d6add6896570a94203be3690a9aaa7bac274a500e23ddd48ff3b` |
| `guitarix-4x12.wav` | `cab_data_4x12` | 1000 | `d53ecd890d9b95eab22f2e2d644e80009b73b72b28c0cbd9843ea57a06c6a08e` |
| `guitarix-4x10-bass.wav` | `cab_data_Bassman` | 192 | `d517f8cc622b7fd3cb2a418d81bea2957d5ce4e323b332dc46d33dcb60334bab` |

Source: `src/LV2/faust/cab_data.cc` (before the `trunk` reorganisation, `trunk/src/...`) of the
Guitarix repository, https://github.com/brummer10/guitarix, copyright 2012 Hermann Meyer,
Andreas Degert, Pete Shorthose, Steve Poskitt. The WAV files are the arrays of that file
written out as mono float WAV (nothing else changed), 2026-11-16.

## Not shipped: Brutal BG412S

The CC0 4x12 IR "Cabinet IR BG412S Godmode DV77+V30 Mix" by jesterdyne,
https://freesound.org/people/jesterdyne/sounds/618897/, is CC0 1.0 (licence link on the page,
checked 2026-11-16), but Freesound only serves the lossless file to logged-in users and no
account is configured for the project. To add it: download the WAV while logged in, record
its SHA-256 here, and add it as `Cabinet::Brutal4x12`.
