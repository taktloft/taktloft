// SPDX-FileCopyrightText: 2026 Andreas Strasser
// SPDX-License-Identifier: GPL-3.0-or-later

//! Reads a DrumGizmo kit's XML: the kit file lists the channels and where each instrument's
//! file is; an instrument file lists its hits with their "power" and a multi-channel WAV.

use std::collections::HashMap;

use anyhow::{Context, Result, anyhow};

/// One hit.
#[derive(Clone, Debug, PartialEq)]
pub struct Hit {
    pub name: String,
    /// The hit's strength; only its ratio to the instrument's loudest hit matters.
    pub power: f32,
    /// The WAV file, relative to the kit folder, with `/` as separator.
    pub file: String,
}

#[derive(Clone, Debug, Default)]
pub struct Instrument {
    pub hits: Vec<Hit>,
    /// Channel name -> 0-based channel in the WAV files.
    pub channels: HashMap<String, usize>,
}

/// The kit file: instrument name -> its XML file (relative to the kit folder).
pub fn parse_kit(xml: &str) -> Result<Vec<(String, String)>> {
    let doc = roxmltree::Document::parse(xml).context("kit XML")?;
    Ok(doc
        .descendants()
        .filter(|n| n.has_tag_name("instrument") && n.attribute("file").is_some())
        .filter_map(|n| {
            Some((
                n.attribute("name")?.to_string(),
                n.attribute("file")?.to_string(),
            ))
        })
        .collect())
}

/// An instrument file. `dir` is the folder of that file relative to the kit folder (`""` or
/// `"Snare/"`), which the hits' file names are relative to.
pub fn parse_instrument(xml: &str, dir: &str) -> Result<Instrument> {
    let doc = roxmltree::Document::parse(xml).context("instrument XML")?;
    let mut instrument = Instrument::default();
    for sample in doc.descendants().filter(|n| n.has_tag_name("sample")) {
        let name = sample.attribute("name").unwrap_or_default().to_string();
        let power: f32 = sample
            .attribute("power")
            .ok_or_else(|| anyhow!("sample {name} has no power"))?
            .parse()
            .with_context(|| format!("power of {name}"))?;
        let mut file = None;
        for audio in sample.children().filter(|n| n.has_tag_name("audiofile")) {
            let f = audio.attribute("file").unwrap_or_default();
            file.get_or_insert_with(|| format!("{dir}{f}"));
            if let (Some(channel), Some(index)) =
                (audio.attribute("channel"), audio.attribute("filechannel"))
            {
                let index: usize = index.parse().context("filechannel")?;
                instrument
                    .channels
                    .entry(channel.to_string())
                    .or_insert(index.saturating_sub(1));
            }
        }
        let file = file.ok_or_else(|| anyhow!("sample {name} has no audio file"))?;
        instrument.hits.push(Hit { name, power, file });
    }
    Ok(instrument)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_kit_and_instrument() {
        let kit = parse_kit(
            r#"<drumkit><channels><channel name="A"/></channels><instruments>
               <instrument name="Snare" file="Snare/Snare.xml"><channelmap in="A" out="A"/></instrument>
               </instruments></drumkit>"#,
        )
        .unwrap();
        assert_eq!(
            kit,
            vec![("Snare".to_string(), "Snare/Snare.xml".to_string())]
        );
        let i = parse_instrument(
            r#"<instrument name="Snare"><samples><sample name="S-1" power="0.5">
               <audiofile filechannel="1" file="samples/1.wav" channel="A"/>
               <audiofile filechannel="2" file="samples/1.wav" channel="B"/></sample></samples></instrument>"#,
            "Snare/",
        )
        .unwrap();
        assert_eq!(i.hits[0].file, "Snare/samples/1.wav");
        assert_eq!((i.channels["A"], i.channels["B"]), (0, 1));
    }
}
