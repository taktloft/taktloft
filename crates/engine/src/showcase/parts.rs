// SPDX-FileCopyrightText: 2026 Taktloft contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! What everybody plays in the demo song, section by section (the text is explained in
//! [`super::notation`]).
//!
//! The riff walks up the E minor pentatonic scale and answers itself with D5 A5 E, the "double
//! plagal" cadence of classic rock. The verse is bass, drums and voice; the chorus opens into G
//! major, with an A major chord that E minor doesn't have (`knowledge/rock-songwriting.md`).

/// `pattern` once per chord of `chords`, with the chord's name for every `$`.
fn on(pattern: &str, chords: &str) -> String {
    let bars: Vec<String> = chords.split(' ').map(|c| pattern.replace('$', c)).collect();
    bars.join("|")
}

fn song(sections: &[&str]) -> String {
    sections.join("|")
}

const REST_4: &str = "-|-|-|-";
const REST_8: &str = "-|-|-|-|-|-|-|-";

// The voice. Its bars are cut to the syllables of `LYRICS`.

const VERSE: &str = "e e:G4 e:E4 s:E4 s:E4 q:A4 q:G4|e e:G4 e:E4 e:D4 q:E4,v q\
    |e e:G4 e:E4 s:E4 s:E4 q:A4 q:G4|e e:E4 e:G4 e:A4 q:B4,iv q\
    |e e:B4 e:A4 s:G4 s:G4 q:A4 q:B4|e e:A4 e:G4 e:E4 q:G4,v q\
    |e e:B4 e:A4 s:G4 s:E4 q:A4 q:G4|e e:E4 e:G4 e:F#4 q:E4,V q";
const PRE: &str = "e e:E4 e:G4 e.:A4 s:G4 q.:A4,v|q e.:C5 s:B4 h:G4,v\
    |e e:G4 e:A4 e.:B4 s:A4 q.:D5,v|q e.:B4 s:B4 h:D#5,iV";
const HOOK: &str = "h:D5,iv e e.:B4 s:D5 e:E5|e:E5,~ q.:D5,v h\
    |e e:C#5 e:C#5 e:B4 q:E5,> e:D5 e:C#5|q.:C5 e:B4 h:G4,v\
    |h:D5,iv e e.:B4 s:D5 e:E5|e:E5,~ q.:D5,v h";
const LAST_LINE: &str = "e e:C#5 e:C#5 e:B4 q:E5,> e:D5 e:C#5";

pub fn voice() -> String {
    let chorus = format!("{HOOK}|{LAST_LINE}|q.:C5 e:D5 h:D#5,V");
    song(&[
        REST_8,
        VERSE,
        PRE,
        &chorus,
        REST_4,
        VERSE,
        PRE,
        &chorus,
        "q h.:B4,iv|q e:G4 e:G4 q:A4 q:G4|q.:B4 e:A4 e:G4 q.:D5,v|e:D5,~ q.:A4,v h\
         |q e:E4 e:G4 q.:B4 e:A4|q.:G4 e:A4 h:G4,v|q q.:C5 e:B4 q:A4,v|h:D#5,v h:F#5,iV",
        REST_8,
        &chorus,
        HOOK,
        // First ending, then the second, which goes for the highest note of the song.
        LAST_LINE,
        "q.:C5 e:D5 h:D#5,V",
        LAST_LINE,
        "h:G5,iV h:F#5,V",
        "-|h e:D5 q.:E5,v|-|h e:D5 q.:G5,V|q:D5 e.:B4 s:D5 q:E5 q:D5|w:E5,V",
    ])
}

const CHORUS_WORDS: &str = "Burn, burn the qui-et, light up the dead of the night _ _ \
    Call it a ri-ot, we'll be the ones set a-light _ _";

