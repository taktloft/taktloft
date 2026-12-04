---
# SPDX-FileCopyrightText: 2026 Andreas Strasser
# SPDX-License-Identifier: CC-BY-4.0
title: Swing und Grooves
description: Einem Abschnitt einen Swing-Anteil und eine Groove-Vorlage geben, damit er so klingt, wie du ihn willst.
source: cad1551ceac6
---

Geschriebene Achtelnoten sind alle gleich lang, aber eine Band spielt sie kaum so. Ein
**Groove** gibt einem Abschnitt ein Feeling: **Swing**, der die Noten auf den Zwischenschlägen
verschiebt, und eine optionale **Vorlage**, die Noten so verschiebt und betont, wie es ein Stil
tut. Das ändert, wie der Song *klingt*, nicht wie er geschrieben ist: die Noten bleiben dort,
wo du sie hingesetzt hast.

Ein Groove gehört zu einem **Abschnitt** (einem benannten Block des Songs, der an einem Takt
beginnt und bis zum nächsten Abschnitt dauert) und gilt für alle Spuren, Gitarren wie
Schlagzeug. Die Klicks des Metronoms bleiben gerade.

## Einem Abschnitt einen Groove geben

1. Der Takt muss in einem Abschnitt liegen: Setze den Cursor auf den ersten Takt des Blocks und
   tippe im Reiter **Takt** des Bereichs Bearbeiten einen Namen bei **Abschnittsname** ein. Takte
   vor dem ersten Abschnitt haben keinen.
2. Setze den Cursor irgendwo in den Abschnitt. Öffne im Reiter **Takt** die zugeklappte Zeile
   **Groove**.
3. Hake **Dem Abschnitt einen Groove geben** an. Die Regler darunter erscheinen.
4. Wähle das **Raster** (*Swing auf*): **Achteln** verschiebt die zweite Achtel jeder Viertelnote,
   **Sechzehnteln** die zweite Sechzehntel jeder Achtelnote.
5. Stelle den **Swing** mit dem Regler ein oder tippe eine Zahl von 50 bis 75 %.
6. Wähle optional eine **Vorlage** und mit **Stärke der Vorlage**, wie stark sie wirkt.

Jede Änderung ist ein Schritt für Rückgängig. Zum Entfernen hakst du das Kästchen wieder ab.

## Swing

Swing ist so definiert wie der Swing-Regler einer Drum Machine. Zwei Noten des Rasters bilden
ein Paar; der Swing sagt, *wo die zweite Note des Paars innerhalb des Paars liegt*:

| Swing | Feeling | Lange und kurze Note |
| --- | --- | --- |
| 50 % | Gerade: beide Noten gleich lang | 1 : 1 |
| 58 % | Leichter Hip-Hop-Swing | etwa 1,4 : 1 |
| 66,7 % | Triolen-Feeling: klassischer Shuffle oder Jazz-Swing | 2 : 1 |
| 75 % | Punktiert: hart und springend | 3 : 1 |

Nur Noten zwischen den Schlägen werden verschoben; Noten auf dem Schlag bleiben. Die Note vor der
verschobenen wird länger, die danach kürzer: aus einem Paar Achteln wird eine lange und eine
kurze Note, und nichts überlappt. Noten, die kürzer sind als das Raster (Sechzehntel in einer
geswingten Achtel), wandern im selben Verhältnis mit.

## Vorlagen

Eine Vorlage ist eine kleine Tabelle für einen Schlag oder einen Takt: Für jeden Schritt ihres
Rasters sagt sie, wie viel früher oder später die Note gespielt wird und wie laut. Taktloft hat
acht, eigens dafür gemacht:

| Vorlage | Was sie tut |
| --- | --- |
| Zurückgelehnt | Alles ein bisschen spät, die Zwischen-Sechzehntel noch später, und leiser. |
| Nach vorn (treibend) | Alles ein bisschen früh, die Zwischen-Sechzehntel am meisten. |
| Funk-Sechzehntel | Die erste und dritte Sechzehntel jedes Schlags betont, die zweite und vierte als Geisternoten, mit leichtem Swing. |
| Hip-Hop | Sechzehntel-Swing bei etwa 58 % mit leiser Zwischennote, wie bei einer Drum Machine. |
| Shuffle | Die Zwischen-Achteln um ein Drittel Achtel spät (Triolen-Shuffle) und leiser. |
| Bossa Nova | Ein sanfter Achtelpuls über den Takt, die Zwischennoten leicht spät. |
| Reggae (One Drop) | Der dritte Schlag lehnt sich, die Zwischenschläge sind stark und etwas spät. |
| Rock-Backbeat | Akzente auf den Schlägen 2 und 4 eines 4/4-Takts. |

**Stärke der Vorlage** (0 bis 100 %) skaliert Timing und Lautstärke: Bei 0 % tut die Vorlage
nichts, bei 50 % verschiebt und betont sie halb so stark. Die Vorlage wirkt nach dem Swing, du
kannst beides also verbinden, zum Beispiel die Hip-Hop-Vorlage in einem Abschnitt mit 58 % Swing.

Eine Vorlage ändert die Anschlagstärke der Noten, die genau auf einem ihrer Schritte beginnen
(Achtel bei den Achtel-Vorlagen, Sechzehntel bei den Sechzehntel-Vorlagen); andere Noten behalten
ihre Lautstärke, werden aber mit ihren Nachbarn verschoben. Die Vorlagen für einen Schlag oder
einen Takt beginnen an jedem Taktstrich neu; die Takt-Vorlagen sind für 4/4 gemacht.

## Das Triolen-Feeling von Guitar Pro

Guitar Pro speichert an einem Takt ein festes *Triolen-Feeling* (Triolen-Achtel, punktierte
Sechzehntel usw.), und Taktloft behält es, wenn es eine solche Datei öffnet. **Ein Groove ersetzt
das Triolen-Feeling der Takte seines Abschnitts**, wenn der Song spielt. Der Bereich Bearbeiten sagt das:
Der Reiter **Takt** zeigt dann einen Hinweis unter **Triolen-Feeling**. Ein Abschnitt ohne
Groove spielt das Triolen-Feeling seiner Takte wie bisher.

Guitar-Pro-Dateien haben keinen Swing-Anteil, importierte Songs kommen also ohne Grooves. Gib
einem Abschnitt einen und stelle das Triolen-Feeling der Takte auf *Keine*, wenn du magst.

## Abschnitte kopieren und verschieben

Ein Groove gehört zu seinem Abschnitt: Wenn du einen Abschnitt duplizierst oder verschiebst, geht
der Groove mit. Entfernst du einen Abschnitt (**Abschnittsname** am ersten Takt leeren), geht sein
Groove mit; die Takte gehören dann zum Abschnitt davor.

Einen Song mit Groove kann nur eine Version von Taktloft öffnen, die Grooves kennt: eine ältere
lehnt ihn ab, statt ihn ohne den Groove zu spielen.

## Siehe auch

- [Der Bereich Bearbeiten](/de/getting-started/inspector/#der-reiter-takt)
- [Abschnitte arrangieren](/de/how-to/arrange-sections/)
