<!--
SPDX-FileCopyrightText: 2026 Andreas Strasser
SPDX-License-Identifier: GPL-3.0-or-later
-->

# Fonts

The fonts the score is drawn with. All are unchanged copies of the upstream files, under
the SIL Open Font License 1.1, which allows bundling them with a program (OFL FAQ 1.4, 1.10);
their licence texts with copyright and Reserved Font Names are next to them. The glyph atlas
the UI draws with is made from them when the `layout` crate is built (`build.rs`); a graphic
made from a font's outlines is not itself under the OFL (OFL FAQ 1.1). Sources and dates:
[`knowledge/music-fonts.md`](../../../knowledge/music-fonts.md).

| File | What | Version | From |
|---|---|---|---|
| `Bravura.otf` | Music symbols (SMuFL) | 1.482 (2026-08-24) | [steinbergmedia/bravura releases](https://github.com/steinbergmedia/bravura/releases/tag/bravura-1.482) |
| `NotoSans-SemiBold.ttf` | Text: tab numbers, bar numbers, section names | 2.015 | [notofonts.github.io](https://github.com/notofonts/notofonts.github.io/tree/main/fonts/NotoSans/hinted/ttf) |
| `NotoSerif-SemiBold.ttf` | The same texts, if the song's stylesheet says so | 2.015 | npm [`@expo-google-fonts/noto-serif`](https://www.npmjs.com/package/@expo-google-fonts/noto-serif) 0.4.2; its licence text is `NotoSans-OFL.txt`, too |

Don't modify them: a modified OFL font must not carry its Reserved Font Name ("Bravura").
