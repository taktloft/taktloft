---
# SPDX-FileCopyrightText: 2027 Taktloft contributors
# SPDX-License-Identifier: CC-BY-4.0
title: Effekte hinzufügen und den Amp einstellen
description: Den eingebauten Amp und eigene VST3- und CLAP-Plugins auf einer Spur oder dem ganzen Song nutzen.
source: f3404a96ceb8
---

Gib einer Spur im [Mixer](/de/getting-started/mixer/) einen Reverb, einen Kompressor oder einen anderen Effekt. E-Gitarren und E-Bässe mit dem
[eigenen Gitarren- oder Bass-Sound von Taktloft](/de/how-to/choose-a-sound/) haben schon einen Amp, den **Taktloft Amp**.

Andere Effekte sind **Plugins**: kleine Programme anderer Hersteller, die in Taktloft laufen. Taktloft nutzt Plugins in den Formaten VST3 und
CLAP. Ein Effekt auf einer Spur heißt **Insert**.

## Einen Effekt hinzufügen

1. Öffne den **Mixer** (<kbd>F8</kbd>) und klicke auf den Namen der Spur.
2. Klicke in der Spalte links unter **Inserts** auf **Insert hinzufügen**. In einem hohen Mixer ohne diese Spalte klicke im Kanal der Spur unter
   **Inserts** auf **+**.
3. Tippe einen Teil des Plugin-Namens und drücke <kbd>Eingabe</kbd>. Der Effekt ist auf der Spur.
4. Klicke auf den Namen des Plugins, um sein Fenster zu öffnen.

Für einen Effekt auf dem ganzen Song nimm den **Master**. Jeder Kanal hat Platz für acht Effekte.

Synthesizer und Drum-Plugins sind keine Effekte. [Wähle sie als Sound einer Spur](/de/how-to/choose-a-sound/).

## Die Effekte einer Spur ändern

| Was du willst | So geht es |
| --- | --- |
| Einen Effekt kurz ausschalten | Klicke vor seinem Namen auf **⏻** |
| Die Reihenfolge ändern | Zieh ihn nach oben oder unten, oder drücke <kbd>Alt</kbd>+<kbd>↑</kbd> <kbd>↓</kbd> |
| Ihn auf eine andere Spur kopieren | Zieh ihn in einem hohen Mixer auf den Kanal dieser Spur |
| Ihn entfernen | Klicke auf **×** |
| Etwas rückgängig machen | <kbd>Strg</kbd>+<kbd>Z</kbd>, auch für einen Regler im Fenster des Plugins |

### Dieselben Effekte in einem anderen Song nutzen

1. Klicke unter **Inserts** auf **⋯** und wähle **Kette speichern**. Alle Effekte der Spur stehen dann in einer Datei.
2. Öffne den anderen Song und klicke auf den Namen der Spur.
3. Klicke auf **⋯**, wähle **Kette laden** und öffne die Datei.

Die Effekte kommen zu denen dazu, die schon auf der Spur sind. Wenn die Spur jetzt zwei Amps hat, entferne einen. Lade nur Ketten von Leuten,
denen du vertraust.

## Der Amp

Klicke unter **Inserts** auf **Taktloft Amp**, um seine Einstellungen zu öffnen. Wähle ein **Preset** (Clean, Crunch, High Gain oder Bass) und dreh
dann an den Reglern:

| Regler | Was er macht |
| --- | --- |
| **Gain** | Mehr Verzerrung |
| **Bässe**, **Mitten**, **Höhen** | Der Klang |
| **Lautstärke** | Wie laut der Amp ist |

Ein Doppelklick auf einen Regler bringt den Wert des Presets zurück.

Du kannst den Amp entfernen oder ihn mit **Insert hinzufügen** auf jede andere Spur setzen. Wie du über einen anderen Amp spielst, steht unter
[Dein eigenes Amp-Plugin nutzen](/de/how-to/choose-a-sound/#dein-eigenes-amp-plugin-nutzen).

## Wenn ein Plugin in der Liste fehlt

Nachdem du ein Plugin installiert hast, klicke auf **Insert hinzufügen** und dann auf **Erneut suchen**. Taktloft sucht in diesen Ordnern:

| System | Ordner |
| --- | --- |
| Windows | `C:\Program Files\Common Files\VST3` und `…\CLAP`, `%LOCALAPPDATA%\Programs\Common\VST3` und `…\CLAP` |
| Linux | `~/.vst3`, `~/.clap` sowie `vst3` und `clap` in `/usr/lib` und `/usr/local/lib` |

Für andere Ordner setz die Umgebungsvariable `TAKTLOFT_PLUGIN_PATH`, oder `CLAP_PATH` für CLAP.

## Wenn ein Plugin nicht funktioniert

- **Ein Song braucht ein Plugin, das du nicht hast:** Taktloft lässt es weg und sagt es dir. Die Einstellungen bleiben im Song. Sobald du das Plugin
  installierst, funktioniert es wieder.
- **Ein Plugin stoppt unter Windows:** Ein Effekt lässt den Sound unverändert durch, ein Instrument verstummt. Entferne das Plugin und füge es neu
  hinzu.
- **Ein Plugin lädt unter Windows nicht:** Taktloft wartet 12 Sekunden. Große Instrumente oder ein Lizenzfenster brauchen manchmal länger. Versuch
  es noch einmal.
- **Der Song startet erst kurz nach dem Klick auf Abspielen:** Unter Windows fügt jedes Plugin etwa 21&nbsp;ms hinzu. Exportiertes Audio hat diese
  Verzögerung nicht.
- **Ein Echo ist nicht im Takt:** Schalte im Plugin Sync ein. Es folgt dann dem Tempo des Songs.
