// SPDX-FileCopyrightText: 2026 Andreas Strasser
// SPDX-License-Identifier: GPL-3.0-or-later

//! Writing stereo audio files block by block, for the audio export (issue #157): WAV and FLAC
//! in pure Rust (`hound`, `flacenc`), MP3 through LAME (`mp3lame-encoder`) and Ogg Vorbis
//! through libvorbis with the aoTuV patches (`vorbis_rs`). The C libraries are vendored in
//! their crates and built with `cc`.
//!
//! ```text
//!  Writer::new(sink, options) ──write(left, right)──▶ … ──finish()──▶ a complete file
//! ```
//!
//! Samples are `f32` in -1..1; louder ones are clipped. Integer formats of 16 bits get
//! triangular dither (one step of the 16-bit grid, from a fixed-seed generator, so the same
//! audio gives the same file); 24 bits and float are written as they are. Every format
//! streams: nothing of the song is held in memory beyond one encoder block. FLAC's header
//! (length, MD5) is written again at the end, so FLAC and WAV need a sink that can seek.

// A parser indexes into bytes that come from a file: a bad index is a panic on a broken file,
// so it is a lint here (#633; existing uses in lint-baseline.toml).
#![warn(clippy::indexing_slicing)]

use std::io::{Seek, SeekFrom, Write};
use std::num::{NonZeroU8, NonZeroU32};

use flacenc::bitsink::ByteSink;
use flacenc::component::{BitRepr, Stream};
use flacenc::error::Verify as _;
use flacenc::source::{Context, Fill as _, FrameBuf};

/// The file formats.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Format {
    Wav,
    Flac,
    Mp3,
    Ogg,
}

impl Format {
    pub const ALL: [Format; 4] = [Format::Wav, Format::Flac, Format::Mp3, Format::Ogg];

    /// The file name extension, without the dot.
    pub fn extension(self) -> &'static str {
        match self {
            Format::Wav => "wav",
            Format::Flac => "flac",
            Format::Mp3 => "mp3",
            Format::Ogg => "ogg",
        }
    }

    /// The format with this name or extension (`wav`, `flac`, `mp3`, `ogg`), any case.
    pub fn parse(name: &str) -> Option<Format> {
        Format::ALL.into_iter().find(|f| {
            f.extension()
                .eq_ignore_ascii_case(name.trim_start_matches('.'))
        })
    }

    /// The name shown to the user.
    pub fn label(self) -> &'static str {
        match self {
            Format::Wav => "WAV",
            Format::Flac => "FLAC",
            Format::Mp3 => "MP3",
            Format::Ogg => "Ogg Vorbis",
        }
    }
}

/// How to write a file.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Options {
    pub format: Format,
    pub sample_rate: u32,
    /// WAV: 16, 24 or 32 (32-bit float); FLAC: 16 or 24. Ignored by MP3 and Ogg.
    pub bits: u16,
    /// MP3: constant bit rate in kbit/s, one of [`MP3_BITRATES`].
    pub mp3_kbps: u32,
    /// Ogg Vorbis: quality from 0 to 10 (about 64 to 500 kbit/s for stereo; 6 is about
    /// 192 kbit/s).
    pub ogg_quality: f32,
}

impl Options {
    /// The defaults for `format`: 24-bit WAV and FLAC, 320 kbit/s MP3, Vorbis quality 6.
    pub fn new(format: Format, sample_rate: u32) -> Options {
        Options {
            format,
            sample_rate,
            bits: 24,
            mp3_kbps: 320,
            ogg_quality: 6.0,
        }
    }
}

/// The bit rates an MP3 can have here (kbit/s).
pub const MP3_BITRATES: [u32; 6] = [128, 160, 192, 224, 256, 320];

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error(transparent)]
    Io(#[from] std::io::Error),
    #[error("{0}")]
    Unsupported(String),
    #[error("{0}")]
    Encoder(String),
}

/// A file being written: [`Writer::write`] blocks, then [`Writer::finish`].
pub struct Writer<W: Write + Seek> {
    inner: Inner<W>,
    dither: Dither,
    /// Scratch for converted samples.
    scratch: Vec<i32>,
}

enum Inner<W: Write + Seek> {
    Wav(hound::WavWriter<W>, u16),
    Flac(Box<Flac<W>>),
    Mp3(Box<Mp3<W>>),
    Ogg(Box<vorbis_rs::VorbisEncoder<W>>),
}

