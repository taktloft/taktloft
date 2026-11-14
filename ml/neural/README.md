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
   steps (sway sampling, classifier-free guidance 2.0). It *samples* one plausible
   performance (pick strength, attack, the exact decay) instead of averaging all of them,
   which is the one-to-many problem a regression model or a GAN generator alone has.
   One model for all three instruments; instrument and player are conditioning, so the small
   bass and acoustic sets borrow from the electric one. 18.5 M parameters.
2. **Mel → waveform: a GAN vocoder** (`vocoder.py`, `gan.py`, `train_vocoder.py`). Our
   implementation of BigVGAN, starting from NVIDIA's BigVGAN-v2 44.1 kHz checkpoint (MIT;
   trained on speech, environmental sounds and instruments), fine-tuned on the band's DI as a
   GAN: the generator against two judges (multi-period and multi-resolution spectrogram
   discriminators), LSGAN, feature matching ×2 and multi-scale log-mel L1 ×15.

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

## Running it

Needs Python 3.11 with torch (CUDA), numpy, scipy, soundfile, librosa; the dataset from
`../dataprep`; the BigVGAN-v2 checkpoint (`config.json`, `bigvgan_generator.pt` from
`nvidia/bigvgan_v2_44khz_128band_512x`) in a folder. Models and outputs go to
`$TAKTLOFT_TRAINING/models` (private, like the data).

```sh
python3 train_flow.py --out MODELS/flow-v1 --steps 60000 --amp       # ~1.7 h on an RTX 2070 S
python3 train_vocoder.py --init MODELS/bigvgan_v2_44khz_128band_512x \
    --out MODELS/vocoder-ft --batch 1 --seg 16384 --steps 16000         # ~2 h; resumes
```

Both resume from `state.pt` in their output folder. `train_flow.py` writes mel samples of
held-out songs (`samples/*.png`, real above, generated below) every 2,500 steps.
`render.py` has `Renderer(flow_dir, vocoder_dir).render(notes, seconds, instrument,
performer)`.

## Blind listening test

`listening.py` prepares a test like the physical model's (ADR 0005), but against the real
recordings. Excerpts are 8 bars from the held-out songs, where all 8 bars of the take passed
verification. Sources: the real DI, the learned model from the tab alone, and Taktloft's
physical model (`tonecheck render`, electric and bass). Each is tested as DI and through an
amp and cabinet chosen for the part, after matching every DI to the real one's loudness.

```sh
python3 listening.py pick   OUT --spec riff:electric:player1-rhythm --spec bass:bass ... --seed 1
python3 listening.py render OUT --flow MODELS/flow-v1 --vocoder MODELS/vocoder-ft
python3 listening.py build  OUT --chains chains.json   # {"riff": {"amp": "...nam", "ir": "...wav"}, "bass": {"ir": "..."}}
```

`OUT/test-di/abtest.html` and `OUT/test-amp/abtest.html` are the two tests (open, choose all
the `.wav` files of that folder). Everything in `OUT` is private.

## Results

See the end of this file once the first test has been run.
