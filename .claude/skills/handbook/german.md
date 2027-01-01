<!--
SPDX-FileCopyrightText: 2026 Taktloft contributors
SPDX-License-Identifier: GPL-3.0-or-later
-->

# Das deutsche Handbuch schreiben

Alle Regeln aus `SKILL.md` gelten auch hier. Dazu kommt:

## Neu schreiben, nicht übersetzen

1. Lies den englischen Abschnitt und merk dir, was der Leser danach kann.
2. Schau weg und schreib auf, wie du es jemandem im Proberaum erklären würdest.
3. Vergleiche mit dem Englischen: Fehlt etwas? Ist etwas dazugekommen?

Inhalt, Reihenfolge, Überschriften und Links sind gleich. Satzbau und Satzgrenzen sind frei.

## Ton und Satzbau

- **Du,** kleingeschrieben, im Imperativ: „Klicke auf **Loop**.“ Nie „Sie“, „man“ oder „wir“.
- **Verben statt Substantive:** „Wenn du die Spur löschst“, nicht „Beim Löschen der Spur“ und nie
  „zur Durchführung der Löschung“.
- **Aktiv und Präsens:** „Taktloft speichert den Song“, nicht „Der Song wird gespeichert“. Auch
  „lässt sich speichern“ und „ist zu speichern“ vermeiden.
- **Bedingung zuerst, mit „wenn“:** „Wenn der Takt voll ist, drücke →.“ Nicht „Ist der Takt voll,
  …“.
- **Das Verb früh:** keine langen Einschübe zwischen den Teilen des Verbs. „Die Ansicht scrollt
  mit, solange …“
- **Ein Nebensatz** pro Satz genügt. Höchstens 20 Wörter, denn deutsche Wörter sind länger.
- **„Er“, „sie“, „es“** nur, wenn klar ist, was gemeint ist. Sonst das Wort wiederholen.
- Füllwörter weg: „einfach“, „natürlich“, „nun“, „dabei“, „entsprechend“, „jeweils“.

## Englische Wörter

**Die Probe:** Was sagt ein deutscher Gitarrist oder Drummer im Proberaum, und was steht in
deutschen Workshops und DAW-Handbüchern? Dieses Wort nehmen wir.

- **Englisch bleibt,** was Musiker englisch sagen: Mixer, Loop, Mute, Solo, Sound, Riff, Groove,
  Fill, Tuning, Capo, Preset, Plugin, Palm Mute, Let Ring, Hammer-on, Bending, Slide, Velocity.
- **Deutsch bleibt,** was Musiker deutsch sagen: Takt, Schlag, Abschlag, Aufschlag, Spur, Saite,
  Bund, Note, Pause, Akkord, Tonart, Taktart, Lautstärke, Wiederholung, Haltebogen, Auftakt, Flageolett.
- **Für die Bedienung gilt normales Deutsch:** öffnen, speichern, kopieren, einfügen, ziehen,
  auswählen, rückgängig machen. Nicht „canceln“, „selektieren“, „droppen“.
- **Keine erfundenen Wörter.** „Schlagzeug-Raster“ sagt niemand.
- **Die Spieltechnik heißt Let Ring.** „Ausklingen lassen“ beschreibt nur eine lange Note, die
  langsam verklingt.
- Die ganze Liste steht in `knowledge/german-music-terminology.md`. Fehlt ein Wort, mach die
  Probe, trag es dort ein und nutze es überall.

**Ein Wort, eine Sache:** **Schlag** ist die Zählzeit im Takt, **Hit** der Schlag auf eine Trommel.
**Tab** ist die Tabulatur, **Reiter** der Karteireiter am Bildschirm.

## Schreibweise

- **Namen aus der App** genau wie in `ui/messages/de.json`. Passt ein Name nicht zur Liste, ändere
  ihn dort, im selben Pull Request.
- Englische Substantive groß, mit Artikel und deutschem Plural: der Loop, die Loops; das Bending,
  die Bendings; das Preset, die Presets.
- Zusammensetzungen mit englischen Wörtern mit Bindestrich: Drum-Grid, Mixer-Kanal,
  Tuning-Menü. Fest eingebürgerte ohne: Gitarrensound.
- Lange Ketten auflösen: „die Lautstärke der Spur“, nicht „Spurlautstärkeregler“.
- Anführungszeichen „so“, Dezimalkomma, geschütztes Leerzeichen vor Einheiten (50&nbsp;%).
- Tasten: <kbd>Strg</kbd>, <kbd>Umschalt</kbd>, <kbd>Alt</kbd>, <kbd>Entf</kbd>,
  <kbd>Eingabe</kbd>, <kbd>Esc</kbd>, <kbd>Leertaste</kbd>, <kbd>Bild auf</kbd>, <kbd>Pos1</kbd>.

## Beispiel

Übersetzt:

> Ein Schlag auf einem Schritt, den eine längere Pause oder Note überdeckt, teilt sie; ein
> gelöschter Schlag fügt die Pausen daneben wieder zusammen (bis zur Viertelpause).

Neu geschrieben:

> Du kannst einen Hit auch mitten in eine lange Note setzen. Taktloft kürzt dann die lange Note.

## Prüfen

Lies den Text laut. Wenn du stockst oder das Englische durchhörst, schreib den Satz neu.
