// SPDX-FileCopyrightText: 2026 Taktloft contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! Chords, their notes, and how they are played.

use io_musicxml::techniques;
use io_musicxml::xml::{Node, attribute, child, children, content, elements, number, text};
use model::{ImportIssue, ImportReport};
use timing::Rational;

use crate::part::Player;
use crate::place::Distance;
use crate::text;

/// The `<durationType>`s: the name in MusicXML and the length.
const TYPES: [(&str, &str, i64, i64); 13] = [
    ("long", "long", 4, 1),
    ("breve", "breve", 2, 1),
    ("whole", "whole", 1, 1),
    ("half", "half", 1, 2),
    ("quarter", "quarter", 1, 4),
    ("eighth", "eighth", 1, 8),
    ("16th", "16th", 1, 16),
    ("32nd", "32nd", 1, 32),
    ("64th", "64th", 1, 64),
    ("128th", "128th", 1, 128),
    ("256th", "256th", 1, 256),
    ("512th", "512th", 1, 512),
    ("1024th", "1024th", 1, 1024),
];

/// The most notes of a chord.
const MAX_NOTES: usize = 64;

/// A note value as it is written.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Value {
    pub name: &'static str,
    pub dots: u8,
    /// Without a tuplet.
    pub length: Rational,
}

impl Value {
    /// `None` for `measure`, a rest that fills it.
    pub fn read(node: Node) -> Option<Value> {
        let wanted = text(node, "durationType");
        let (_, name, num, den) = TYPES.iter().find(|(own, ..)| *own == wanted)?;
        let dots = number::<u8>(node, "dots").unwrap_or(0).min(4);
        // One dot is half more, two are three quarters more.
        let whole = 1 << dots;
        let dotted = Rational::new(2 * whole - 1, whole);
        Some(Value {
            name,
            dots,
            length: Rational::new(*num, *den) * dotted,
        })
    }
}

/// Numbers of a tuplet: this many in the time of that many.
pub(crate) type Tuplet = (u8, u8);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Grace {
    /// Before the beat.
    Short,
    /// On the beat.
    Long,
}

/// One end of a bend that leads to another note (`GuitarBend`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct BendStart {
    /// How `guitarBendType` counts: a bend, a pre-bend, a bend from a grace note, a slight one.
    pub kind: u8,
    /// Where in the note it starts and ends, in percent.
    pub from: f32,
    pub until: f32,
}

/// Points of a bend: percent of the note and semitones.
pub(crate) type Curve = Vec<(f32, f32)>;

#[derive(Clone, Debug, Default)]
pub(crate) struct Note {
    /// As it sounds.
    pub pitch: i32,
    /// String (1 is the highest) and fret.
    pub place: Option<(u8, u8)>,
    /// The same where the file has another pitch for it: a harmonic's.
    held: Option<(u8, u8)>,
    pub cross: bool,
    /// Its head is a slash.
    pub slash: bool,
    pub dead: bool,
    pub ghost: bool,
    pub tied: bool,
    pub bend: Curve,
    pub bend_starts: Vec<BendStart>,
    pub bend_ends: usize,
    /// A slide to the next note; `true`: that is not played again.
    pub slide: Option<bool>,
    /// Elements of `<articulations>` that are slides in or out.
    pub lines: Vec<&'static str>,
    pub harmonic: Option<Harmonic>,
    pub hammer: bool,
    /// What a finger's sign says: 1 to 5 are a keyboard's, the MusicXML import decides.
    pub finger: Option<String>,
}

/// How a harmonic is played: Taktloft's name of its kind, and the frets between the fretting
/// finger and where the string is touched.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Harmonic {
    pub kind: &'static str,
    pub above: f32,
}

pub(crate) const NATURAL: &str = "Natural";

impl Harmonic {
    const NATURAL: Harmonic = Harmonic {
        kind: NATURAL,
        above: 0.0,
    };

    /// One that sounds this many semitones above the fretted note.
    pub fn sounding(semitones: i32) -> Harmonic {
        let above = match semitones {
            19 => 7.0,
            24 => 5.0,
            28 => 4.0,
            31 => 3.2,
            34 => 2.7,
            36 => 2.4,
            _ => 12.0,
        };
        Harmonic {
            kind: "Artificial",
            above,
        }
    }
}