impl<W: Write + Seek> Writer<W> {
    /// Starts a stereo file in `sink` (its header is written at once).
    pub fn new(sink: W, options: &Options) -> Result<Writer<W>, Error> {
        if options.sample_rate == 0 {
            return Err(Error::Unsupported("a sample rate of 0".into()));
        }
        let inner = match options.format {
            Format::Wav => {
                let (bits, float) = match options.bits {
                    16 => (16, false),
                    24 => (24, false),
                    32 => (32, true),
                    other => return Err(Error::Unsupported(format!("{other}-bit WAV"))),
                };
                let spec = hound::WavSpec {
                    channels: 2,
                    sample_rate: options.sample_rate,
                    bits_per_sample: bits,
                    sample_format: if float {
                        hound::SampleFormat::Float
                    } else {
                        hound::SampleFormat::Int
                    },
                };
                let writer = hound::WavWriter::new(sink, spec).map_err(wav_error)?;
                Inner::Wav(writer, bits)
            }
            Format::Flac => Inner::Flac(Box::new(Flac::new(sink, options)?)),
            Format::Mp3 => Inner::Mp3(Box::new(Mp3::new(sink, options)?)),
            Format::Ogg => {
                let rate = NonZeroU32::new(options.sample_rate).expect("checked above");
                let channels = NonZeroU8::new(2).expect("two");
                // A fixed serial: the same audio gives the same file.
                let mut builder =
                    vorbis_rs::VorbisEncoderBuilder::new_with_serial(rate, channels, sink, 0x7a6b);
                builder.bitrate_management_strategy(
                    vorbis_rs::VorbisBitrateManagementStrategy::QualityVbr {
                        target_quality: (options.ogg_quality / 10.0).clamp(-0.1, 1.0),
                    },
                );
                builder
                    .comment_tag("ENCODER", "Taktloft")
                    .map_err(|e| Error::Encoder(e.to_string()))?;
                let encoder = builder.build().map_err(|e| Error::Encoder(e.to_string()))?;
                Inner::Ogg(Box::new(encoder))
            }
        };
        Ok(Writer {
            inner,
            dither: Dither::new(),
            scratch: Vec::new(),
        })
    }

    /// Appends a block of samples (`left` and `right` of the same length).
    pub fn write(&mut self, left: &[f32], right: &[f32]) -> Result<(), Error> {
        debug_assert_eq!(left.len(), right.len());
        let frames = left.len().min(right.len());
        let (left, right) = (&left[..frames], &right[..frames]);
        match &mut self.inner {
            Inner::Wav(writer, bits) => match *bits {
                32 => {
                    for (l, r) in left.iter().zip(right) {
                        writer.write_sample(l.clamp(-1.0, 1.0)).map_err(wav_error)?;
                        writer.write_sample(r.clamp(-1.0, 1.0)).map_err(wav_error)?;
                    }
                }
                bits => {
                    self.scratch.clear();
                    self.dither.interleave(left, right, bits, &mut self.scratch);
                    for &s in &self.scratch {
                        writer.write_sample(s).map_err(wav_error)?;
                    }
                }
            },
            Inner::Flac(flac) => {
                self.scratch.clear();
                self.dither
                    .interleave(left, right, flac.bits, &mut self.scratch);
                flac.write(&self.scratch)?;
            }
            Inner::Mp3(mp3) => mp3.write(left, right)?,
            Inner::Ogg(encoder) => {
                let clipped = |c: &[f32]| c.iter().map(|x| x.clamp(-1.0, 1.0)).collect::<Vec<_>>();
                // libvorbis works best with blocks of about a thousand frames.
                for (l, r) in left.chunks(1024).zip(right.chunks(1024)) {
                    encoder
                        .encode_audio_block([clipped(l), clipped(r)])
                        .map_err(|e| Error::Encoder(e.to_string()))?;
                }
            }
        }
        Ok(())
    }

    /// Writes what is left and the final header, and flushes the sink.
    pub fn finish(self) -> Result<(), Error> {
        match self.inner {
            Inner::Wav(writer, _) => writer.finalize().map_err(wav_error),
            Inner::Flac(flac) => flac.finish(),
            Inner::Mp3(mp3) => mp3.finish(),
            Inner::Ogg(encoder) => {
                let mut sink = encoder
                    .finish()
                    .map_err(|e| Error::Encoder(e.to_string()))?;
                sink.flush()?;
                Ok(())
            }
        }
    }
}

