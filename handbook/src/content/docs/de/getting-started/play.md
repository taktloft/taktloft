---
# SPDX-FileCopyrightText: 2026 Andreas Strasser
# SPDX-License-Identifier: CC-BY-4.0
title: Einen Song abspielen
description: Einen Song anhören, mit Metronom, Einzähler und langsameren Tempi.
sidebar:
  order: 3
source: 34f0148f89ee
---

## Starten und anhalten

Drücke die <kbd>Leertaste</kbd> oder den runden Knopf **Abspielen**. Taktloft spielt ab dem
Schlag, auf dem der Cursor steht (mit einer Auswahl ab ihrem ersten Schlag); ohne Cursor ab dem
ersten Takt auf dem Bildschirm. Ein Schlag in einer Wiederholung spielt ab ihrem ersten
Durchgang. Eine bernsteinfarbene Linie folgt der Musik, und die Ansicht scrollt mit.

| Taste oder Knopf | Angehalten | Beim Abspielen |
| --- | --- | --- |
| <kbd>Leertaste</kbd>, **Abspielen** / **Pause** | Spielt ab dem Cursor. | **Pause:** hält an, und der Cursor bleibt auf dem Schlag, der gerade spielte; die nächste <kbd>Leertaste</kbd> spielt dort weiter. |
| <kbd>Strg</kbd>+<kbd>Leertaste</kbd> | Spielt ab dem Anfang des Songs. | **Stopp:** hält an, und der Cursor geht zurück an die Stelle, an der das Abspielen begann. |
| **Stopp** (das Quadrat) | | Wie <kbd>Strg</kbd>+<kbd>Leertaste</kbd>. |
| **Zurück zum Anfang** (links von Abspielen) | Setzt den Cursor auf den ersten Schlag des Songs (und hebt die Auswahl auf). | Die Musik spielt ab dem Anfang des Songs weiter. |

<kbd>Leertaste</kbd> und <kbd>Strg</kbd>+<kbd>Leertaste</kbd> gehören immer dem Abspielen, egal
was du zuletzt angeklickt hast: Ein Knopf, ein Kästchen oder ein Regler in einem Bereich oder in
der Transportleiste übernimmt sie nicht. Einen fokussierten Knopf drückst du mit der Tastatur mit
<kbd>Eingabe</kbd>. Nur beim Tippen von Text (eine Silbe, ein Name, eine Suche) und in einem
offenen Menü oder Dialog tippt oder wählt die <kbd>Leertaste</kbd> wie gewohnt.

Taktloft spielt den Song so, wie er notiert ist: Wiederholungen, erste und zweite Volta,
*D.C.*, *D.S.*, *al Coda* und *al Fine* werden befolgt, und Tempowechsel, auch allmähliche,
sind zu hören. Die Anzeige neben dem Abspielknopf zeigt, welcher Takt gerade spielt (und beim Einzähler die
Schläge); hält der Song an, zeigt sie wieder den Takt des Cursors, mit Tempo, Taktart und Tonart
dort.

### Scrollen beim Abspielen

Während der Song spielt, kannst du überallhin scrollen: mit dem Mausrad, den Bildlaufleisten
oder den Pfeiltasten. Solange die bernsteinfarbene Linie in Reichweite bleibt, scrollt die
Ansicht weiter mit der Musik mit:

- In der horizontalen Ansicht hält Scrollen nach oben oder unten zu einem anderen Instrument
  das Mitscrollen nie an. Nur seitliches Scrollen über die Linie hinaus tut das: vor sie, oder
  so weit zurück, dass sie nahe am rechten Rand steht.
- In der Seitenansicht kannst du innerhalb der Zeile scrollen, die gerade spielt, etwa nach
  unten zu den Instrumenten am Ende einer hohen Zeile. Geht die Musik in die nächste Zeile,
  geht die Ansicht mit und zeigt dort dieselben Instrumente. Erst wenn die spielende Zeile ganz
  aus dem Bild gescrollt ist, hört das Mitscrollen auf.

Hast du weggescrollt, bleibt die Ansicht, wo du sie hingestellt hast, und unten rechts über
den Noten erscheint der Knopf **Wiedergabe folgen**. Ein Klick darauf oder <kbd>F</kbd> springt
zurück zur bernsteinfarbenen Linie, und die Ansicht scrollt wieder mit der Musik mit. Startest
du das Abspielen neu, folgt die Ansicht ebenfalls wieder.