/// The kind of harmonic by the text of a line above it.
pub(crate) fn harmonic_kind(text: &str) -> &'static str {
    let letters: String = text.chars().filter(|c| c.is_alphabetic()).collect();
    match letters.to_lowercase().as_str() {
        "nh" | "harm" => NATURAL,
        "ph" => "Pinch",
        "sh" => "Semi",
        "th" => "Tap",
        "fdbk" => "Feedback",
        _ => "Artificial",
    }
}

/// The line of a vibrato as MusicXML names it: by hand or, jagged, with the whammy bar.
pub(crate) fn vibrato(kind: &str) -> Option<&'static str> {
    match kind {
        "guitarVibratoWide" => Some("guitarWideVibratoStroke"),
        "vibratoSawtooth" => Some("wiggleSawtooth"),
        "vibratoSawtoothWide" => Some("wiggleSawtoothWide"),
        _ => None,
    }
}

/// How a chord is played.
#[derive(Clone, Debug, Default)]
pub(crate) struct Play {
    /// Elements of `<articulations>`.
    pub articulations: Vec<&'static str>,
    /// Elements of `<technical>`, and texts of its `<other-technical>`.
    pub technical: Vec<&'static str>,
    pub other: Vec<&'static str>,
    /// `true`: from the highest string.
    pub arpeggio: Option<bool>,
    pub tremolo: u8,
    pub trill: bool,
    pub whammy: Curve,
    pub palm_mute: bool,
    pub let_ring: bool,
    /// The `smufl` name of the wavy line over it; `Some(None)` is a plain one.
    pub vibrato: Option<Option<&'static str>>,
    /// Under a slur that goes on.
    pub slurred: bool,
    /// That slur is one for legato playing, not a hammer-on or pull-off: it goes on from here.
    pub legato: bool,
    /// Such a slur comes from the beat before.
    pub slur_stops: bool,
    /// The pick scrapes along the strings.
    pub scrape: bool,
    /// The shape of the fermata over it, as MusicXML names it.
    pub fermata: Option<&'static str>,
}

/// A rest (without notes) or a chord.
#[derive(Clone, Debug)]
pub(crate) struct Event {
    pub at: Rational,
    pub length: Rational,
    pub value: Option<Value>,
    pub tuplet: Option<model::Tuplet>,
    pub grace: Option<Grace>,
    pub notes: Vec<Note>,
    /// Line, `syllabic` and text.
    pub lyrics: Vec<(u8, String, String)>,
    pub play: Play,
}

/// The grace note a chord is, and whether it comes after its main note.
pub(crate) fn grace(chord: Node) -> Option<(Grace, bool)> {
    elements(chord).find_map(|e| match e.tag_name().name() {
        "acciaccatura" => Some((Grace::Short, false)),
        "appoggiatura" | "grace4" | "grace16" | "grace32" => Some((Grace::Long, false)),
        "grace8after" | "grace16after" | "grace32after" => Some((Grace::Short, true)),
        _ => None,
    })
}

/// The points of a `<Bend>` or `<TremoloBar>`: they count to 60, and 100 is a whole tone.
pub(crate) fn curve(node: Node) -> Curve {
    let mut points: Curve = children(node, "point")
        .take(60)
        .filter_map(|p| {
            let time: f32 = attribute(p, "time")?;
            let pitch: f32 = attribute(p, "pitch")?;
            let usual = time.is_finite() && pitch.is_finite();
            usual.then(|| {
                (
                    time.clamp(0.0, 60.0) * 100.0 / 60.0,
                    pitch.clamp(-1200.0, 1200.0) / 50.0,
                )
            })
        })
        .collect();
    points.sort_by(|a, b| a.0.total_cmp(&b.0));
    if points.iter().all(|p| p.1 == 0.0) {
        points.clear();
    }
    points
}

/// The spanner that starts here, by its type, and where it ends.
pub(crate) fn starting<'a>(spanner: Node<'a>) -> Option<(&'a str, Distance)> {
    let next = child(spanner, "next")?;
    Some((spanner.attribute("type")?, Distance::read(next)))
}

