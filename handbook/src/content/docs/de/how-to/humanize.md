---
# SPDX-FileCopyrightText: 2027 Taktloft contributors
# SPDX-License-Identifier: CC-BY-4.0
title: Eine Spur lebendig klingen lassen
description: Eine Spur etwas lockerer oder genauer spielen lassen.
source: 4359b0e96b95
---

Niemand spielt genau auf den Schlag, und niemand spielt alle Noten gleich laut. **Humanize** fügt beim Abspielen diese kleinen Unterschiede hinzu. Die Noten in
der Partitur bleiben, wie sie sind.

1. Klicke auf den Namen der Spur.
2. Zieh im Bereich **Bearbeiten** im Reiter **Spur** (<kbd>Umschalt</kbd>+<kbd>F3</kbd>) **Humanize (%)**.

Bei 0&nbsp;% spielt die Spur genau das, was da steht. Bei 100&nbsp;% spielt sie sehr locker. Neue Spuren haben 50&nbsp;%.

Nimm 0&nbsp;% für alles, was eine Maschine spielt, zum Beispiel eine Drum Machine oder eine Synth-Sequenz.

## Was sich ändert

| Instrument | Was verschieden ist |
|---|---|
| Alle Instrumente | Timing und Lautstärke |
| Gitarren und andere Zupfinstrumente | Auch die Länge der Noten und die Geschwindigkeit des Strummings |
| **Taktloft Guitar** und **Taktloft Bass** | Auch der Anschlag mit Plektrum oder Finger und das Palm Mute |
| Klavier und andere Tasteninstrumente | Auch die Länge der Noten. Die Noten eines Akkords kommen nicht ganz zusammen |
| Drums | Jede Trommel hat ihr eigenes Timing |
| Streicher, Blechbläser, Holzbläser, Chöre und Synths | Auch die Länge der Noten |
| Soundeffekte | Nichts |

## Gedoppelte Gitarren

Wenn zwei Spuren dasselbe spielen, klingen sie wie zwei Musiker, ein paar Millisekunden auseinander. Mit mehr **Humanize** sind sie weiter auseinander. Bei
0&nbsp;% klingen sie manchmal wie eine einzige Gitarre.

## Jedes Mal gleich

Eine Spur spielt bei jedem Abspielen dieselben Unterschiede, auch beim [Export](/de/how-to/export-audio/). Wenn du den Wert änderst, bleiben es
dieselben, nur kleiner oder größer.
