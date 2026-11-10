// SPDX-FileCopyrightText: 2026 Andreas Strasser
// SPDX-License-Identifier: GPL-3.0-or-later

//! SF3 → SF2 conversion.
//!
//! SF3 is MuseScore's compressed SoundFont: an SF2 file whose samples are Ogg Vorbis streams.
//! A compressed sample has bit `0x10` set in its sample type; its `start` and `end` are byte
//! offsets of the Vorbis stream in the `smpl` chunk, and its loop points count frames from
//! the start of the decoded sample. `rustysynth` reads only SF2, so we decode every sample
//! and write an SF2 image in memory.

use std::io::Cursor;

use crate::Error;

/// Sample type flag of a Vorbis-compressed sample (SF3).
const VORBIS: u16 = 0x10;
/// Size of one `shdr` record.
const SHDR_SIZE: usize = 46;
/// The SF2 spec asks for at least 46 zero frames after each sample.
const PADDING: usize = 46;

/// What the conversion did.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Conversion {
    pub samples: usize,
    pub compressed: usize,
    pub decoded_frames: u64,
    /// Compressed samples whose loop points don't fit inside the decoded sample. Should be 0;
    /// otherwise the loop interpretation is wrong for this file.
    pub loops_out_of_range: usize,
}

/// One RIFF chunk: its four-character id and its data (without padding).
struct Chunk<'a> {
    id: [u8; 4],
    data: &'a [u8],
}

fn read_chunks(mut data: &[u8]) -> Result<Vec<Chunk<'_>>, Error> {
    let mut chunks = Vec::new();
    while data.len() >= 8 {
        let id = [data[0], data[1], data[2], data[3]];
        let size = u32::from_le_bytes([data[4], data[5], data[6], data[7]]) as usize;
        let body = data
            .get(8..8 + size)
            .ok_or_else(|| Error::Riff(format!("chunk {} runs past the end", fourcc(&id))))?;
        chunks.push(Chunk { id, data: body });
        let padded = 8 + size + (size & 1);
        data = data.get(padded..).unwrap_or(&[]);
    }
    Ok(chunks)
}

fn fourcc(id: &[u8; 4]) -> String {
    String::from_utf8_lossy(id).into_owned()
}

/// The sub-chunks of the `LIST` chunk of type `list_type` among `chunks`.
fn list<'a>(chunks: &[Chunk<'a>], list_type: &[u8; 4]) -> Result<Vec<Chunk<'a>>, Error> {
    let chunk = chunks
        .iter()
        .find(|c| &c.id == b"LIST" && c.data.starts_with(list_type))
        .ok_or_else(|| Error::Riff(format!("no LIST {} chunk", fourcc(list_type))))?;
    read_chunks(&chunk.data[4..])
}

#[derive(Clone, Copy, Debug)]
struct SampleHeader {
    start: u32,
    end: u32,
    loop_start: u32,
    loop_end: u32,
    sample_type: u16,
}

impl SampleHeader {
    fn read(record: &[u8]) -> SampleHeader {
        let u32_at = |i: usize| u32::from_le_bytes(record[i..i + 4].try_into().unwrap());
        SampleHeader {
            start: u32_at(20),
            end: u32_at(24),
            loop_start: u32_at(28),
            loop_end: u32_at(32),
            sample_type: u16::from_le_bytes([record[44], record[45]]),
        }
    }

    fn write(&self, record: &mut [u8]) {
        record[20..24].copy_from_slice(&self.start.to_le_bytes());
        record[24..28].copy_from_slice(&self.end.to_le_bytes());
        record[28..32].copy_from_slice(&self.loop_start.to_le_bytes());
        record[32..36].copy_from_slice(&self.loop_end.to_le_bytes());
        record[44..46].copy_from_slice(&self.sample_type.to_le_bytes());
    }
}

/// The top-level chunks of a SoundFont: (INFO, sdta, pdta) sub-chunks.
type Parts<'a> = (Vec<Chunk<'a>>, Vec<Chunk<'a>>, Vec<Chunk<'a>>);

fn parse(file: &[u8]) -> Result<Parts<'_>, Error> {
    if file.len() < 12 || &file[0..4] != b"RIFF" || &file[8..12] != b"sfbk" {
        return Err(Error::Riff("not a SoundFont (RIFF sfbk) file".into()));
    }
    let top = read_chunks(&file[12..])?;
    Ok((
        list(&top, b"INFO")?,
        list(&top, b"sdta")?,
        list(&top, b"pdta")?,
    ))
}

fn shdr<'a>(pdta: &[Chunk<'a>]) -> Result<&'a [u8], Error> {
    let data = pdta
        .iter()
        .find(|c| &c.id == b"shdr")
        .ok_or_else(|| Error::Riff("no shdr chunk".into()))?
        .data;
    if data.len() % SHDR_SIZE != 0 || data.len() < SHDR_SIZE {
        return Err(Error::Riff("shdr size is not a multiple of 46".into()));
    }
    Ok(data)
}