/// The lyrics of a chord or a rest.
pub(crate) fn lyrics(node: Node) -> Vec<(u8, String, String)> {
    let all = children(node, "Lyrics").take(64);
    let read = all.map(|lyric| {
        let line = number::<u8>(lyric, "no").unwrap_or(0).min(63) + 1;
        let syllabic = match text(lyric, "syllabic") {
            known @ ("begin" | "middle" | "end") => known,
            _ => "single",
        };
        (line, syllabic.to_string(), text::of(lyric))
    });
    read.filter(|(_, _, text)| !text.is_empty()).collect()
}

/// How the elements inside a `<Chord>` say it is played.
pub(crate) fn play(chord: Node, report: &mut ImportReport) -> Play {
    let mut play = Play::default();
    for element in elements(chord) {
        match element.tag_name().name() {
            "Articulation" => articulation(text(element, "subtype"), &mut play, report),
            // 4.x; before, they were articulations.
            "Ornament" => ornament(text(element, "subtype"), &mut play, report),
            "Arpeggio" => {
                let subtype = number::<u8>(element, "subtype").unwrap_or(0);
                play.arpeggio = Some(matches!(subtype, 2 | 5));
                // Straight ones are drawn as a stroke, wavy ones and brackets as an arpeggio.
                if matches!(subtype, 4 | 5) {
                    play.other.push(techniques::BRUSH);
                }
            }
            "Tremolo" | "TremoloSingleChord" => match text(element, "subtype") {
                "r8" => play.tremolo = 1,
                "r16" => play.tremolo = 2,
                "r32" | "r64" | "buzzroll" => play.tremolo = 3,
                _ => report.add(ImportIssue::Ornaments),
            },
            "TremoloTwoChord" => report.add(ImportIssue::Ornaments),
            _ => {}
        }
    }
    play
}

fn ornament(subtype: &str, play: &mut Play, report: &mut ImportReport) {
    if subtype.eq_ignore_ascii_case("ornamentTrill") {
        play.trill = true;
    } else {
        report.add(ImportIssue::Ornaments);
    }
}

/// The shape MusicXML has for a fermata, whose names changed from version to version.
pub(crate) fn fermata(subtype: &str) -> &'static str {
    let name = subtype.to_ascii_lowercase();
    if name.contains("short") {
        "angled"
    } else if name.contains("long") {
        "square"
    } else {
        "normal"
    }
}

fn articulation(subtype: &str, play: &mut Play, report: &mut ImportReport) {
    match subtype {
        "Slap" => return play.other.push(techniques::SLAP),
        "Pop" => return play.other.push(techniques::POP),
        "Tap" => return play.technical.push("tap"),
        "guitarFadeIn" | "fadein" => return play.other.push(techniques::FADE_IN),
        "guitarFadeOut" | "fadeout" => return play.other.push(techniques::FADE_OUT),
        "guitarVolumeSwell" | "volumeswell" => return play.other.push(techniques::VOLUME_SWELL),
        "stringsUpBow" => return play.technical.push("up-bow"),
        "stringsDownBow" => return play.technical.push("down-bow"),
        "pluckedSnapPizzicatoAbove" | "pluckedSnapPizzicatoBelow" => {
            return play.technical.push("snap-pizzicato");
        }
        _ => {}
    }
    if subtype.contains("ermata") {
        play.fermata = Some(fermata(subtype));
        return;
    }
    let Some(name) = subtype.strip_prefix("artic") else {
        return ornament(subtype, play, report);
    };
    // Such as articAccentStaccatoAbove: two of them in one sign.
    let known = [
        ("Accent", "accent"),
        ("Marcato", "strong-accent"),
        ("Staccat", "staccato"),
        ("Tenuto", "tenuto"),
    ];
    let before = play.articulations.len();
    let found = known.iter().filter(|(part, _)| name.contains(part));
    play.articulations
        .extend(found.map(|(_, element)| *element));
    if play.articulations.len() == before {
        report.add(ImportIssue::Ornaments);
    }
}

