---
# SPDX-FileCopyrightText: 2027 Taktloft contributors
# SPDX-License-Identifier: CC-BY-4.0
title: Eine Spur hinzufügen
description: Eine Gitarre, einen Bass, Drums oder ein anderes Instrument hinzufügen und Spuren verschieben oder entfernen.
source: cdf6fa684234
---

1. Klicke in der [Spurübersicht](/de/getting-started/panels/#die-spurübersicht) auf **+ Spur hinzufügen**.
2. Tippe einen Teil des Instrumentnamens, zum Beispiel *violine*. Oder wähle links eine Familie und rechts ein Instrument.
3. Klicke auf **Hinzufügen** (<kbd>Eingabe</kbd>). Die Spur kommt ans Ende, und der Cursor steht auf ihr.

Du hast die Wahl zwischen 128 Instrumenten und dem Drumset. Mit <kbd>Strg</kbd>+<kbd>Z</kbd> nimmst du die Spur wieder weg.

## Sound und Namen wählen

Alles unter der Liste ist optional. Du kannst es auch später ändern.

| Feld | Wofür es da ist |
|---|---|
| **Variante** | Ein anderer Sound desselben Instruments, zum Beispiel eine langsame Violine. Bei Drums heißt das Feld **Kit** |
| **Amp** | Der [Amp](/de/how-to/effect-plugins/#der-amp) einer E-Gitarre oder eines E-Basses, von **Clean** bis **High Gain** |
| **Name** | Der Name neben der Partitur und im Mixer |
| **Kurzname** | Die Abkürzung im Druck, zum Beispiel *E-Git.* |

Gitarren, Bässe und Drums starten mit den eigenen Sounds von Taktloft. Der Akustikbass und alle anderen Instrumente nutzen den
**SoundFont**. Das ist die eingebaute Sammlung gesampelter Instrumente. Wie du den Sound später änderst, steht unter
[Einen Sound für eine Spur wählen](/de/how-to/choose-a-sound/).

Die Suche findet auch Varianten und Kits. Mit *jazz* findest du zum Beispiel das Jazz-Drumset.

## Saiten und Tabs für jedes Instrument

In Taktloft schreibst du jedes Instrument außer Drums als Bünde auf Saiten, auch ein Klavier oder eine Trompete. Die Saiten helfen dir
nur beim Eingeben. Du hörst trotzdem ein Klavier oder eine Trompete.

| Instrument | Saiten |
|---|---|
| Die meisten Instrumente | Sechs, gestimmt wie eine Gitarre |
| Tiefe Instrumente wie Posaune, Tuba und Pauken | Vier, gestimmt wie ein Bass |
| Violine, Bratsche, Cello, Kontrabass und Banjo | Ihre eigenen |
| Klavier, Orgel und Harfe | Gitarrensaiten für die rechte Hand, Basssaiten für die linke |

Du kannst für jede Spur [das Tuning ändern](/de/how-to/change-the-tuning/). Um Tabs oder Standardnotation auszublenden, nimm **Notation** im
[Reiter Spur](/de/getting-started/inspector/#der-reiter-spur). Drums haben stattdessen ein Grid, siehe
[Drums eingeben](/de/how-to/enter-drums/).

Noten nach Tonhöhe statt als Tabs einzugeben, [geht noch nicht](https://github.com/taktloft/taktloft/issues/552).

## Spuren verschieben, einfügen und entfernen

Klicke in der [Spurübersicht](/de/getting-started/panels/#die-spurübersicht) mit rechts auf den Namen einer Spur:

| Was du willst | Wähle |
|---|---|
| Hier eine Spur hinzufügen | **Spur unter dieser Spur hinzufügen** oder **Spur über dieser Spur hinzufügen** |
| Die Spur um einen Platz verschieben | **Spur nach oben verschieben** oder **Spur nach unten verschieben** |
| Die Spur entfernen | **Spur entfernen** |

Beim Verschieben behält eine Spur ihren Sound, ihre Lautstärke und ihre Effekte. Wenn der Song gerade spielt, stoppt er. Drücke die
<kbd>Leertaste</kbd>, um ihn wieder abzuspielen. Die letzte Spur eines Songs kannst du nicht entfernen.

Du kannst auch <kbd>Strg</kbd>+<kbd>K</kbd> drücken und den Namen des Befehls tippen, zum Beispiel *spur nach oben*. Er wirkt dann auf die
Spur mit dem Cursor. Die Befehle haben keine Tasten. In den [Einstellungen](/de/getting-started/settings/) kannst du ihnen unter
**Tastenkürzel** eigene geben.

Weiter: [Gib Tabs ein](/de/how-to/enter-tab/) oder
[gib einer Spur ein anderes Instrument](/de/how-to/change-the-instrument/).
