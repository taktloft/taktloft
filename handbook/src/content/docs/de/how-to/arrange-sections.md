---
# SPDX-FileCopyrightText: 2026 Andreas Strasser
# SPDX-License-Identifier: CC-BY-4.0
title: Abschnitte arrangieren
description: Takte und Abschnitte verdoppeln, verschieben und löschen.
source: d1d408386f25
---

Ein **Abschnitt** ist ein benannter Block des Songs (Strophe, Refrain, …), der an einem Takt
beginnt. Die Engine kann ganze Abschnitte samt Noten, Tempowechseln, [Automation](/de/how-to/automation/) und [Polymeter](/de/how-to/polymeter/) verdoppeln,
verschieben und löschen; ein Bereich dafür folgt. Vorerst arbeitest du mit einer Auswahl von
Takten:

1. Wähle die Takte (zum Beispiel mit <kbd>Umschalt</kbd>+Klick, oder die Takte des Abschnitts
   durch Ziehen).
2. <kbd>Strg</kbd>+<kbd>D</kbd> verdoppelt sie hinter dem letzten gewählten Takt, in allen
   Spuren.
3. <kbd>Strg</kbd>+<kbd>Entf</kbd> löscht sie; der letzte Takt eines Songs bleibt.

Kopieren und Einfügen ganzer Takte ([Einfügemodi](/de/how-to/copy-and-paste/#einfügemodi))
verschiebt sie an eine andere Stelle. Der [Groove](/de/how-to/swing-and-grooves/) eines Abschnitts
geht mit, wenn du den Abschnitt duplizierst oder verschiebst, ebenso die Automationspunkte der
Takte: Beim Duplizieren werden sie kopiert, beim Verschieben wandern sie mit, und beim Löschen
von Takten werden die Punkte darin verborgen (Rückgängig holt sie zurück). Jeder Schritt lässt sich mit <kbd>Strg</kbd>+<kbd>Z</kbd>
rückgängig machen.
