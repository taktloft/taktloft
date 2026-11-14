<!--
SPDX-FileCopyrightText: 2026 Andreas Strasser
SPDX-License-Identifier: GPL-3.0-or-later
-->

# Learned DI model: training (first round)

Turns the notes of a tab into the DI signal of an electric guitar or a bass, or into the
microphone signal of a steel-string acoustic guitar, trained on the band's own recordings
(`../dataprep`, `../README.md`). The research behind the design is in
[`knowledge/neural-audio-generation.md`](../../knowledge/neural-audio-generation.md) and
[`knowledge/neural-guitar-synthesis.md`](../../knowledge/neural-guitar-synthesis.md).

## Design

The recipe of current speech synthesis, in two models:

1. **Notes → mel spectrogram: conditional flow matching** (`flow.py`, as in Matcha-TTS and
   F5-TTS). A network learns the velocity field that carries Gaussian noise to the mel
   spectrogram of the real recording, given the notes; generating integrates it in 32 Euler
   steps (sway sampling, classifier-free guidance 2.0, temperature 0.667). It *samples* one
   plausible performance (pick strength, attack, the exact decay) instead of averaging all of
   them, which is the one-to-many problem a regression model or a GAN generator alone has.
   One model for all three instruments; instrument and player are conditioning, so the small
   bass and acoustic sets borrow from the electric one. 19.6 M parameters. Two inputs besides
   the notes, both found necessary on this data:
   - a **harmonic prior**: the partials of every sounding note drawn into the mel bands
     (fading after the written end), so the model learns how loud each partial is, not where
     it lies;
   - the take's **tone profile** (`features.tone`: 16-band long-term spectrum and level), the
     counterpart of a voice prompt in zero-shot TTS. The tab can't say which instrument,
     strings or pickup a song was recorded with, and the album differs by song (the bass of
     one song, 70 % of the bass data, is 8–10 dB brighter above 3 kHz than the rest).
     Generating takes it from a reference recording of the instrument.
2. **Mel → waveform: a source-filter GAN vocoder** (`vocoder.py`, `source.py`, `gan.py`,
   `train_vocoder.py`). Our implementation of BigVGAN, starting from NVIDIA's BigVGAN-v2
   44.1 kHz checkpoint (MIT; trained on speech, environmental sounds and instruments), with
   an excitation added after every upsampling stage (as in SiFi-GAN and HiFTNet): a sine and
   a harmonic-rich wave at the exact pitches the tab plays, tuned like the reference
   recording (`measure.py tuning`: the album's bass is 5–14 cents sharp). The new branches
   start at zero, so training begins from the pretrained vocoder. Without the source, the
   vocoder had to guess partials from a generated mel and made them wobbly and noisy (the
   bass most). Fine-tuned on the band's DI as a GAN: the generator against two judges
   (multi-period and multi-resolution spectrogram discriminators), LSGAN, feature matching
   ×2 and multi-scale log-mel L1 ×15; the discriminators train alone first.

**The input** (`features.py`): for each of 8 string slots (0 = lowest) and each 11.6 ms
frame, what the string does: note held or ringing past its written end, time since the
onset (log) with a narrow bump at the exact onset, sounding pitch over time (bends, slides,
vibrato and harmonics applied), fret, open string, note length, and the techniques (palm
mute, dead, ghost, harmonic, let ring, legato, tapped, vibrato, slide, bend, accent,
staccato, grace, chord size, dynamic). Training uses the onsets found in the recording; from
a tab, the written onsets get a player's timing spread (7 ms electric, 10 ms bass, 12 ms
acoustic: the robust spread of performed minus written onsets in the data).

**Level:** everything stays at the recordings' level (the mel is not normalised per file),
so the output drives an amp like the real DI does.

**Player names** never appear in the code: the model's `config.json` (private, next to the
weights) lists the players its embeddings belong to.

## Running it

Needs Python 3.11 with torch (CUDA), numpy, scipy, soundfile, librosa; the dataset from
`../dataprep`; the BigVGAN-v2 checkpoint (`config.json`, `bigvgan_generator.pt` from
`nvidia/bigvgan_v2_44khz_128band_512x`) in a folder. Models and outputs go to
`$TAKTLOFT_TRAINING/models` (private, like the data).

```sh
python3 measure.py tuning                                               # → MODELS/tuning.json
python3 train_flow.py --out MODELS/flow-v3 --steps 60000 --amp          # ~0.1 s/step on an RTX 2070 S
python3 train_vocoder.py --init MODELS/bigvgan_v2_44khz_128band_512x --source \
    --out MODELS/vocoder-src --batch 2 --seg 8192 --freeze 1 --steps 5000   # ~0.5 s/step
python3 evaluate.py MODELS/flow-v3 --cfg 2 3 --temperature 0.667 1     # against held-out songs
```

Both resume from `state.pt` in their output folder. `train_flow.py` writes mel samples of
held-out songs (`samples/*.png`, real above, generated below) every 2,500 steps.
`render.py` has `Renderer(flow_dir, vocoder_dir).render(notes, seconds, instrument,
performer)`.

## Blind listening test

`listening.py` prepares a test like the physical model's (ADR 0005), but against the real
recordings. Excerpts are 8 bars from the held-out songs, where all 8 bars of the take passed
verification. The tone profile and tuning come from the same take's other verified passages,
never from the excerpt's bars. Sources: the real DI, the learned model from the tab alone, and Taktloft's
physical model (`tonecheck render`, electric and bass). Each is tested as DI and through an
amp and cabinet chosen for the part, after matching every DI to the real one's loudness.

```sh
python3 listening.py pick   OUT --spec riff:electric:player1-rhythm --spec bass:bass ... --seed 1
python3 listening.py render OUT --flow MODELS/flow-v3 --vocoder MODELS/vocoder-src
python3 listening.py build  OUT --chains chains.json   # {"riff": {"amp": "...nam", "ir": "...wav"}, "bass": {"ir": "..."}}
```

`OUT/test-di/abtest.html` and `OUT/test-amp/abtest.html` are the two tests (open, choose all
the `.wav` files of that folder). Everything in `OUT` is private.

## Results of the first round (2026-11-14)

Objective, on the held-out songs (`evaluate.py`, `hnr_check.py`); the listening test decides.

| Step | What changed | Envelope r (el./bass/ac.) | Bass top band | Bass HNR |
|---|---|---|---|---|
| v1, 15 k | flow model on note features | 0.49 / 0.38 / 0.44 | +12 dB | |
| v3, 20 k | + harmonic prior, tone profile, dropout | 0.58 / 0.51 / 0.52 | +4 dB | |
| v3, 30 k, T 0.5 | sampling temperature 0.5 | 0.63 / 0.58 / 0.53 | +3.5 dB | −4.5 dB (BigVGAN) |
| + source-filter vocoder | the tab's pitches as excitation | | | −0.9 dB (real: 2.5) |

*Envelope r*: correlation of the frame level of generated and real audio given the
recording's timing (1 = same envelope); *top band*: level above 3 kHz against the real one;
*HNR*: energy at the tab's partials against energy between them (40 Hz–3 kHz).

What didn't work or wasn't needed: plain GAN fine-tuning of BigVGAN-v2 on 4.5 h (copy
synthesis ~10 % worse); fp16 for the vocoder (no faster on this card); freezing the
vocoder's first stage (no memory saved). The flow model overfits after ~25 k steps
(validation loss flat while training loss falls); more data or augmentation is the next lever.

The listening test (`listening.py`) and its results: see the vault note and plan §12.3 once
it has been run.