/// The words: the bar they start at, the lyric line (the pass of the repeat) and the text.
/// One word or syllable per sung note; `_` holds the one before it for another note.
pub fn lyrics() -> Vec<(usize, usize, String)> {
    let line = |bar, line, text: &str| (bar, line, text.to_string());
    let pre = "You say keep it down, keep it down But my heart's too loud for this town";
    let from_verse = |verse: &str| format!("{verse} {pre} {CHORUS_WORDS}");
    vec![
        line(
            8,
            0,
            &from_verse(
                "Mid-night on the stair-well, boots on the floor \
                 Neigh-bours at the ceil-ing, knock-ing for more \
                 Red light on the amp like a dev-il's eye \
                 No-bod-y up here ev-er learned good-night",
            ),
        ),
        line(
            32,
            0,
            &from_verse(
                "Lip-stick on the mir-ror, rust on the strings \
                 Bro-ken amp and heav-en knows what it brings \
                 Spend it like the mon-ey nev-er runs dry \
                 Kiss me like a cho-rus, nev-er ask why",
            ),
        ),
        line(
            52,
            0,
            "Hush, can you hear it? Fire in the wire _ \
             And it's call-ing out your name, loud-er now, loud-er!",
        ),
        line(68, 0, CHORUS_WORDS),
        line(76, 0, CHORUS_WORDS),
        line(
            76,
            1,
            "Burn, burn the si-lence, sing till the morn-ing is bright _ _ Love like a si-ren,",
        ),
        line(84, 1, "we'll be the ones set a-light _"),
        line(86, 0, "Burn it! Burn it! Burn all the qui-et down!"),
    ]
}

// The riff, for guitar and bass.

const RIFF: &str = "e.:6/0,> s:6/0,x e:6/3 q:5/0,> e:5/2 e:5/5 e:5/2\
    |e e:5/0,> s:5/1,h s:5/0 q:6/3 e:6/0 s:6/0,x s:6/0,x e:6/3,q\
    |e.:6/0,> s:6/0,x e:6/3 q:5/0,> e:5/2 e:5/5 e:5/2\
    |e e:5/0,> s:5/1,h s:5/0 q:6/3 e:@D5,> q:@A5,>";
const BASS_RIFF: &str = "e.:4/0,> s:4/0,x e:4/3 q:3/0,> e:3/2 e:3/5 e:3/2\
    |e e:3/0,> s:3/1,h s:3/0 q:4/3 e:4/0 s:4/0,x s:4/0,x e:4/3,q\
    |e.:4/0,> s:4/0,x e:4/3 q:3/0,> e:3/2 e:3/5 e:3/2\
    |e e:3/0,> s:3/1,h s:3/0 q:4/3 e:3/5,> q:3/0,>";
const HIGH_RIFF: &str = "e.:4/14,> s:4/14,x e:4/17 q:3/14,> e:2/12 e:2/15 e:2/12\
    |e e:3/14,> s:3/15,h s:3/14 q:4/17 e:4/14 s:4/14,x s:4/14,x e:4/17,q\
    |e.:4/14,> s:4/14,x e:4/17 q:3/14,> e:2/12 e:2/15 e:2/12\
    |e e:3/14,> s:3/15,h s:3/14 q:4/17 e:2/15,b q:2/15,rV";

/// Eighths with the accents 3 + 3 + 2, under every big part.
const DRIVE: &str = "e:@$,>!n e:@$*2 e:@$,> e:@$*2 e:@$,> e:@$";
const CHORUS_5: &str = "G5 D5 A5 C5 G5 D5 A5";
const DRIVE_CB: &str = "e:@C5,>!n e:@C5*2 e:@C5,> e:@B5,>!n e:@B5*2 e:@B5,>";
const STRUM: &str = "q:@$!dn e:@$!d e:@$!u e:@$,~ e:@$!u e:@$!d e:@$!u";
const STRUM_CB: &str = "q:@C!dn e:@C!d e:@C!u q:@B7!dn e:@B7!d e:@B7!u";
const CHORUS: &str = "G D A C G D A";

pub fn guitar_1() -> String {
    let chorus = format!("{}|{DRIVE_CB}", on(DRIVE, CHORUS_5));
    let pre = "e:@A5,m!n e:@A5,m*6 e:@A5,>|e:@C5,m!n e:@C5,m*6 e:@C5,>\
               |e:@D5,m!n< e:@D5,m!<*6 e:@D5,>!<|e:@B5,m!n< e:@B5,m!<*3 e:@B5,>!f*4";
    let stops = "-|-|-|h e e:@D5,> q:@A5,>";
    song(&[
        REST_4,
        RIFF,
        stops,
        stops,
        pre,
        &chorus,
        RIFF,
        RIFF,
        RIFF,
        pre,
        &chorus,
        "-|-|-|-|w:@E5,l!p|w:@C5,l!m|e:@A5,m!<*8|e:@B5,m!<*8",
        &on(DRIVE, "E5 G5 A5"),
        "e:@C5,>!n e:@C5*2 e:@C5,> e:@D5,>!n e:@D5*2 e:@D5,>",
        &on(DRIVE, "E5 G5 A5 B5"),
        REST_4,
        "-|-|w:@A5,l!m|e:@C5,m!<*4 e:@B5,m!<*4",
        &on(DRIVE, "G5 D5 A5 C5 G5 D5 A5"),
        DRIVE_CB,
        &on(DRIVE, "A5"),
        DRIVE_CB,
        RIFF,
        "e:@E5,^ e e:@G5,^ e e:@A5,^ e e:@D5,^ e:@D5,s|w:@E5,l^",
    ])
}