/// Reads the `<Note>`s of a chord. `old`: MuseScore 3, which calls dead notes ghost notes;
/// `raised`: semitones that an octave sign makes them higher.
pub(crate) fn notes(
    chord: Node,
    player: &Player,
    (old, raised): (bool, i32),
    report: &mut ImportReport,
) -> Vec<Note> {
    let mut notes = Vec::new();
    for node in children(chord, "Note").take(MAX_NOTES) {
        let pitch = number::<i32>(node, "pitch").filter(|p| (0..=127).contains(p));
        let pitch = pitch.map(|p| p + raised).filter(|p| (0..=127).contains(p));
        let Some(pitch) = pitch else {
            report.add(ImportIssue::Notes);
            continue;
        };
        notes.push(note(node, pitch, player, old, report));
    }
    harmonics(&mut notes, player);
    notes
}

fn note(node: Node, pitch: i32, player: &Player, old: bool, report: &mut ImportReport) -> Note {
    let head = text(node, "head");
    let is = |name| text(node, name) == "1";
    let plucked = player.plucked;
    let cross = head.contains("cross") || head == "xcircle" || head.starts_with("diamond");
    let (string, fret) = (number::<u8>(node, "string"), number(node, "fret"));
    let mut note = Note {
        pitch,
        held: string.and_then(|s| s.checked_add(1)).zip(fret),
        place: player.place(string, fret, pitch),
        cross,
        dead: is("dead") || (old && is("ghost")) || (plucked && head == "cross"),
        ghost: !old && is("ghost"),
        slash: head == "slash",
        ..Note::default()
    };
    if player.drums {
        note.dead = false;
    } else if plucked && head.starts_with("diamond") {
        note.harmonic = Some(Harmonic::NATURAL);
    }
    let mut brackets = 0;
    for element in elements(node) {
        match element.tag_name().name() {
            "Bend" => note.bend = curve(element),
            "ChordLine" => {
                let line = match text(element, "subtype") {
                    "1" | "fall" => "falloff",
                    "2" | "doit" => "doit",
                    "3" | "plop" => "plop",
                    "4" | "scoop" => "scoop",
                    _ => continue,
                };
                note.lines.push(line);
            }
            "Symbol" => {
                brackets += usize::from(text(element, "name").starts_with("noteheadParenthesis"));
            }
            "HeadParentheses" | "Parenthesis" => brackets += 1,
            "Fingering" if note.finger.is_none() => note.finger = Some(text::of(element)),
            "Fingering" => report.add(ImportIssue::Fingering),
            "tuning" => {
                let cents: f32 = content(element).parse().unwrap_or(0.0);
                if cents != 0.0 {
                    report.add(ImportIssue::Pitches);
                }
            }
            "Spanner" => note_spanner(element, &mut note),
            _ => {}
        }
    }
    note.ghost |= brackets > 0;
    note
}

fn note_spanner(spanner: Node, note: &mut Note) {
    let kind = spanner.attribute("type").unwrap_or_default();
    if child(spanner, "prev").is_some() {
        match kind {
            "Tie" => note.tied = true,
            "GuitarBend" => note.bend_ends += 1,
            _ => {}
        }
    }
    match starting(spanner) {
        Some(("Glissando", _)) => {
            let line = child(spanner, "Glissando");
            let shift = line.is_some_and(|l| text(l, "glissandoShift") == "1");
            note.slide = Some(!shift);
        }
        Some(("GuitarBend", _)) => {
            let Some(bend) = child(spanner, "GuitarBend") else {
                return;
            };
            let share = |name, usual: f32| {
                let share = number::<f32>(bend, name).filter(|s| s.is_finite());
                share.unwrap_or(usual).clamp(0.0, 1.0) * 100.0
            };
            note.bend_starts.push(BendStart {
                kind: number(bend, "guitarBendType").unwrap_or(0),
                from: share("bendStartTimeFactor", 0.0),
                until: share("bendEndTimeFactor", 1.0),
            });
        }
        _ => {}
    }
}

