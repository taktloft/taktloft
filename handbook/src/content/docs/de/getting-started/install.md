---
# SPDX-FileCopyrightText: 2026 Andreas Strasser
# SPDX-License-Identifier: CC-BY-4.0
title: Taktloft installieren
description: Taktloft unter Windows oder Linux installieren, aktuell halten und entfernen.
sidebar:
  order: 1
source: 3c975ab78170
---

Taktloft läuft unter Windows und Linux. Alle Sounds sind schon dabei. Für macOS gibt es
[noch keine Version](https://github.com/taktloft/taktloft/issues/292).

Taktloft ist noch nicht veröffentlicht. Im Moment bekommen nur Tester den Installer.

## Windows

1. Doppelklicke auf die Datei `Taktloft_…_x64-setup.exe`.
2. Wenn Windows „Der Computer wurde durch Windows geschützt“ meldet, klicke auf **Weitere Informationen** und dann
   auf **Trotzdem ausführen**. Windows zeigt das, weil der Installer
   [noch nicht signiert ist](https://github.com/taktloft/taktloft/issues/251).
3. Folge den Schritten des Installers.
4. Öffne Taktloft über das Startmenü.

Administratorrechte brauchst du nicht.

## Linux

Auf Debian, Ubuntu und ähnlichen Systemen nimmst du das `.deb`-Paket:

1. Öffne ein Terminal in dem Ordner mit dem Download.
2. Gib diesen Befehl ein:

   ```sh
   sudo apt install ./Taktloft_…_amd64.deb
   ```

3. Öffne Taktloft über dein Anwendungsmenü.

Auf anderen Systemen nimmst du das AppImage. Es läuft ohne Installation:

```sh
chmod +x Taktloft_…_amd64.AppImage
./Taktloft_…_amd64.AppImage
```

Wenn das AppImage nicht startet, installiere FUSE 2. Auf Ubuntu geht das mit `sudo apt install libfuse2`.

## Nach der Installation

Schreib [deinen ersten Song](/de/getting-started/first-song/). Später kannst du einen Taktloft-Song (eine
`.tlft`-Datei) auch mit einem Doppelklick öffnen.

## Taktloft aktualisieren

Wenn es eine neue Version gibt, erscheint oben rechts **Update verfügbar**.

1. Klicke auf **Update verfügbar** und dann auf **Update herunterladen**. Du kannst solange weiterarbeiten.
2. Warte, bis der Download fertig ist. Wenn du das Fenster geschlossen hast, öffnest du es oben rechts mit **Zum Aktualisieren
   neu starten** wieder.
3. Klicke im Fenster auf **Jetzt neu starten** oder **Neu starten und … Songs wieder öffnen**. In der neuen Version
   sind deine Songs wieder offen, auch mit Änderungen, die du nicht gespeichert hast.

Unter Linux fragt das `.deb`-Paket nach deinem Passwort. Das AppImage muss in einem Ordner liegen, in dem du Dateien
ändern darfst.

### Selbst nach einem Update suchen

1. Öffne die [Einstellungen](/de/getting-started/settings/) und wähle **Allgemein**.
2. Klicke unter **Updates** auf **Nach Updates suchen**.

Hier kannst du auch **Auch Vorabversionen anbieten** einschalten. Das sind Testversionen mit neuen Funktionen und mehr
Fehlern. Wenn du es wieder ausschaltest, behältst du deine Version bis zur nächsten normalen.

## Taktloft entfernen

- **Windows:** Öffne die Windows-Einstellungen, wähle **Apps** und dann **Installierte Apps**, und deinstalliere
  Taktloft.
- **Linux:** Gib `sudo apt remove taktloft` ein oder lösche das AppImage.

Unter Windows fragt dich das Deinstallationsprogramm, ob auch die Daten von Taktloft weg sollen. Das sind zum Beispiel die Liste der letzten
Songs und Änderungen, die du nicht gespeichert hast. Deine Songdateien bleiben.

[Kostenlose Instrumente](/de/how-to/install-free-instruments/), die du mit Taktloft heruntergeladen hast, bleiben auf
deinem Computer, weil andere Programme sie vielleicht nutzen. Unter Windows kannst du sie beim Deinstallieren auch
entfernen.

## Wenn etwas nicht funktioniert

### Du hörst nichts

Sieh zuerst in den Einstellungen nach dem [Audiogerät](/de/getting-started/settings/#audio). Wenn das nicht hilft, gib
in einem Terminal `taktloft-desktop --check-sounds` ein. Dann siehst du, ob die Sounds fehlen oder beschädigt sind. Beim
AppImage lautet der Befehl `./Taktloft_…_amd64.AppImage --check-sounds`.

Unter Windows hängst du `--report sounds.txt` an und öffnest danach die Datei `sounds.txt`.

### Es knackst

Wähle in den [Einstellungen](/de/getting-started/settings/#audio) eine größere **Puffergröße**. Unter Linux prüfst du
außerdem, ob das Paket `rtkit` installiert ist. Damit bekommt Taktloft Vorrang vor anderen Programmen.

### Unter Linux ist die Partitur leer oder langsam

Aktualisiere den Treiber deiner Grafikkarte. Wenn der Treiber nicht mit Taktloft funktioniert, zeichnet Taktloft die
Partitur ohne ihn. Das ist bei langen Songs langsamer. Du kannst Taktloft auch selbst so starten:

```sh
MESA_LOADER_DRIVER_OVERRIDE=llvmpipe taktloft-desktop
```

### Etwas anderes

[Öffne ein Issue auf GitHub](https://github.com/taktloft/taktloft/issues). Beschreibe, was du gemacht hast, was du erwartet
hast und was passiert ist.

## Einen Download prüfen

Zu jedem Installer gehört eine Datei, die auf `.sha256` endet. Damit prüfst du, ob der Download vollständig ist.
Lege beide Dateien in denselben Ordner und gib diesen Befehl ein:

```powershell
# Windows (PowerShell): zeigt True, wenn die Datei stimmt
(Get-FileHash .\Taktloft_…_x64-setup.exe).Hash -eq (Get-Content .\Taktloft_…_x64-setup.exe.sha256).Split(' ')[0]
```

```sh
# Linux: zeigt OK, wenn die Datei stimmt
sha256sum -c Taktloft_…_amd64.deb.sha256
```
