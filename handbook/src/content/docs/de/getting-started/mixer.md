---
# SPDX-FileCopyrightText: 2027 Taktloft contributors
# SPDX-License-Identifier: CC-BY-4.0
title: Die Spuren mischen
description: Lautstärke und Pan einstellen, Spuren stummschalten, und was ein Mixer-Kanal enthält.
sidebar:
  order: 4
source: bf935191e795
---

Öffne den **Mixer** mit <kbd>F8</kbd>. Jede Spur hat dort einen Kanal mit ihren Reglern. Der **Master** rechts regelt
den ganzen Song. Du hörst jede Änderung sofort, auch während der Song spielt.

## Dein erster Mix

1. Drücke die <kbd>Leertaste</kbd>, um den Song abzuspielen.
2. Zieh den **Fader** einer Spur nach oben oder unten. Die Spur wird lauter oder leiser.
3. Zieh den runden **Pan**-Regler nach oben oder unten. Die Spur wandert nach rechts oder links.
4. Klicke auf **S** (Solo), um nur diese Spur zu hören. Klicke noch einmal, und du hörst wieder alle.
5. Klicke auf **M** (Mute), um eine Spur stummzuschalten.
6. Drücke <kbd>Strg</kbd>+<kbd>S</kbd>. Dein Mix ist mit dem Song gespeichert.

Eine Guitar-Pro-Datei bringt ihre eigene Lautstärke und ihr eigenes Pan mit. Um deine Änderungen zu behalten, speichere
sie als Taktloft-Song.

Wenn eine Zahl über einer Pegelanzeige fast bei 0 ist, zieh die Fader herunter. Über 0 kann der Sound verzerren.

## Ein Kanal

Jeder Streifen im Mixer ist ein **Kanal**. Der Sound durchläuft ihn in dieser Reihenfolge:

| Teil | Was er macht |
| --- | --- |
| **Eingang** | **Eingangstrim** macht die Spur vor den Effekten bis zu 18&nbsp;dB lauter oder leiser. **Ø Umkehren** dreht das Signal um. Das hilft, wenn zwei ähnliche Spuren zusammen dünn klingen |
| **Inserts** | Die [Effekte](/de/how-to/effect-plugins/) der Spur, von oben nach unten. Jeder davon ist ein **Insert** |
| Pan | Der Platz zwischen links und rechts |
| **M**, **S** | Mute und Solo |
| Fader | Die Lautstärke, von Stille bis +10&nbsp;dB |
| **Sends**, **Ausgang** | [Wohin der Sound noch geht](/de/how-to/buses-and-sends/) |

- Du kannst mehrere Spuren auf Solo schalten. <kbd>Alt</kbd>+Klick auf **S** schaltet nur diese eine auf Solo.
- Wenn eine Spur Mute und Solo zugleich hat, hörst du sie.
- Das Metronom läuft auch bei Solo weiter.
- Der **Master** hat kein Pan, kein Mute und kein Solo.

## Alle Teile eines Kanals sehen

In einem niedrigen Bereich sind die Kanäle klein. Klicke auf den Namen eines Kanals, um seine anderen Teile in der
Spalte daneben zu sehen. Wenn die Spalte zu bleibt, klicke oben rechts im Mixer auf den Knopf mit dem Namen des Kanals.

Um an jedem Kanal alles zu sehen, zieh den oberen Rand des Mixers nach oben, bis die Kanäle umschalten. Um in einem hohen Bereich
kleine Kanäle zu sehen, klicke auf **Volle Kanalzüge**. Um einen Teil an allen Kanälen einzuklappen, klicke links auf seinen
Namen, zum Beispiel auf **Sends**.

## Reihenfolge, Farben und Namen

- **Zu einer Spur gehen:** Klicke auf ihren Namen.
- **Einen Kanal verschieben:** Zieh an seinem Namen.
- **Mehrere Kanäle auswählen:** Halte <kbd>Strg</kbd> oder <kbd>Umschalt</kbd> und klicke auf ihre Namen.
- **Die Farbe ändern:** Klicke auf das Symbol des Kanals.
- **Auch die Noten färben:** Klicke mit der rechten Maustaste auf den Kanal und wähle **Tabs und Noten einfärben**.

## Fader und Pan-Regler

Dieselben Regler findest du bei den [Spurnamen](/de/getting-started/views/#spurnamen), in der
[Spurübersicht](/de/getting-started/panels/#die-spurübersicht) und im
[Bereich „Bearbeiten“](/de/getting-started/inspector/#der-reiter-spur). Die kleinen Lautstärkeregler bei den Spurnamen
und in der Spurübersicht haben keine feinen Schritte.

| Was du willst | So geht es |
| --- | --- |
| In feinen Schritten ändern | Halte <kbd>Umschalt</kbd> und zieh |
| Zurück auf 0&nbsp;dB oder in die Mitte | Doppelklicke |
| Einen Wert eintippen | Klicke auf die Zahl oder mit rechts auf den Regler. Tippe den Wert und drücke <kbd>Eingabe</kbd> |
| Rückgängig machen | <kbd>Strg</kbd>+<kbd>Z</kbd>, außer bei Mute und Solo |

Für die Lautstärke tippst du zum Beispiel `-6.5` oder `-inf` (Stille). Für Pan tippst du `30 L`, `45 R` oder `0` für
die Mitte.

Mit <kbd>Tab</kbd> gehst du von Regler zu Regler, mit <kbd>Esc</kbd> zurück zur Partitur:

| Taste | Fader | Pan |
| --- | --- | --- |
| <kbd>↑</kbd> <kbd>↓</kbd> | 0,5&nbsp;dB | 5&nbsp;% |
| <kbd>Umschalt</kbd>+<kbd>↑</kbd> <kbd>↓</kbd> | 0,1&nbsp;dB | 1&nbsp;% |
| <kbd>Bild auf</kbd> <kbd>Bild ab</kbd> | 3&nbsp;dB | |
| <kbd>Pos1</kbd>, <kbd>Ende</kbd> | +10&nbsp;dB, Stille | |
| <kbd>←</kbd> <kbd>→</kbd> | | Nach links oder rechts |
| <kbd>Entf</kbd> | | Mitte |

Mit <kbd>Eingabe</kbd> drückst du den Knopf, auf dem du stehst, zum Beispiel **M** oder **S**. Auf der Zahl eines Faders
kannst du damit den Pegel eintippen.

Ein **A** an einem Regler bedeutet, dass ihn eine [Automation](/de/how-to/automation/) bewegt, während der Song spielt.
Das ist eine Kurve, die du über die Takte zeichnest. Der Fader macht dann die ganze Spur zusätzlich lauter oder leiser.
Beim Pan ersetzt die Kurve die Stellung des Reglers.

## Pegelanzeigen

Die Anzeige neben einem Fader zeigt, wie laut die Spur nach dem Fader ist. Sie ist bis −18&nbsp;dB grün, bis −3&nbsp;dB
gelb und darüber rot. Die Zahl zeigt den lautesten Moment der letzten 1,5&nbsp;Sekunden.

Wenn das Licht oben an der Anzeige rot wird, war die Spur zu laut und hat vielleicht verzerrt. Zieh den Fader herunter
und klicke dann auf das Licht, um es auszuschalten.

Weiter: [Nimm Effekte dazu](/de/how-to/effect-plugins/) oder
[ändere, wie die Partitur aussieht](/de/getting-started/views/).