## Üben

Neben dem Knopf **Abspielen**:

- **Geschwindigkeit:** 25 % bis 150 % des notierten Tempos. Die Tonhöhe bleibt gleich.
- **Metronom:** ein Klick auf jeden Schlag, lauter auf dem ersten Schlag jedes Takts.
- **Einzähler:** ein Takt Klicks, bevor die Musik beginnt.
- Der Regler neben **Metronom** stellt die Lautstärke der Klicks ein, von stumm bis +6 dB;
  ein Doppelklick setzt ihn auf 0 dB zurück. Der Pegel gehört dir, nicht dem Song: Taktloft
  merkt ihn sich für alle Songs.

Die Einstellungen gelten ab dem nächsten Druck auf **Abspielen**; die Lautstärke des Metronoms
ist sofort zu hören.

Beginnst du mitten in einer gehaltenen Note (eine lange Note, ein Haltebogen, eine Note, die
ausklingt), hörst du sie ab dem Startpunkt, etwas leiser, je länger sie schon klingt. Dasselbe
gilt für den Anfang einer Schleife und für das Ende des Einzählers.

## Eine Stelle wiederholen

So übst du ein paar Takte immer wieder:

1. Klicke in den ersten Takt, halte <kbd>Umschalt</kbd> und klicke in den letzten. Oder halte
   <kbd>Umschalt</kbd> und gehe mit den Pfeiltasten weiter. Die gewählten Takte nehmen die
   [Akzentfarbe](/de/getting-started/settings/#akzentfarbe) an.
2. Drücke **Schleife** oder <kbd>L</kbd>. Die Takte werden bernsteinfarben.
3. Drücke die <kbd>Leertaste</kbd>. Taktloft spielt die Takte und beginnt wieder beim ersten,
   bis du anhältst.

Ohne Auswahl wiederholt **Schleife** den Takt des Cursors. Ein zweiter Druck auf **Schleife**
spielt wieder normal weiter; <kbd>Esc</kbd> hebt die Auswahl auf. Während einer Schleife spielt die
<kbd>Leertaste</kbd> ab dem Cursor, wenn er in der Schleife steht, sonst ab ihrem ersten Takt, und
die Pause lässt die Schleife ausgewählt. Schaltest du die Schleife während des Abspielens ein
oder aus, beginnt es dort neu.

## Techniken, die du hörst

Taktloft spielt die Techniken, die im Song notiert sind, auf Gitarren- und Bassspuren mit dem
eigenen Gitarrenklang und auf jedem Instrument, das aus dem SoundFont spielt:

- **Bendings** folgen der Kurve im Song: Ein Bending steigt über die Note, ein Pre-Bend beginnt
  schon gezogen, ein Release kommt wieder herunter ([Bending-Vorgaben](/de/getting-started/inspector/#bendings-und-whammy-bar)).
- **Der Whammy Bar** senkt oder hebt alle Noten seines Schlags, ein Akkord bewegt sich also
  zusammen.
- **Slides** gleiten zur nächsten Note: Ein *Shift*-Slide schlägt die nächste Note neu an, ein
  *Legato*-Slide nicht. Ein Slide hinein beginnt etwas unter oder über der Note, ein Slide
  hinaus verlässt die Note nach unten oder oben und blendet aus.
- **Vibrato** setzt einen Moment nach dem Notenanfang ein, etwa einen Viertelhalbton nach jeder
  Seite.
- **Triller** wechseln zwischen der Note und dem Bund des Trillers in Sechzehnteln
  (Zweiunddreißigstel bei Noten, die kürzer als eine Viertel sind). **Tremolo-Picking** schlägt
  die Note in Achteln, Sechzehnteln oder Zweiunddreißigsteln neu an, so viele Balken wie am
  Notenhals.
- **Flageoletts** klingen mit ihrem Oberton: Ein natürliches Flageolett am 12. Bund liegt eine
  Oktave über der leeren Saite, am 7. oder 19. Bund eine Oktave und eine Quinte, am 5. oder 24.
  zwei Oktaven, am 4. oder 9. zwei Oktaven und eine große Terz. Ein künstliches oder Tapping-
  Flageolett liegt eine Oktave über der gegriffenen Note, ein Pinch Harmonic eine Oktave und
  eine Quinte.
- **Ein- und Ausblenden** (Einblenden, Ausblenden, Lautstärke-Schwellung) ändern die Lautstärke
  über den Schlag.

Im SoundFont spielt eine gezogene Note auf einem eigenen Kanal des Instruments, damit sie die
anderen Noten der Spur nicht mitzieht; hat eine Spur viele gleichzeitig gezogene Noten, können
die freien Kanäle ausgehen, und die letzten Bendings ziehen dann die ganze Spur mit.

Instrument-Plugins spielen all das ebenfalls, als MIDI-Pitch-Bend und Expression (CC 11). Ein
CLAP-Instrument, das MIDI annimmt, bekommt sie mit einem Bend-Bereich von 12 Halbtönen in beide
Richtungen (RPN 0). Ein VST3-Instrument bekommt sie nur, wenn es Pitch Bend oder Expression einem
Parameter zuordnet (seine MIDI-Zuordnung); eines ohne Zuordnung spielt die Noten ohne Bendings,
Slides, Vibrato, Whammy Bar und Ein- und Ausblenden. Ein VST3-Instrument bendet in seinem eigenen
Bend-Bereich, meist 2 Halbtöne; große Bendings klingen deshalb kleiner als notiert, solange du den
Bereich nicht auf 12 Halbtöne stellst.

## Spuren mischen

Der Bereich **Mischpult** (Menü **Ansicht** oder <kbd>F8</kbd>) ist ein Mischpult am unteren
Fensterrand: ein Kanalzug pro Spur und rechts der **Master**, aufgebaut wie die Konsole einer
DAW wie Studio One. Von oben nach unten hat ein Kanalzug:

- Das **Inserts**-Rack: die Effekte der Spur in der Reihenfolge, in der sie laufen (siehe
  [Plugins hinzufügen](#plugins-effekte-hinzufügen)). **+** fügt einen hinzu. Bei einer Gitarre
  oder einem Bass ist der erste ihr Verstärker, **Taktloft Amp** ([Der
  Verstärker](#der-verstärker)).
- Den **Pan**-Drehregler, von ganz links bis ganz rechts. Zieh ihn nach oben oder unten, oder
  fokussiere ihn und nimm die Pfeiltasten (5 % pro Schritt, mit <kbd>Umschalt</kbd> 1 %);
  <kbd>Entf</kbd> oder ein Doppelklick stellt ihn in die Mitte.
- **M** (Mute) macht die Spur stumm. **S** (Solo) spielt nur die Spuren auf Solo; mehrere Spuren
  können gleichzeitig auf Solo stehen. Eine Spur, die stumm und auf Solo ist, ist zu hören. Das
  Metronom bleibt von Solo unberührt.
- Den **Fader**, die Lautstärke der Spur von −∞ bis +6 dB, mit aufgedruckter Skala. Wie an einem
  echten Pult liegt der größte Teil seines Wegs zwischen −20 und +6 dB. Zieh ihn; ein Klick
  woanders auf seine Bahn setzt ihn zuerst dorthin. Halte beim Ziehen <kbd>Umschalt</kbd> oder
  <kbd>Strg</kbd> gedrückt für feine Schritte. Bei fokussiertem
  Fader bewegen <kbd>↑</kbd> und <kbd>↓</kbd> ihn um ein halbes Dezibel (<kbd>Umschalt</kbd>: ein
  Zehntel), <kbd>Bild&nbsp;↑</kbd> und <kbd>Bild&nbsp;↓</kbd> um drei, <kbd>Pos1</kbd> geht auf
  +6 dB und <kbd>Ende</kbd> auf −∞. Ein Doppelklick bringt ihn auf 0 dB zurück.
- Den Pegel als Zahl. **Klick darauf und tipp** einen genauen Wert in Dezibel ein (zum Beispiel
  <kbd>-3,5</kbd>) und drücke <kbd>Eingabe</kbd>; <kbd>Esc</kbd> bricht ab.
- Das **Namensband** am Fuß zeigt Symbol und Namen der Spur. Ein Klick wählt die Spur für den
  [Reiter Spur des Bereichs Bearbeiten](/de/getting-started/inspector/#der-reiter-spur).

Während der Song spielt, zeigt jeder Kanalzug neben seinem Fader auch eine **Pegelanzeige**,
passend zur Skala des Faders: grün bis −18 dB (unter Vollaussteuerung), gelb bis −3 dB und rot
darüber. Der Balken fällt nach einem lauten Ton langsam zurück, eine dünne Marke hält den
höchsten Spitzenwert etwa anderthalb Sekunden, und das kleine Licht über der Anzeige wird rot,
wenn das Signal die Vollaussteuerung erreicht hat (es war für den Ausgang zu laut und hat
vielleicht verzerrt). Klick auf das Licht, um es zu löschen. Der Master hat für jede Seite, links
und rechts, eine Anzeige. Die Anzeigen zeigen Spitzenwerte, wie an einem Pult, keine
Lautheit.

**Automatisierte Regler.** Ein Fader oder Pan-Regler, dessen Spur eine
[Automationsspur](/de/how-to/automation/) dafür hat, zeigt ein **A** und folgt der Spur: Beim
Abspielen bewegt er sich mit der Kurve, im Stillstand zeigt er den Wert am Takt des Cursors. Eine
Lautstärkespur addiert ihre Dezibel zum Fader (der Fader ist die Grundeinstellung, 0 dB auf der
Spur heißt keine Änderung), angezeigt wird also die Summe; eine Panoramaspur ersetzt beim Spielen
das Panorama des Reglers. Solange du den Regler festhältst, oder einen Moment nach einer Eingabe
mit den Tasten, zeigt er seine eigene Einstellung, die Grundeinstellung, die du änderst; danach
zeigt er wieder die Spur. Ohne Spur ist ein Regler wie bisher.

Der **Master** hat weder Pan noch Mute oder Solo; sein Fader stellt den Pegel von allem
zusammen ein, und seine Insert-Slots nehmen Plugins auf dem Master auf. Mit <kbd>Tab</kbd>
erreichst du jedes Bedienelement; <kbd>Esc</kbd> führt zurück zu den Noten. Änderungen sind
sofort zu hören, auch während der Song spielt, und bleiben, wenn du wieder **Abspielen**
drückst. Eine Spur stumm oder auf Solo zu schalten ändert nicht, welche Spuren die Noten zeigen.
Machst du den Bereich höher, werden die Fader länger; zieh ihn an einen anderen Rand oder in ein
eigenes Fenster, wie [jeden Bereich](/de/getting-started/panels/).

Öffnest du einen Song zum ersten Mal, beginnt jede Spur mit der Lautstärke und dem Pan aus der
Guitar-Pro-Datei. Deine Mischpult-Einstellungen gehören zum Song: Speicherst du ihn
(<kbd>Strg</kbd>+<kbd>S</kbd>), ist der Mix beim nächsten Öffnen so, wie du ihn verlassen hast, auch auf
einem anderen Computer. Eine Guitar-Pro-Datei wird nie verändert; speichere den Song als
Taktloft-Datei, um den Mix zu behalten ([Speichern und Wiederherstellen](/de/how-to/save-and-restore/)).
Bis dahin hält Taktloft die Änderungen für dich fest, falls es unerwartet schließt.

## Plugins (Effekte) hinzufügen

Jede Spur und der Master können VST3- und CLAP-Effekt-Plugins (einen Hall, einen EQ, einen
Kompressor, einen Verstärker wie Neural Amp Modeler) hinter ihrem Klang laufen lassen. Sie
sitzen im **Inserts**-Rack oben in jedem Kanalzug im [Mischpult](#spuren-mischen):

- **+** im Kopf des Racks öffnet eine Suche über die Plugins auf deinem Rechner. Tipp einen Teil
  des Namens und drück <kbd>Enter</kbd>, um den ersten Treffer hinzuzufügen, oder wähl einen mit
  den Pfeiltasten oder der Maus. Eine Spur hat Platz für acht.
- Jedes Plugin hat eine Zeile: Der **Einschaltknopf** (⏻) links überbrückt es (überspringt es,
  ohne es zu entfernen; ein überbrücktes Plugin ist grau und durchgestrichen), ein Klick auf
  seinen **Namen** zeigt oder verbirgt das eigene Fenster des Plugins mit seinen Reglern, und
  **×** (wenn du auf die Zeile zeigst) entfernt es. Zieh eine Zeile auf eine andere, um die
  Reihenfolge zu ändern; die Plugins laufen von oben nach unten, vor Lautstärke und Panorama
  der Spur.
- **⋯** öffnet die ganze Liste der Plugins des Kanals, mit **↑** und **↓**, um sie per Tastatur
  zu verschieben, und **Plugin hinzufügen …**.
- Plugin-Fenster öffnen sich getrennt vom Taktloft-Fenster, vor ihm. Unter Windows bleiben sie
  vor ihm: Kommst du aus einer anderen App zu Taktloft zurück, kommen seine Plugin-Fenster mit,
  und minimierst du Taktloft, gehen sie mit. Schließ eins mit seinem eigenen Schließen-Knopf.
  <kbd>Esc</kbd> schließt die Suche oder die Liste; der Fokus geht zurück zum Rack.

Der Abschnitt **Master-Effekte** im Reiter **Song** des Bereichs Bearbeiten hat dieselbe Liste für den Master.

Du kannst Plugins hinzufügen, entfernen, umsortieren und umgehen, während der Song spielt; die
Änderung ist sofort zu hören. Ein Hall oder Echo klingt nach **Pause** noch kurz nach.

**Die Plugins werden mit dem Song gemerkt**, wie das Mischpult: Reihenfolge, Bypass und ihre
eigenen Einstellungen (was du in ihrem Fenster gedreht hast) kommen zurück, wenn du dieselbe
Songdatei wieder öffnest. Gespeichert wird, wenn du die Liste änderst, **Pause** drückst,
einen anderen Song öffnest oder Taktloft schließt. Ein Plugin, das nicht mehr installiert ist,
wird weggelassen, und eine Meldung nennt es; Taktloft behält seine Einstellungen, sodass es
wieder da ist, wenn du das Plugin neu installierst.

**Wo Taktloft sucht.** In den Standardordnern: unter Windows `C:\Program Files\Common
Files\VST3` und `…\CLAP` sowie `%LOCALAPPDATA%\Programs\Common\VST3` und `…\CLAP`; unter
Linux `~/.vst3`, `~/.clap`, `/usr/lib/vst3`, `/usr/lib/clap` und dasselbe unter
`/usr/local/lib`. Taktloft durchsucht sie, wenn du zum ersten Mal **Plugin hinzufügen …**
öffnest, und merkt sich die Liste; drück **Erneut suchen**, nachdem du ein Plugin installiert
hast. Für weitere Ordner nimm sie (getrennt wie bei `PATH`) in die Umgebungsvariable
`TAKTLOFT_PLUGIN_PATH`, bevor du Taktloft startest, oder setz `CLAP_PATH` für CLAP.

:::caution
- Plugins laufen innerhalb von Taktloft. Ein Plugin, das abstürzt, reißt Taktloft mit; speicher
  nichts Wichtiges darin. (Plugins in einem eigenen Prozess zu betreiben ist geplant.)
- Taktloft gleicht die Verzögerung eines Plugins noch nicht aus. Meldet ein Plugin eine Latenz
  (manche Limiter und linearphasige EQs), steht sie im Tooltip der Liste; die Spur klingt dann
  entsprechend später als die anderen.
- Angeboten werden nur Effekte; Synthesizer und Sampler lassen sich nicht einfügen.
:::

## Der Verstärker

Eine Gitarren- oder Bassspur spielt Taktlofts simuliertes Instrument als reines DI-Signal, wie
aus einer DI-Box, in ihre **Inserts**, und der erste Insert ist ihr Verstärker: **Taktloft
Amp**, Taktlofts Simulation von Verstärker und Lautsprecherbox, mit dem Preset, das der
Guitar-Pro-Klang der Spur verlangt (clean, Crunch, High Gain oder Bass). Akustik- und
Nylongitarren haben keinen. Der Verstärker ist ein Insert wie jedes Plugin: Der Einschaltknopf
schaltet ihn aus, **×** entfernt ihn, du kannst ihn an eine andere Stelle ziehen, und **+**
fügt ihn wieder hinzu (er steht als Erster in der Liste, unter dem Hersteller *Taktloft*), auch
auf anderen Spuren oder dem Master. Er zählt zu den acht Inserts einer Spur.

Ein Klick auf **Taktloft Amp** im Rack (oder **Fenster** in der Liste unter **⋯**) öffnet seine
Einstellungen neben dem Rack:

- **Preset**: clean, Crunch, High Gain oder Bass. Ein Preset stellt alle Regler auf seine Werte.
- **Gain**: wie stark der Verstärker angefahren wird, von 0 bis 10; mehr Gain, mehr Verzerrung.
- **Lautstärke**: der Ausgangspegel des Verstärkers, von −24 bis +12 dB.
- **Bässe**, **Mitten** und **Höhen**: die Klangregler des Verstärkers, von 0 bis 10.

Jeder Regler zeigt seinen Wert. Zieh einen Regler nach oben oder unten (<kbd>Umschalt</kbd> für
feine Schritte), oder fokussiere ihn mit <kbd>Tab</kbd> und nimm die Pfeiltasten (ein halber
Schritt auf der Skala, 1 dB bei der Lautstärke; mit <kbd>Umschalt</kbd> ein Zehntel davon),
<kbd>Bild&nbsp;auf</kbd> und <kbd>Bild&nbsp;ab</kbd> für fünf Schritte, <kbd>Pos1</kbd> und
<kbd>Ende</kbd> für die kleinste und größte Einstellung. Ein Doppelklick oder <kbd>Entf</kbd>
setzt einen Regler auf den Wert des Presets zurück. Änderungen sind sofort zu hören, auch
während der Song spielt, ohne Unterbrechung der Musik, und jede Änderung ist ein Schritt, den
<kbd>Strg</kbd>+<kbd>Z</kbd> zurücknimmt (ein Ziehen ist ein Schritt). <kbd>Esc</kbd> schließt
die Einstellungen. Der Verstärker und seine Einstellungen werden mit dem Song gespeichert.

Songs, die gespeichert wurden, bevor der Verstärker ein Insert war, öffnen mit ihrem bisherigen
Klang: Eine Spur, die die Gitarre mit Verstärker spielte, bekommt **Taktloft Amp**, eine, die
die cleane Gitarre spielte, keinen.

## Klang

Gitarren- und Bassspuren spielen mit Taktlofts eigenem Gitarrenklang: Jede Saite wird
nachgebildet, und der Tonabnehmer folgt dem in der Guitar-Pro-Datei gespeicherten. E-Gitarren und
E-Bässe spielen dann durch einen eingebauten Verstärker mit Lautsprecherbox, **Taktloft Amp**
([Der Verstärker](#der-verstärker)), eingestellt nach dem in der Datei gespeicherten Klang (Verstärker und Effektpedale, sonst das Instrument):
clean, Crunch, High Gain oder Bass. Eine verzerrte Stimme klingt also verzerrt, eine saubere
bleibt sauber. Akustik- und Nylongitarren spielen ohne Verstärker. Schlagzeugspuren spielen das *Taktloft Rock
Kit*, ein gesampeltes akustisches Rock-Schlagzeug mit mehreren Anschlagstärken und
abwechselnden Schlägen je Trommel, damit ein schneller Wirbel nicht dasselbe Sample wiederholt.
Es kennt halboffene Hi-Hats, Rimshots und abgedämpfte Becken ([Das
Schlagzeug](/de/reference/drum-kit/)). Percussion-Spuren mit Congas, Kuhglocken und Ähnlichem,
die das Kit nicht hat, behalten die General-MIDI-Klänge. Alle anderen Instrumente spielen mit
General-MIDI-Klängen aus der freien SoundFont *MuseScore General*, die mit den Installern
kommt. Du kannst den Klang jeder Spur ändern, auch auf ein *Instrument-Plugin* (einen
Synthesizer oder ein Schlagzeug-Plugin wie EZdrummer) mit eigenem Fenster, im Abschnitt
**Klang** im Reiter **Spur** des Bereichs Bearbeiten; die Wahl wird mit dem Song gespeichert ([Einen Klang für eine Spur
wählen](/de/how-to/choose-a-sound/), [Kostenlose Instrumente
installieren](/de/how-to/install-free-instruments/)). Effekt-Plugins lassen sich
hinzufügen ([Plugins hinzufügen](#plugins-effekte-hinzufügen)). Hast du Taktloft aus dem Quellcode gebaut, bring die SoundFont zuerst an ihren Platz;
siehe [Taktloft installieren](/de/getting-started/install/#klänge).

:::note
Änderungen, die du am Song vornimmst, während er spielt, sind ab der Stelle zu hören, an der
die Musik gerade ist, ohne dass sie anhält. Noten, die in diesem Moment klingen, beginnen von
dort neu.
:::