/// An artificial harmonic is two notes on one string: the one that is held, silent, and the one
/// that sounds, with a diamond. Taktloft has the held one with a mark.
fn harmonics(notes: &mut Vec<Note>, player: &Player) {
    let sounding: Vec<Note> = notes
        .iter()
        .filter(|n| n.harmonic.is_some() && n.place.is_none())
        .cloned()
        .collect();
    let mut merged = Vec::new();
    for high in &sounding {
        let held = notes
            .iter_mut()
            .filter(|n| n.harmonic.is_none() && n.place.is_some() && !merged.contains(&n.place))
            .find(|n| n.pitch < high.pitch && high.pitch - n.pitch <= 36);
        let Some(held) = held else { continue };
        let above = high.pitch - held.pitch;
        // At a node of the open string it is a natural one.
        let natural = matches!(
            (held.place, above),
            (Some((_, 12)), 0) | (Some((_, 7)), 12) | (Some((_, 5)), 19) | (Some((_, 4)), 24)
        );
        held.harmonic = Some(if natural {
            Harmonic::NATURAL
        } else {
            Harmonic::sounding(above)
        });
        held.tied |= high.tied;
        held.slide = held.slide.or(high.slide);
        if held.bend.is_empty() && held.bend_starts.is_empty() {
            held.bend.clone_from(&high.bend);
        }
        merged.push(held.place);
    }
    if !merged.is_empty() {
        notes.retain(|n| n.harmonic.is_none() || n.place.is_some());
    }
    for note in notes
        .iter_mut()
        .filter(|n| n.harmonic == Some(Harmonic::NATURAL))
    {
        // On its own with a fret: the pitch there, not the one that sounds.
        if let Some(pitch) = player.pitch(note.held) {
            note.place = note.held;
            note.pitch = pitch;
        }
    }
}

/// Gives the notes under a line that says how they are played that kind of harmonic.
pub(crate) fn name_harmonics(notes: &mut [Note], kind: &'static str, player: &Player) {
    let marked = notes.iter().any(|n| n.harmonic.is_some());
    for note in notes {
        let Some(harmonic) = &mut note.harmonic else {
            if !marked {
                let above = if kind == NATURAL { 0.0 } else { 12.0 };
                note.harmonic = Some(Harmonic { kind, above });
            }
            continue;
        };
        if kind != NATURAL && harmonic.kind == NATURAL {
            // At a node of the open string both are the same, but for the line.
            let open = note
                .place
                .and_then(|(string, _)| player.pitch(Some((string, 0))));
            let fretted = open.map_or(0, |open| note.pitch - open);
            *harmonic = Harmonic::sounding(match fretted {
                5 => 19,
                7 => 12,
                4 => 24,
                _ => 12,
            });
        }
        harmonic.kind = kind;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use io_musicxml::parse;

    #[test]
    fn note_values() {
        let read = |xml: &str| {
            let document = parse(xml).unwrap();
            Value::read(document.root_element()).map(|v| (v.name, v.length))
        };
        let chord = |kind: &str, dots: &str| {
            read(&format!(
                "<Chord><durationType>{kind}</durationType><dots>{dots}</dots></Chord>"
            ))
        };
        assert_eq!(chord("quarter", ""), Some(("quarter", Rational::new(1, 4))));
        assert_eq!(chord("half", "2"), Some(("half", Rational::new(7, 8))));
        assert_eq!(chord("measure", "0"), None);
        assert!(chord("eighth", "200").is_some());
    }

    #[test]
    fn articulations_with_two_marks() {
        let mut report = ImportReport::default();
        let mut play = Play::default();
        articulation("articAccentStaccatoAbove", &mut play, &mut report);
        assert_eq!(play.articulations, ["accent", "staccato"]);
        assert!(report.is_empty());
        articulation("articUnknownBelow", &mut play, &mut report);
        articulation("ornamentTurn", &mut play, &mut report);
        assert_eq!(report.count(ImportIssue::Ornaments), 2);
        articulation("ornamentTrill", &mut play, &mut report);
        assert!(play.trill);
    }

    #[test]
    fn curves_are_in_percent_and_semitones() {
        let of = |points: &str| {
            let xml = format!("<Bend>{points}</Bend>");
            let document = parse(&xml).unwrap();
            curve(document.root_element())
        };
        assert_eq!(
            of("<point time=\"30\" pitch=\"100\"/><point time=\"0\" pitch=\"0\"/>"),
            [(0.0, 0.0), (50.0, 2.0)]
        );
        assert!(of("<point time=\"0\" pitch=\"0\"/><point time=\"60\" pitch=\"0\"/>").is_empty());
        assert!(of("<point time=\"NaN\" pitch=\"1e99\"/><point/>").is_empty());
    }
}
