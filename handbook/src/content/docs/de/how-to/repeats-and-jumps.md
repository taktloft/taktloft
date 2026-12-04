---
# SPDX-FileCopyrightText: 2026 Andreas Strasser
# SPDX-License-Identifier: CC-BY-4.0
title: Wiederholungen, Volten und Sprünge
description: Wiederholungszeichen, erste und zweite Volta, Segno, Coda, Fine, D.C. und D.S.
source: cad1551ceac6
---

Die Form eines Songs legst du pro Takt fest, im
[Reiter **Takt** des Bereichs Bearbeiten](/de/getting-started/inspector/#der-reiter-takt). Setz den Cursor in den Takt, dann:

- **Wiederholungsanfang** und **Wiederholungsende** zeichnen die Wiederholungszeichen. Mit
  **Wiederholungsende** sagt **Gespielt (Mal)**, wie oft der Abschnitt insgesamt gespielt
  wird: 2 für eine einfache Wiederholung, bis zu 32. Ab 3 zeigen die Noten es (×3) über dem
  Takt.
- **Volta, im Durchgang** macht den Takt zu einer Volta: Drück die Nummern der
  Durchgänge, in denen er gespielt wird. Drück **1** und **2** im Takt vor dem
  Wiederholungszeichen und **3** im Takt danach, und die Noten zeigen die Voltenklammern *1., 2.*
  und *3.*; eine Volta kann über mehrere Takte gehen.
- **Sprungmarken** setzt eine Marke auf den Takt: **Segno**, **Segno Segno**, **Coda**,
  **Doppel-Coda** (am Anfang des Takts gezeichnet) oder **Fine** (an seinem Ende).
- **Sprung am Taktende** wählt, was nach dem Takt passiert: *D.C.* (zurück zum Anfang),
  *D.S.* (zurück zum Segno), *D.S.S.* (zurück zum Segno Segno), jeweils auch *al Fine* (Ende
  beim Fine) und *al Coda* oder *al Doppel-Coda*; dazu **Zur Coda** oder **Zur Doppel-Coda**, die
  Stelle, an der die Musik zur Coda springt.

Jede Änderung ist ein Rückgängig-Schritt.

## Wie es gespielt wird

Taktloft spielt den Song so, wie er notiert ist ([Einen Song abspielen](/de/getting-started/play/)):

- Eine Wiederholung wird so oft gespielt, wie **Gespielt (Mal)** sagt; in jedem Durchgang
  erklingen die Voltenklammern dieses Durchgangs, die anderen werden übersprungen.
- *D.C.* und *D.S.* springen einmal zurück. Nach dem Sprung werden Wiederholungen einmal
  gespielt, mit ihrer letzten Volta.
- **Zur Coda** gilt erst nach einem Sprung *al Coda*; beim ersten Durchgang wird sie übergangen.
- *al Fine* endet im Takt mit **Fine**.

Ein Beispiel: Ein Song mit Segno in Takt 2, **Zur Coda** nach Takt 4, *D.S. al Coda* nach
Takt 6 und der Coda in Takt 8 spielt die Takte 1–6, dann 2–4, dann ab Takt 8 bis zum Ende.