const CHOP: &str = "e s:@mute,x*2 e:@stab,.> e s:@mute,x*2 e:@stab,. q";

pub fn guitar_2() -> String {
    let chorus = format!("{}|{STRUM_CB}", on(STRUM, CHORUS));
    let chops = on(CHOP, "1 2 3");
    let stops = "h e e:@D5,> q:@A5,>";
    let arpeggio = "e:5/0,l e:4/2,l e:3/2,l e:2/1,l e:1/0,l e:2/1,l e:3/2,l e:4/2,l\
        |e:5/3,l e:4/2,l e:3/0,l e:2/1,l e:1/0,l e:2/1,l e:3/0,l e:4/2,l\
        |e:4/0,l!< e:3/2,l!< e:2/3,l!< e:1/2,l!< e:2/3,l!< e:3/2,l!< e:2/3,l!< e:1/2,l!<\
        |e:@B5,m!<*4 e:@B5,>!f*4";
    song(&[
        REST_4,
        RIFF,
        REST_4,
        &chops,
        stops,
        arpeggio,
        &chorus,
        RIFF,
        &chops,
        stops,
        &chops,
        stops,
        arpeggio,
        &chorus,
        // Seven of these bars are replaced by the eight bars of 7/8 (`SEVEN_EIGHT`).
        "-|-|-|-|-|-|-|h:@B5,l e:@B5,>!f*4",
        &on(STRUM, "Em G A"),
        "q:@C!dn e:@C!d e:@C!u q:@D!dn e:@D!d e:@D!u",
        &on(STRUM, "Em G A B7"),
        REST_8,
        &on(STRUM, CHORUS),
        STRUM_CB,
        &on(STRUM, "A"),
        STRUM_CB,
        RIFF,
        "e:@E5,^ e e:@G5,^ e e:@A5,^ e e:@D5,^ e:@D5,s|w:@Em,l^!d",
    ])
}

/// Guitar 2 in the bridge: 7/8 against the band's 4/4, on notes that fit every chord there.
pub const SEVEN_EIGHT: &str = "e:4/2,l> e:3/0,l e:2/0,l e:2/3,l> e:2/0,l e:3/0,l e:1/0,l";

pub fn acoustic() -> String {
    let soft = format!("{}|{STRUM_CB}", on(STRUM, CHORUS));
    let loud = on(STRUM, CHORUS);
    song(&[
        REST_8,
        REST_8,
        REST_4,
        REST_8,
        REST_4,
        REST_8,
        REST_4,
        REST_8,
        REST_8,
        REST_8,
        &soft,
        &loud,
        STRUM_CB,
        &on(STRUM, "A"),
        STRUM_CB,
        "-|-|-|-|-|w:@Em,l!d",
    ])
}

const OCTAVES: &str = "q.:5/10,i+3/12,i e:5/10+3/12 h:5/10,v+3/12,v|q.:5/9+3/11 e:5/9+3/11 h:5/9,v+3/11,v\
    |q.:5/7+3/9 e:5/7+3/9 h:5/7,v+3/9,v|q.:5/7+3/9 e:5/7+3/9 q:5/7+3/9 q:5/9,s+3/11,s\
    |q.:5/10,i+3/12,i e:5/10+3/12 h:5/10,v+3/12,v|q.:5/9+3/11 e:5/9+3/11 h:5/9,v+3/11,v\
    |q.:5/7+3/9 e:5/7+3/9 h:5/7,v+3/9,v";
const SOLO: &str = "q.:2/15,bV e:1/12 e:2/15,h e:2/12 q:3/14,v\
    |q:3/14,r e:3/12 e:4/14 q:3/12,v q:2/12,s\
    |e:2/15 e:1/12 e:2/14 q.:2/12 q:3/14,bv\
    |e3:1/15,h e3:1/12 e3:2/15 e3:2/15,h e3:2/12 e3:3/14 s:3/12,h s:3/14 s:2/12,h s:2/15 q:1/12,s\
    |q.:1/17,bV e:1/15 e:1/12 e:2/15 q:1/12,v\
    |q:1/15!t q:1/14!t q:1/12!t q:2/15!t\
    |q:3/14,pV e:3/12 e:4/14 s:4/12,h s:4/14 s:3/12,h s:3/14 q:2/12,s\
    |h:2/16,V h:1/14,V!w";

