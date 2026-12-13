---
# SPDX-FileCopyrightText: 2026 Andreas Strasser
# SPDX-License-Identifier: CC-BY-4.0
title: Das Stylesheet
description: Papier, Ränder, Systemgröße, Kopf- und Fußzeile und welche Notation die Partitur zeigt; mit dem Song gespeichert, mit deiner eigenen Vorgabe.
source: 95eae5dd954d
---

Jeder Song hat ein **Stylesheet**, wie in Guitar Pro (dort Datei → Stylesheet): wie der Song
auf Papier aussieht und welche Notation die Partitur zeigt. Es wird mit dem Song gespeichert,
so sieht jeder, der ihn öffnet, dieselbe Partitur. Ein neuer Song beginnt mit den Vorgaben von
Taktloft oder mit [deinen eigenen](#deine-vorgabe).

## Öffnen

Öffne die [Bearbeiten-Leiste](/de/getting-started/inspector/) (<kbd>F2</kbd>), geh zum Reiter
**Song** (<kbd>Umschalt</kbd>+<kbd>F4</kbd>) und klapp den Abschnitt **Stylesheet** auf. Jede
Änderung ist ein Schritt zum Rückgängigmachen (<kbd>Strg</kbd>+<kbd>Z</kbd>).

## Seite

| Einstellung | Vorgabe | |
|---|---|---|
| **Papier** | A4 | A4, A3, A5, Letter, Legal oder Tabloid |
| **Querformat** | aus | Dreht das Papier |
| **Ränder** (oben, unten, links, rechts) | 15 mm | 0 bis 100 mm |
| **Notensystemgröße** | 7 mm | Die Höhe eines Fünfliniensystems auf Papier, 3 bis 12 mm: kleinere Systeme fassen mehr Takte pro Zeile |

Die Seiteneinstellungen gelten, sobald die Seitenansicht echte Papierseiten zeigt und der Song
gedruckt werden kann ([#143](https://github.com/taktloft/taktloft/issues/143),
[#151](https://github.com/taktloft/taktloft/issues/151)). Bis dahin füllt die Seitenansicht
die Breite des Fensters, egal welches Papier.

## Kopf- und Fußzeile

Jede Seite hat eine Kopf- und eine Fußzeile mit einem Text links, in der Mitte und rechts. Ein
Text kann Felder enthalten, die für jede Seite ausgefüllt werden, geschrieben wie in Guitar Pro:

| Feld | Wird zu |
|---|---|
| `%TITLE%`, `%SUBTITLE%`, `%ARTIST%`, `%ALBUM%` | Die Informationen des Songs (Reiter Song, **Informationen**) |
| `%WORDS%`, `%MUSIC%`, `%TABBER%`, `%COPYRIGHT%` | Wer Text und Musik schrieb, wer die Tabs schrieb, das Copyright |
| `%PAGE%`, `%PAGES%` | Die Nummer der Seite und wie viele Seiten es gibt |

Als Vorgabe zeigt die Fußzeile links das Copyright und in der Mitte „Seite/Seiten“; die
Kopfzeile ist leer. Wie die Seiteneinstellungen erscheinen Kopf- und Fußzeile auf Papierseiten
und im Druck.

## Notation

| Schalter | Vorgabe | |
|---|---|---|
| **Rhythmus in der Tabulatur unter Notenschrift ausblenden** | aus | Eine Tabulatur unter einem Fünfliniensystem zeigt nur die Bünde: keine Hälse, Balken, Fähnchen, Punkte oder Pausen (sie stehen in der Notenschrift darüber). Eine Spur, die nur als Tabulatur gezeigt wird, behält ihren Rhythmus. |
| **Akkorddiagramme ausblenden** | aus | [Akkorde](/de/how-to/chord-diagrams/) zeigen nur ihren Namen. |
| **Dynamik ausblenden** | aus | Kein *ppp* … *fff* und keine Gabeln unter den Systemen. Die [Dynamik](/de/how-to/enter-tab/#dynamik) spielt trotzdem. |
| **Tempo ausblenden** | aus | Keine [Tempoangaben](/de/how-to/automation/#tempoangaben-in-der-partitur) (♩ = 120) über dem System. Das Tempo spielt trotzdem. |
| **Taktnummern anzeigen** | an | Die Nummer über jedem Takt. |

Die Schalter ändern die Partitur sofort, in beiden Ansichten.

Der Rest des Stylesheets von Guitar
Pro (Abstände von Systemen und Notenzeilen, Schriften, die übrigen Schalter) folgt in
[#146](https://github.com/taktloft/taktloft/issues/146).

## Deine Vorgabe

- **Als meine Vorgabe speichern** merkt sich das Stylesheet des Songs als deines. Jeder neue
  Song (<kbd>Strg</kbd>+<kbd>N</kbd>) beginnt damit. Songs, die du öffnest, behalten ihr eigenes.
- **Meine Vorgabe verwenden** überträgt deine Vorgabe in den Song im Vordergrund (ein Schritt
  zum Rückgängigmachen).
- **Taktloft-Vorgaben** setzt den Song auf das Stylesheet von Taktloft zurück.

Deine Vorgabe wird auf diesem Computer gespeichert, mit deinen anderen Einstellungen.