/// Whether `file` is an SF3 (at least one Vorbis-compressed sample).
pub fn is_sf3(file: &[u8]) -> Result<bool, Error> {
    let (_, _, pdta) = parse(file)?;
    Ok(shdr(&pdta)?
        .as_chunks::<SHDR_SIZE>()
        .0
        .iter()
        .any(|r| SampleHeader::read(r).sample_type & VORBIS != 0))
}

fn decode_vorbis(stream: &[u8]) -> Result<Vec<i16>, Error> {
    let mut reader = lewton::inside_ogg::OggStreamReader::new(Cursor::new(stream))
        .map_err(|e| Error::Vorbis(e.to_string()))?;
    let channels = usize::from(reader.ident_hdr.audio_channels.max(1));
    let mut pcm = Vec::new();
    while let Some(packet) = reader
        .read_dec_packet_itl()
        .map_err(|e| Error::Vorbis(e.to_string()))?
    {
        // SoundFont samples are mono; keep the first channel if a stream isn't.
        pcm.extend(packet.iter().step_by(channels));
    }
    Ok(pcm)
}

/// Decodes the sample `header` (index `i`) to 16-bit PCM.
fn decode_sample(smpl: &[u8], header: &SampleHeader, i: usize) -> Result<Vec<i16>, Error> {
    let (start, end) = (header.start as usize, header.end as usize);
    if header.sample_type & VORBIS != 0 {
        let stream = smpl
            .get(start..end)
            .ok_or_else(|| Error::Riff(format!("sample {i}: Vorbis data out of range")))?;
        decode_vorbis(stream)
    } else {
        let bytes = smpl
            .get(start * 2..end * 2)
            .ok_or_else(|| Error::Riff(format!("sample {i}: PCM data out of range")))?;
        Ok(bytes
            .as_chunks::<2>()
            .0
            .iter()
            .map(|b| i16::from_le_bytes(*b))
            .collect())
    }
}

fn write_chunk(out: &mut Vec<u8>, id: &[u8; 4], data: &[u8]) {
    out.extend_from_slice(id);
    out.extend_from_slice(&(data.len() as u32).to_le_bytes());
    out.extend_from_slice(data);
    if data.len() % 2 == 1 {
        out.push(0);
    }
}

fn write_list(out: &mut Vec<u8>, list_type: &[u8; 4], body: &[u8]) {
    let mut data = Vec::with_capacity(4 + body.len());
    data.extend_from_slice(list_type);
    data.extend_from_slice(body);
    write_chunk(out, b"LIST", &data);
}