pub fn lead() -> String {
    let octaves = format!("{OCTAVES}|q.:5/7+3/9 e:5/7+3/9 h:5/6,v+3/8,v");
    // The tremolo-picked top line of the last chorus: d, d, c sharp, c, down to the B.
    let top = "w:1/10!t|w:1/10!t|w:1/9!t|w:1/8!t|w:1/10!t|w:1/10!t|w:1/9!t";
    song(&[
        REST_4,
        "-|-|-|h h:6/5,k",
        REST_8,
        "-|-|-|h h:6/5,k",
        REST_8,
        HIGH_RIFF,
        REST_8,
        "-|-|-|h h:6/5,k",
        &octaves,
        "q q:2/12,n+1/12,n h:1/7,nl|-|q q:3/12,n+2/12,n h:3/7,nl|q q:3/7,n h:4/7,nl\
         |q q:2/12,n+1/12,n h:1/7,nl|q q:3/12,n h:1/12,nl|q q:5/12,n h:1/12,nl|h h:6/5,k",
        SOLO,
        REST_8,
        top,
        "h:1/8!t h:1/7!t",
        "w:1/9!t",
        "h:1/12,V h:1/11,V",
        HIGH_RIFF,
        "e:4/14,^ e e:4/17,^ e e:3/14,^ e e:2/15,^ e:2/15,s|w:2/17,V",
    ])
}

pub fn organ() -> String {
    let chorus = "w:G3+B3+D4|w:F#3+A3+D4|w:E3+A3+C#4|w:E3+G3+C4|w:G3+B3+D4|w:F#3+A3+D4|w:E3+A3+C#4";
    let turn = "h:E3+G3+C4 h:D#3+F#3+B3";
    let pre = "w:E3+A3+C4|w:E3+G3+C4|w:F#3+A3+D4|w:F#3+B3+D#4";
    song(&[
        REST_8,
        REST_8,
        pre,
        chorus,
        turn,
        REST_4,
        REST_8,
        pre,
        chorus,
        turn,
        "w:E3+G3+B3!p|w:E3+G3+C4!p|w:D3+G3+B3!p|w:D3+F#3+A3!p|w:E3+G3+B3!m|w:E3+G3+C4!m|w:E3+A3+C4|w:D#3+F#3+B3",
        REST_8,
        "w:G3+B3+D4!p|w:F#3+A3+D4!p|w:E3+A3+C#4!p|w:E3+G3+C4!p|w:G3+B3+D4!m|w:F#3+A3+D4!m|w:E3+A3+C#4",
        turn,
        chorus,
        turn,
        "w:E3+A3+C#4",
        turn,
        "-|-|-|-|-|w:E3+G3+B3+E4",
    ])
}

pub fn bass() -> String {
    // Roots in eighths, with a step or two into the next chord.
    let (g, d) = ("e:4/3,>*6 e:3/2 e:3/4", "e:3/5,>*6 e:3/4 e:3/2");
    let (a, c) = ("e:3/0,>*6 q:3/2,s", "e:3/3,>*6 e:3/2 e:3/0");
    let turn = "e:3/3,>*4 e:3/2,>*4";
    let chorus = song(&[g, d, a, c, g, d, a, turn]);
    let pre = "e:3/0*7 e:3/2|e:3/3*7 e:3/4|e:3/5*7 e:3/3|e:3/2*4 e:3/2,>*4";
    song(&[
        BASS_RIFF,
        BASS_RIFF,
        BASS_RIFF,
        BASS_RIFF,
        pre,
        &chorus,
        BASS_RIFF,
        BASS_RIFF,
        BASS_RIFF,
        pre,
        &chorus,
        "h.:4/0,v q:4/3,s|h.:3/3,v q:3/2|h.:4/3,v q:4/5|h.:3/5,v q:3/2\
         |h.:4/0,v q:4/3,s|h.:3/3,v q:3/2|e:3/0!<*8|e:3/2!<*8",
        "e:4/0,>*6 e:4/3 e:4/2|e:4/3,>*6 e:3/0 e:4/4|e:3/0,>*6 q:3/2,s|e:3/3,>*4 e:3/5,>*4",
        "e:4/0,>*6 e:4/3 e:4/2|e:4/3,>*6 e:3/0 e:4/4|e:3/0,>*6 q:3/0|e:3/2,>*6 q:3/2,o",
        "-|-|-|-",
        "h.:4/3,v q:3/2|h.:3/5,v q:3/2|e:3/0!<*8|e:3/3!<*4 e:3/2!<*4",
        g,
        d,
        a,
        c,
        g,
        d,
        a,
        turn,
        a,
        turn,
        BASS_RIFF,
        "e:4/0,^ e e:4/3,^ e e:3/0,^ e e:3/5,^ e:3/5|w:4/0,^",
    ])
}