/// Starts writing a file at `path` (see [`Writer::new`]).
pub fn create(
    path: &std::path::Path,
    options: &Options,
) -> Result<Writer<std::io::BufWriter<std::fs::File>>, Error> {
    let file = std::fs::File::create(path)?;
    Writer::new(std::io::BufWriter::new(file), options)
}

fn wav_error(error: hound::Error) -> Error {
    match error {
        hound::Error::IoError(e) => Error::Io(e),
        other => Error::Encoder(other.to_string()),
    }
}

/// Float to integer samples, interleaved, with triangular dither at 16 bits.
struct Dither {
    state: u32,
}

impl Dither {
    fn new() -> Dither {
        Dither { state: 0x2545_f491 }
    }

    /// A uniform random number in -0.5..0.5 (xorshift32).
    fn next(&mut self) -> f32 {
        let mut x = self.state;
        x ^= x << 13;
        x ^= x >> 17;
        x ^= x << 5;
        self.state = x;
        (x as f32 / u32::MAX as f32) - 0.5
    }

    fn interleave(&mut self, left: &[f32], right: &[f32], bits: u16, out: &mut Vec<i32>) {
        let scale = (1i64 << (bits - 1)) as f32;
        let (min, max) = (-scale, scale - 1.0);
        out.reserve(left.len() * 2);
        for (l, r) in left.iter().zip(right) {
            for x in [*l, *r] {
                let mut y = x.clamp(-1.0, 1.0) * scale;
                if bits <= 16 {
                    y += self.next() + self.next();
                }
                out.push(y.round().clamp(min, max) as i32);
            }
        }
    }
}

/// A FLAC stream encoded frame by frame as the samples come.
struct Flac<W: Write + Seek> {
    sink: W,
    bits: u16,
    config: flacenc::error::Verified<flacenc::config::Encoder>,
    stream: Stream,
    buffer: (FrameBuf, Context),
    /// Interleaved samples not yet a whole frame.
    pending: Vec<i32>,
    block: usize,
    /// Where the stream starts in the sink (its header is written again there).
    start: u64,
    header_len: usize,
}

impl<W: Write + Seek> Flac<W> {
    fn new(mut sink: W, options: &Options) -> Result<Flac<W>, Error> {
        let bits = match options.bits {
            16 | 24 => options.bits,
            other => return Err(Error::Unsupported(format!("{other}-bit FLAC"))),
        };
        let config = flacenc::config::Encoder::default()
            .into_verified()
            .map_err(|(_, e)| Error::Encoder(e.to_string()))?;
        let block = config.block_size;
        let rate = options.sample_rate as usize;
        let mut stream =
            Stream::new(rate, 2, bits as usize).map_err(|e| Error::Encoder(e.to_string()))?;
        stream
            .stream_info_mut()
            .set_block_sizes(block, block)
            .map_err(|e| Error::Encoder(e.to_string()))?;
        let start = sink.stream_position()?;
        let header = bytes(&stream)?;
        sink.write_all(&header)?;
        let buffer = (
            FrameBuf::with_size(2, block).map_err(|e| Error::Encoder(e.to_string()))?,
            Context::new(bits as usize, 2),
        );
        Ok(Flac {
            sink,
            bits,
            config,
            stream,
            buffer,
            pending: Vec::with_capacity(block * 2),
            block,
            start,
            header_len: header.len(),
        })
    }

    fn write(&mut self, interleaved: &[i32]) -> Result<(), Error> {
        let mut rest = interleaved;
        while !rest.is_empty() {
            let want = self.block * 2 - self.pending.len();
            let (now, later) = rest.split_at(want.min(rest.len()));
            self.pending.extend_from_slice(now);
            rest = later;
            if self.pending.len() == self.block * 2 {
                self.frame()?;
            }
        }
        Ok(())
    }

    /// Encodes the pending samples as one frame.
    fn frame(&mut self) -> Result<(), Error> {
        let encoder = |e: &dyn std::fmt::Display| Error::Encoder(e.to_string());
        self.buffer
            .fill_interleaved(&self.pending)
            .map_err(|e| encoder(&e))?;
        self.pending.clear();
        let number = self.buffer.1.current_frame_number().unwrap_or(0);
        let frame = flacenc::encode_fixed_size_frame(
            &self.config,
            &self.buffer.0,
            number,
            self.stream.stream_info(),
        )
        .map_err(|e| encoder(&e))?;
        self.stream.stream_info_mut().update_frame_info(&frame);
        self.sink.write_all(&bytes(&frame)?)?;
        Ok(())
    }

