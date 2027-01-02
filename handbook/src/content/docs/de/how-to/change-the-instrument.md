---
# SPDX-FileCopyrightText: 2027 Taktloft contributors
# SPDX-License-Identifier: CC-BY-4.0
title: Das Instrument einer Spur ändern
description: Aus einer Gitarrenspur einen Bass, ein Klavier oder ein anderes Instrument machen und die Noten behalten.
source: 3f70fef24031
---

Du kannst zum Beispiel aus einer Gitarre ein Klavier machen. Was du geschrieben hast, bleibt erhalten.

1. Klicke auf den Namen der Spur.
2. Klicke im Bereich **Bearbeiten** im Reiter **Spur** (<kbd>Umschalt</kbd>+<kbd>F3</kbd>) auf **Instrument ändern…**.
3. Wähle das Instrument und klicke auf **Ändern** (<kbd>Eingabe</kbd>).

Mit <kbd>Strg</kbd>+<kbd>Z</kbd> kommst du zurück.

## Was mit den Noten passiert

- **Tonhöhe:** Die Noten klingen gleich hoch. Eine Note, die für das neue Instrument zu hoch oder zu tief ist, rückt um eine oder mehrere
  Oktaven.
- **Große Akkorde:** Wenn das neue Instrument zu wenige Saiten für einen Akkord hat, fallen einige Noten weg.
- **Tuning:** Wenn beide Instrumente dieselben Saiten haben, bleiben Tuning, Capo und Bünde. Sonst bekommt die Spur die Saiten des neuen
  Instruments.

Eine Meldung sagt dir, wie viele Noten Taktloft verschoben oder weggelassen hat.

Eine Spur mit Noten kann nicht zwischen Drums und einem anderen Instrument wechseln. Eine leere Spur kann das.

## Was mit Sound und Name passiert

- **Sound:** Die Spur spielt den üblichen Sound des neuen Instruments. Wenn du im Fenster eine **Variante** oder ein **Kit** wählst, kommt
  der Sound aus dem [SoundFont](/de/how-to/choose-a-sound/#varianten-und-drumkits-des-soundfonts). Ein
  [Instrument-Plugin](/de/how-to/instrument-plugins/) bleibt.
- **Amp:** Eine E-Gitarre oder ein E-Bass mit dem eigenen Sound von Taktloft bekommt einen Amp, wenn keiner da ist. Bei allen anderen Instrumenten entfernt Taktloft den
  **Taktloft Amp**. Die übrigen Effekte bleiben.
- **Name:** Einen Namen, den du selbst vergeben hast, behält die Spur. Sonst ändert er sich mit dem Instrument.
- **Notensysteme:** Ein Klavier bekommt zum Beispiel zwei Systeme. Wenn die Noten von zwei Systemen nicht in eins passen, nennt eine Meldung
  den Takt, und nichts ändert sich.