/// The drums, bar by bar: a pattern and how often it is played.
pub fn drums() -> Vec<&'static str> {
    const VERSE: &str = "K:X.....x.x.....x. S:....X..o....X... H:x.-.x.-.x.-.x.-.";
    const VERSE_K: &str = "K:X..x..X...x..... R:....X.......X..o H:x.-.x.-.x.-.x...";
    const OPEN: &str =
        "K:X..x..X...x..... R:....X.......X... H:x.-.x.-.x.-..... O:..............x.";
    const STOPS: &str =
        "K:X.X...X...X..... R:....X.....X.X... H:x.-.x.-......... C:..........X.....";
    const FILL: &str = "K:X.X...X......... S:....X.....X.XXX.";
    const TOMS: &str = "K:X...X...X...X... F:x.x.x.x.x.x.x.x. S:............o...";
    const TOMS_UP: &str = "K:X...X...X...X... F:+.+.+.+.+.+.+.+. S:....x.......x...";
    const BUILD: &str = "K:X...X...X...X... S:--xxxx++++XXXXXX F:x...x...X...X...";
    const CRASH: &str =
        "K:X.....X.X.X..... R:....X.......X... h:..x.x.x.x.x.x.x. C:X...............";
    const BIG: &str = "K:X.....X.X.X..... R:....X.......X... h:X.x.X.x.X.x.X.x.";
    const BIG_FILL: &str = "K:X.....X.X....... R:....X........... h:X.x.X.x......... N:........XX...... T:..........XX.... F:............XXXX";
    const HALF: &str = "K:X.........x..... R:........X....... D:x...x...x...x...";
    const HALF_C: &str =
        "K:X.........x..... R:........X....... D:....x...x...x... C:+...............";
    const RIDE: &str =
        "K:X..X..X.X.X..... R:....X.......X... B:X...X...X...X... D:..x...x...x...x.";
    const RIDE_C: &str = "K:X..X..X.X.X..... R:....X.......X... B:....X...X...X... D:..x...x...x...x. C:X...............";
    const WASH: &str =
        "K:X..X..X.X.X..... R:....X.......X..x C:X.......X....... c:....X.......X...";
    const KICK: &str = "K:x...x...x...x... P:....-.......-...";
    const HITS: &str = "K:X...X...X...X.X. R:X...X...X...X... C:X...X...X...X...";
    const LAST: &str = "K:X............... C:X............... c:X...............";
    const NONE: &str = "";
    let mut bars = Vec::new();
    let mut play = |pattern: &[&'static str]| bars.extend_from_slice(pattern);
    // Intro: the bass alone, the kick joins, then everybody.
    play(&[NONE, NONE, KICK, FILL]);
    play(&[CRASH, BIG, BIG, BIG_FILL]);
    let verse = [VERSE, VERSE_K, VERSE, STOPS, VERSE, OPEN, VERSE_K, STOPS];
    let pre = [TOMS, TOMS, TOMS_UP, BUILD];
    let chorus = [CRASH, BIG, CRASH, BIG, CRASH, BIG, CRASH, BIG_FILL];
    play(&verse);
    play(&pre);
    play(&chorus);
    play(&[CRASH, BIG, BIG, STOPS]);
    play(&verse);
    play(&pre);
    play(&chorus);
    // The bridge at half the pace, building up to the solo.
    play(&[HALF_C, HALF, HALF, HALF, HALF_C, HALF, TOMS_UP, BUILD]);
    play(&[RIDE_C, RIDE, RIDE_C, RIDE, RIDE_C, RIDE, RIDE_C, BIG_FILL]);
    // The quiet chorus: no drums, then the kick, then the way back up.
    play(&[LAST, NONE, NONE, NONE, KICK, KICK, TOMS_UP, BUILD]);
    play(&[
        WASH, WASH, WASH, WASH, WASH, WASH, WASH, BIG_FILL, WASH, BIG_FILL,
    ]);
    play(&[CRASH, BIG, BIG, STOPS, HITS, LAST]);
    bars
}