    fn finish(mut self) -> Result<(), Error> {
        if !self.pending.is_empty() {
            self.frame()?;
        }
        let context = &self.buffer.1;
        let info = self.stream.stream_info_mut();
        info.set_md5_digest(&context.md5_digest());
        info.set_total_samples(context.total_samples());
        let header = bytes(&self.stream)?;
        if header.len() != self.header_len {
            return Err(Error::Encoder("the FLAC header changed its size".into()));
        }
        let end = self.sink.stream_position()?;
        self.sink.seek(SeekFrom::Start(self.start))?;
        self.sink.write_all(&header)?;
        self.sink.seek(SeekFrom::Start(end))?;
        self.sink.flush()?;
        Ok(())
    }
}

/// A FLAC component as bytes.
fn bytes(component: &impl BitRepr) -> Result<Vec<u8>, Error> {
    let mut sink = ByteSink::new();
    component
        .write(&mut sink)
        .map_err(|e| Error::Encoder(format!("FLAC: {e}")))?;
    Ok(sink.into_inner())
}

/// An MP3 stream from LAME.
struct Mp3<W: Write> {
    sink: W,
    encoder: mp3lame_encoder::Encoder,
    out: Vec<u8>,
}

impl<W: Write> Mp3<W> {
    fn new(sink: W, options: &Options) -> Result<Mp3<W>, Error> {
        use mp3lame_encoder::{Bitrate, Builder, Mode, Quality};
        let bitrate = match options.mp3_kbps {
            128 => Bitrate::Kbps128,
            160 => Bitrate::Kbps160,
            192 => Bitrate::Kbps192,
            224 => Bitrate::Kbps224,
            256 => Bitrate::Kbps256,
            320 => Bitrate::Kbps320,
            other => return Err(Error::Unsupported(format!("MP3 at {other} kbit/s"))),
        };
        let fail = |what: &str, e: mp3lame_encoder::BuildError| {
            Error::Encoder(format!("MP3 encoder ({what}): {e:?}"))
        };
        let mut builder =
            Builder::new().ok_or_else(|| Error::Encoder("LAME could not start".into()))?;
        builder
            .set_num_channels(2)
            .map_err(|e| fail("channels", e))?;
        builder
            .set_sample_rate(options.sample_rate)
            .map_err(|e| fail("sample rate", e))?;
        // MP3 has no rate above 48 kHz: LAME resamples to the nearest one it has.
        if options.sample_rate > 48_000 {
            builder
                .set_output_sample_rate(NonZeroU32::new(48_000))
                .map_err(|e| fail("output rate", e))?;
        }
        builder
            .set_brate(bitrate)
            .map_err(|e| fail("bit rate", e))?;
        builder
            .set_mode(Mode::JointStereo)
            .map_err(|e| fail("mode", e))?;
        builder
            .set_quality(Quality::Best)
            .map_err(|e| fail("quality", e))?;
        let encoder = builder.build().map_err(|e| fail("start", e))?;
        Ok(Mp3 {
            sink,
            encoder,
            out: Vec::new(),
        })
    }

    fn write(&mut self, left: &[f32], right: &[f32]) -> Result<(), Error> {
        let fail = |e: mp3lame_encoder::EncodeError| Error::Encoder(format!("MP3 encoder: {e:?}"));
        for (l, r) in left.chunks(4096).zip(right.chunks(4096)) {
            let (l, r): (Vec<f32>, Vec<f32>) = l
                .iter()
                .zip(r)
                .map(|(a, b)| (a.clamp(-1.0, 1.0), b.clamp(-1.0, 1.0)))
                .unzip();
            self.out.clear();
            self.out
                .reserve(mp3lame_encoder::max_required_buffer_size(l.len()));
            self.encoder
                .encode_to_vec(
                    mp3lame_encoder::DualPcm {
                        left: &l[..],
                        right: &r[..],
                    },
                    &mut self.out,
                )
                .map_err(fail)?;
            self.sink.write_all(&self.out)?;
        }
        Ok(())
    }

    fn finish(mut self) -> Result<(), Error> {
        self.out.clear();
        self.out.reserve(7200);
        self.encoder
            .flush_to_vec::<mp3lame_encoder::FlushNoGap>(&mut self.out)
            .map_err(|e| Error::Encoder(format!("MP3 encoder: {e:?}")))?;
        self.sink.write_all(&self.out)?;
        self.sink.flush()?;
        Ok(())
    }
}

#[cfg(test)]
mod tests;
