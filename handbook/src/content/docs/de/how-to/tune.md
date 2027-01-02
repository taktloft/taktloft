---
# SPDX-FileCopyrightText: 2027 Taktloft contributors
# SPDX-License-Identifier: CC-BY-4.0
title: Dein Instrument stimmen
description: Gitarre oder Bass mit dem eingebauten Stimmgerät stimmen, Saite für Saite oder mit einem Strumming.
source: 4ef073a24f68
---

Das Stimmgerät hört deine Gitarre oder deinen Bass und zeigt, wie weit jede Saite daneben liegt.

1. Klicke am linken Rand auf die Stimmgabel (<kbd>F10</kbd> oder <kbd>Strg</kbd>+<kbd>Umschalt</kbd>+<kbd>U</kbd>). Das **Stimmgerät** öffnet sich.
2. Wähle in der Liste neben dem Mikrofon [den Eingang](#den-eingang-wählen), an dem dein Instrument hängt.
3. Spiel eine leere Saite und lass sie ein, zwei Sekunden klingen. Das Stimmgerät erkennt, welche es ist.
4. Stimme die Saite, bis ihre Zeile ein grünes **✓** zeigt.

| Die Zeile zeigt | Deine Saite ist |
|---|---|
| **✓** | Gestimmt, höchstens 5 Cent daneben. Ein **Cent** ist ein Hundertstel eines Halbtons |
| **↑ höher** | Zu tief. Stimm sie höher |
| **↓ tiefer** | Zu hoch. Stimm sie tiefer |

Wenn die Spur einen Capo hat, nimm deinen vor dem Stimmen ab.

Nach einem Saitenwechsel achte darauf, welche Zeile sich bewegt. Eine Saite, die weit daneben liegt, hält das Stimmgerät manchmal für die Nachbarsaite. Stimm
sie dann zuerst ungefähr, zum Beispiel nach Gehör.

## Eine Saite oder alle auf einmal

Am Anfang ist **Eine Saite** an. Das Stimmgerät hört dann immer nur auf eine Saite und ignoriert andere, die mitklingen. So misst es am zuverlässigsten, vor
allem bei tiefen Saiten.

Um alle Saiten mit einem Strumming zu prüfen, schalte **Eine Saite** aus. Wenn eine Zeile leer bleibt, liegt die Saite zu weit daneben oder ist schwer von den
anderen zu unterscheiden. Schalte für sie **Eine Saite** wieder ein.

In einem sehr kleinen Fenster steht **Eine Saite** im Menü **…**. Du findest es auch in den
[Einstellungen](/de/getting-started/settings/#audio).

## Welche Saiten du siehst

Das Stimmgerät zeigt die Saiten der Spur, an der du arbeitest, in ihrem [Tuning](/de/how-to/change-the-tuning/). Für Drop D stell also zuerst die Spur auf Drop D.

Auf einer Spur ohne Saiten, zum Beispiel Drums, bleiben die letzten Saiten stehen. Wenn der Song weder Gitarre noch Bass hat, zeigt das Stimmgerät eine Gitarre im
Standard-Tuning.

## Den Eingang wählen

Die Liste neben dem Mikrofon zeigt jeden Eingang deines Computers. Wenn dein Audio-Interface mehrere Buchsen hat, steht jede einzeln da, und **Eingang 1** ist die
erste. Spiel eine Saite: Wenn sich der Balken neben der Liste bewegt, ist es der richtige.

Taktloft hört nur zu, solange du das Stimmgerät siehst.

| Problem | Was hilft |
|---|---|
| Der Balken bewegt sich nicht, wenn du spielst | Wähle einen anderen Eingang, oder prüfe das Kabel und den Gain des Interfaces |
| Das Gerät ist nicht angeschlossen | Steck es ein. Das Stimmgerät läuft von selbst weiter |
| Taktloft darf nicht zuhören | Öffne unter Windows **Einstellungen → Datenschutz und Sicherheit → Mikrofon** und erlaube **Desktop-Apps** den Zugriff |
| Ein anderes Programm benutzt den Eingang | Schließ den Eingang dort, oder wähle einen anderen |

## Einen anderen Kammerton einstellen

Das Stimmgerät geht von A = 440&nbsp;Hz aus. Um das zu ändern, klicke unter den Saiten auf **Ändern**. Stell dann den **Kammerton** auf einen Wert von 415 bis 466&nbsp;Hz. Das
ändert nur das Stimmgerät, nicht den Sound des Songs.
