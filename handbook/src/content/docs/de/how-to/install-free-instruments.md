---
# SPDX-FileCopyrightText: 2026 Andreas Strasser
# SPDX-License-Identifier: CC-BY-4.0
title: Kostenlose Instrumente installieren
description: Mit Surge XT und anderen kostenlosen Instrumenten mehr Sounds bekommen.
source: 1f0e630fdc9e
---

Du kannst Taktloft um weitere Sounds erweitern, zum Beispiel mit Synthesizern. Dafür installierst du ein **Instrument-Plugin**. Das ist ein kleines Programm, das in
Taktloft Sounds erzeugt. Eins kann Taktloft für dich herunterladen: **Surge XT**, einen kostenlosen Synthesizer mit vielen Sounds.

## Surge XT holen

1. Setz den Cursor auf die Spur.
2. Klicke im Bereich **Bearbeiten** im Reiter **Spur** (<kbd>Umschalt</kbd>+<kbd>F3</kbd>) unter **Sound** auf
   **Instrument-Plugin …**.
3. Klicke auf **Surge XT (nicht installiert)**. Der Download startet. Er hat unter Windows etwa 300&nbsp;MB, unter Linux 350&nbsp;MB.
4. Nach dem Download spielt die Spur Surge XT. Wähle in [seinem Fenster](/de/how-to/instrument-plugins/) einen Sound.

Du kannst es auch in den [Einstellungen](/de/getting-started/settings/) unter **Kostenlose Instrumente** herunterladen.

Wenn du einen Song öffnest, der Surge XT braucht, und es fehlt, klicke unter **Sound** auf **Surge XT herunterladen**.

### Wo es liegt

Surge XT braucht etwa 410&nbsp;MB. Deine anderen Musikprogramme können es auch nutzen. Administratorrechte brauchst du nicht.

- **Windows:** `%LOCALAPPDATA%\Programs\Common\CLAP\Surge XT`
- **Linux:** `~/.clap/Surge XT`

Taktloft lädt Version 1.3.4 direkt von den Machern von Surge XT und prüft, ob die Dateien stimmen. Wenn dein Netzwerk einen
Proxy nutzt, nimmt der Download den von Windows oder den aus der Variable `HTTPS_PROXY`.

### Wenn du Surge XT schon hast

Taktloft nutzt deins und ändert nie etwas daran. Wenn du es hier auch herunterlädst, hast du zwei Versionen. Sie können verschieden klingen.

### Surge XT entfernen

Klicke in den Einstellungen unter **Kostenlose Instrumente** auf **Entfernen**. Das löscht nur das Surge XT, das Taktloft heruntergeladen hat.

Wenn du [Taktloft entfernst](/de/getting-started/install/#taktloft-entfernen), bleibt Surge XT. Unter Windows kannst du es beim Deinstallieren
auch entfernen.

### Im Terminal

Unter Linux geht dasselbe mit Befehlen:

```sh
taktloft-desktop --fetch-instrument surge-xt    # herunterladen
taktloft-desktop --remove-instrument surge-xt   # entfernen
taktloft-desktop --list-instruments -           # zeigen, was Taktloft heruntergeladen hat
```

Beim AppImage schreibst du seinen Namen statt `taktloft-desktop`.

## Ein anderes Instrument installieren

Taktloft nutzt Instrumente in den Formaten **VST3** und **CLAP**.

1. Installiere das Instrument mit seinem eigenen Installer.
2. Klicke unter **Sound** auf **Instrument-Plugin …** und dann auf **Erneut suchen**.
3. Wähle das Instrument.

Wenn es keinen Installer hat, kopiere seine Dateien zuerst in einen dieser Ordner:

| System | VST3 | CLAP |
|---|---|---|
| Windows | `C:\Program Files\Common Files\VST3` | `C:\Program Files\Common Files\CLAP` |
| Linux | `~/.vst3` | `~/.clap` |

Für andere Ordner siehe [Effekte hinzufügen](/de/how-to/effect-plugins/).

Diese Instrumente sind kostenlos:

- **[Surge XT](https://surge-synthesizer.github.io/)**, auch als VST3
- **Dexed**, ein Synthesizer, der Sounds des Yamaha DX7 laden kann
- **OB-Xf**, ein Synthesizer, der wie der Oberheim OB-X klingt
- **Odin 2**, ein Synthesizer mit vielen Arten von Sounds

Für Drums wie EZdrummer oder Superior Drummer siehe [Drum-Plugins](/de/how-to/instrument-plugins/#drum-plugins).