/// Converts an SF3 file to an SF2 image, decoding the samples on `threads` threads.
pub fn sf3_to_sf2(file: &[u8], threads: usize) -> Result<(Vec<u8>, Conversion), Error> {
    let (info, sdta, pdta) = parse(file)?;
    let smpl = sdta
        .iter()
        .find(|c| &c.id == b"smpl")
        .ok_or_else(|| Error::Riff("no smpl chunk".into()))?
        .data;
    let shdr_data = shdr(&pdta)?;
    // The last record is the terminal "EOS" record.
    let count = shdr_data.len() / SHDR_SIZE - 1;
    let headers: Vec<SampleHeader> = shdr_data
        .as_chunks::<SHDR_SIZE>()
        .0
        .iter()
        .take(count)
        .map(|r| SampleHeader::read(r))
        .collect();

    // Decode in parallel: thread t takes samples t, t + threads, … (sample sizes vary a lot,
    // so interleaving balances better than contiguous ranges).
    let threads = threads.clamp(1, 64);
    let mut decoded: Vec<Option<Vec<i16>>> = vec![None; count];
    std::thread::scope(|scope| -> Result<(), Error> {
        let handles: Vec<_> = (0..threads)
            .map(|t| {
                let headers = &headers;
                scope.spawn(move || -> Result<Vec<(usize, Vec<i16>)>, Error> {
                    (t..count)
                        .step_by(threads)
                        .map(|i| Ok((i, decode_sample(smpl, &headers[i], i)?)))
                        .collect()
                })
            })
            .collect();
        for handle in handles {
            let part = handle
                .join()
                .map_err(|_| Error::Vorbis("decoder thread panicked".into()))??;
            for (i, pcm) in part {
                decoded[i] = Some(pcm);
            }
        }
        Ok(())
    })?;

    let mut report = Conversion {
        samples: count,
        ..Conversion::default()
    };
    let total: usize = decoded.iter().flatten().map(|p| p.len() + PADDING).sum();
    let mut new_smpl: Vec<u8> = Vec::with_capacity(total * 2);
    let mut new_shdr = shdr_data.to_vec();
    for (i, (header, pcm)) in headers.iter().zip(decoded).enumerate() {
        let pcm = pcm.unwrap_or_default();
        let offset = (new_smpl.len() / 2) as u32;
        let len = pcm.len() as u32;
        let (loop_start, loop_end) = if header.sample_type & VORBIS != 0 {
            report.compressed += 1;
            if header.loop_start > len || header.loop_end > len {
                report.loops_out_of_range += 1;
            }
            (header.loop_start, header.loop_end)
        } else {
            (
                header.loop_start.saturating_sub(header.start),
                header.loop_end.saturating_sub(header.start),
            )
        };
        report.decoded_frames += u64::from(len);
        for s in &pcm {
            new_smpl.extend_from_slice(&s.to_le_bytes());
        }
        new_smpl.resize(new_smpl.len() + PADDING * 2, 0);
        let new_header = SampleHeader {
            start: offset,
            end: offset + len,
            loop_start: offset + loop_start.min(len),
            loop_end: offset + loop_end.min(len),
            sample_type: header.sample_type & !VORBIS,
        };
        new_header.write(&mut new_shdr[i * SHDR_SIZE..(i + 1) * SHDR_SIZE]);
    }

    let mut info_body = Vec::new();
    for chunk in &info {
        if &chunk.id == b"ifil" {
            // Version 2.04: what the data now is.
            write_chunk(&mut info_body, b"ifil", &[2, 0, 4, 0]);
        } else {
            write_chunk(&mut info_body, &chunk.id, chunk.data);
        }
    }
    let mut sdta_body = Vec::with_capacity(new_smpl.len() + 8);
    write_chunk(&mut sdta_body, b"smpl", &new_smpl);
    drop(new_smpl);
    let mut pdta_body = Vec::new();
    for chunk in &pdta {
        let data = if &chunk.id == b"shdr" {
            &new_shdr[..]
        } else {
            chunk.data
        };
        write_chunk(&mut pdta_body, &chunk.id, data);
    }

    let mut body = Vec::with_capacity(4 + info_body.len() + sdta_body.len() + pdta_body.len() + 24);
    body.extend_from_slice(b"sfbk");
    write_list(&mut body, b"INFO", &info_body);
    write_list(&mut body, b"sdta", &sdta_body);
    drop(sdta_body);
    write_list(&mut body, b"pdta", &pdta_body);
    let mut out = Vec::with_capacity(body.len() + 8);
    write_chunk(&mut out, b"RIFF", &body);
    Ok((out, report))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A minimal SoundFont with one 16-bit PCM sample of 4 frames.
    fn tiny_sf2() -> Vec<u8> {
        let mut info = Vec::new();
        write_chunk(&mut info, b"ifil", &[2, 0, 1, 0]);
        let mut sdta = Vec::new();
        let pcm: Vec<u8> = [1i16, 2, 3, 4]
            .iter()
            .flat_map(|s| s.to_le_bytes())
            .chain([0u8; PADDING * 2])
            .collect();
        write_chunk(&mut sdta, b"smpl", &pcm);
        let mut record = vec![0u8; SHDR_SIZE];
        record[..4].copy_from_slice(b"test");
        SampleHeader {
            start: 0,
            end: 4,
            loop_start: 1,
            loop_end: 3,
            sample_type: 1,
        }
        .write(&mut record);
        let mut shdr = record.clone();
        shdr.extend_from_slice(&[0u8; SHDR_SIZE]);
        let mut pdta = Vec::new();
        write_chunk(&mut pdta, b"shdr", &shdr);
        let mut body = b"sfbk".to_vec();
        write_list(&mut body, b"INFO", &info);
        write_list(&mut body, b"sdta", &sdta);
        write_list(&mut body, b"pdta", &pdta);
        let mut out = Vec::new();
        write_chunk(&mut out, b"RIFF", &body);
        out
    }

    #[test]
    fn rewriting_an_uncompressed_font_keeps_its_samples_and_loops() {
        let file = tiny_sf2();
        assert!(!is_sf3(&file).unwrap());
        let (out, report) = sf3_to_sf2(&file, 2).unwrap();
        assert_eq!(report.samples, 1);
        assert_eq!(report.compressed, 0);
        assert_eq!(report.decoded_frames, 4);
        let (info, sdta, pdta) = parse(&out).unwrap();
        assert_eq!(info[0].data, &[2, 0, 4, 0]);
        assert_eq!(&sdta[0].data[..8], &[1, 0, 2, 0, 3, 0, 4, 0]);
        let header = SampleHeader::read(shdr(&pdta).unwrap());
        assert_eq!((header.start, header.end), (0, 4));
        assert_eq!((header.loop_start, header.loop_end), (1, 3));
    }

    #[test]
    fn rejects_files_that_are_not_soundfonts() {
        assert!(sf3_to_sf2(b"RIFF\0\0\0\0WAVE", 1).is_err());
    }
}
