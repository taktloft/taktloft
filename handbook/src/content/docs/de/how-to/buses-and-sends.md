---
# SPDX-FileCopyrightText: 2027 Taktloft contributors
# SPDX-License-Identifier: CC-BY-4.0
title: Spuren mit Bussen und Sends gruppieren
description: Mehrere Spuren mit einem Fader steuern, einen Reverb teilen und einzelne Trommeln mischen.
source: d242c5dbaf3c
---

Ein **Bus** ist ein Kanal im [Mixer](/de/getting-started/mixer/), in den mehrere Spuren spielen. So machst du zum Beispiel alle Gitarren mit einem
Fader leiser. Ein **FX-Kanal** ist ein Kanal für einen Effekt, den sich mehrere Spuren teilen, zum Beispiel einen Reverb.

## Spuren auf einem Bus gruppieren

1. Klicke am linken Rand auf den Mixer-Knopf (<kbd>F8</kbd>).
2. Klicke auf den Namen der ersten Spur.
3. Halte <kbd>Strg</kbd> und klicke auf die Namen der anderen Spuren.
4. Klicke mit rechts auf einen der Namen.
5. Tippe unter **Busname** einen Namen, zum Beispiel *Gitarren*.
6. Klicke auf **Auf neuen Bus routen**.

Der Fader, **M**, **S** und die Effekte des Busses wirken jetzt auf alle seine Spuren. Um die Spuren im Mixer auszublenden, klicke auf den Pfeil
neben dem Namen des Busses. Du hörst sie trotzdem.

Um eine Spur später auf den Bus zu legen oder wieder wegzunehmen, klicke auf ihren Namen und ändere ihren **Ausgang**.

- **Solo:** **S** auf dem Bus spielt alle seine Spuren. **S** auf einer davon spielt nur diese Spur, mit den Effekten des Busses.
- **Ein leerer Bus:** Klicke oben im Mixer auf **+ Bus**.
- **Ein Bus in einen Bus:** Klicke auf den Namen des ersten Busses und wähle den zweiten als **Ausgang**.

## Einen Reverb teilen

Ein Reverb für mehrere Spuren klingt wie ein einziger Raum, und dein Computer hat weniger zu tun. Du brauchst dafür einen Reverb als
[Plugin](/de/how-to/effect-plugins/) (ein Effekt, den du selbst installierst). Taktloft hat noch keinen eigenen.

1. Wähle die Spuren wie oben aus, klicke mit rechts auf einen der Namen und dann auf **Neuer FX-Kanal mit Sends**.
2. Klicke auf den Namen des neuen Kanals, dann auf **Insert hinzufügen**, und wähle deinen Reverb. Stell ihn auf 100&nbsp;% *wet* (nur Effekt), denn die Spuren spielen
   den trockenen Sound schon selbst.
3. Klicke auf den Namen einer Spur. Zieh unter **Sends** den Regler, bis der Reverb stark genug ist.

Ein **Send** ist eine Kopie vom Sound der Spur, die an den FX-Kanal geht. Um einer anderen Spur Reverb zu geben, klicke auf **Send hinzufügen** und
wähle den Kanal.

**Post** und **Pre** bestimmen, wo die Kopie abgezweigt wird. Mit **Post** bekommt eine leisere Spur auch weniger Reverb. Mit **Pre** bleibt der Reverb gleich,
wenn du den Fader bewegst.

## Den Bass leiser machen, wenn die Bassdrum spielt

Du brauchst ein Kompressor-[Plugin](/de/how-to/effect-plugins/) mit Sidechain-Eingang.

1. Füge den Kompressor auf der Bassspur hinzu.
2. Klicke auf den Namen des Kanals mit der Bassdrum. Wenn du nur eine Drumspur hast, [öffne zuerst ihre Trommeln](#einzelne-trommeln-mischen).
3. Klicke unter **Sends** auf **Send hinzufügen** und wähle den Kompressor des Basses.
4. Schalte im Fenster des Kompressors die externe Sidechain ein, wenn es dafür einen Schalter gibt.

Jedes Mal, wenn die Bassdrum spielt, macht der Kompressor den Bass jetzt leiser. Das heißt **Sidechain**.

## Einzelne Trommeln mischen

Klicke auf den Pfeil neben dem Namen einer Drumspur. Jede Trommel des [Drum-Grids](/de/how-to/enter-drums/) bekommt einen eigenen Kanal mit Fader, Pan,
Effekten und Sends. Das geht mit den Sounds, die Taktloft mitbringt: **Taktloft Rock Kit** und **SoundFont** (eine Sammlung gesampelter Instrumente).

Wenn ein Plugin die Drums spielt, misch sie im Fenster des Plugins oder nutze seine Einzelausgänge.

## Die Einzelausgänge eines Plugins nutzen

Manche Drum-Plugins können jede Trommel auf einen eigenen Kanal schicken.

1. Wähle im Fenster des Plugins, welche Trommel auf welchen Ausgang geht.
2. Klicke im Mixer mit rechts auf den Namen der Spur und dann auf **Einzelausgänge verwenden**.

Jeder Ausgang hat jetzt einen eigenen Kanal. Fader, **M** und **S** der Spur wirken weiter auf alle. Um wieder nur einen Kanal zu haben, klicke auf
**Einzelausgänge weglassen**.

Wenn du manche Trommeln eines Plugins nicht hörst, spielen sie vielleicht nur auf einem Einzelausgang. Dann helfen die Schritte oben.

## Grenzen

Ein Song kann 16 Busse haben, 128 Kanäle für Trommeln und Einzelausgänge und 256 Sends und Ausgänge. Wenn du
[jede Spur als Datei exportierst](/de/how-to/export-audio/#eine-datei-pro-spur), sind die Busse nicht in den Dateien.
