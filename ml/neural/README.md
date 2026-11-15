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

> **Status 2026-11-15: paused, and this design is not continued.** The waveguide engine is
> Taktloft's guitar sound. If the learned sound is resumed, it takes one of two routes: a
> hybrid that turns the waveguide engine's DI into a real-sounding DI, or a small frame-rate
> iSTFT vocoder (Vocos/HiFTNet type) that runs on a laptop CPU. Not the flow + BigVGAN
> pipeline below, and no new recordings before such a model wins a blind test (plan §12.3).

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

### Blind test (2026-11-15)

One listener (the owner), one 8-bar excerpt per part from the held-out songs, models and
settings as above (flow `flow-v3` at 45 k, guidance 2, temperature 0.5, seed 0; vocoder
`vocoder-src3` for electric and bass, pretrained BigVGAN-v2 for the acoustic). Ratings 0–100
("sounds like a real guitar played by a person"); *taktloft* is the physical model of the
third S4 test (ADR 0005), electric and bass only.

| Excerpt | DI: real / neural / taktloft | Amped: real / neural / taktloft |
|---|---|---|
| riff (palm-muted rhythm) | 100 / 44 / 24 | 100 / 53 / 63 |
| lead | 100 / **64** / 31 | 100 / **74** / 39 |
| rhythm2 | 100 / 39 / 47 | 100 / 32 / 64 |
| bass | 100 / 0 / 39 | 100 / 8 / 42 |
| acoustic | 100 / 9 / – | 100 / 0 / – |
| **Mean, electric (3)** | **100 / 49.0 / 34.0** | **100 / 53.0 / 55.3** |
| **Mean, electric + bass (4)** | **100 / 36.8 / 35.3** | **100 / 41.8 / 52.0** |

The real take was rated 100 and picked as the most real on all ten pages: nothing fooled the
listener. Reading:

- **Electric guitar: on par with the physical model, after one round on 3 h of album data.**
  Ahead as DI (+15), level after the amp (−2.3). The lead line is the best synthetic result of
  any of our tests so far (74 amped); the two rhythm parts are mixed (the riff is ahead as DI,
  behind amped; rhythm2 behind on both).
- **Bass (0.9 h, 70 % from one song) and acoustic (0.6 h) failed** (0–9): too little data,
  as the objective numbers suggested (noisy partials, bass HNR −0.9 dB vs 2.5 real).
- Small sample: one listener, one excerpt per part, no repeated trials. A difference of
  10 points on one excerpt is within what a second listening could move.

### Run time on consumer hardware (2026-11-15)

Measured on this machine, 10 s of audio, PyTorch 2.5.1 eager, fp32, untuned code; CPU runs
with the GPU hidden. *RTF* = compute time / audio time (below 1 is faster than real time).
The CPU is a desktop Ryzen 7 3800X (WSL2); no laptop was measured. A laptop's sustained
speed is usually lower (power limits), so read the 4- and 1-thread columns as the guide.

| Stage | RTX 2070 S | CPU, 6 threads | CPU, 4 threads | CPU, 1 thread |
|---|---|---|---|---|
| Flow model, 32 steps, guidance 2 (as tested) | 0.08 | 0.70 | 0.69 | ≈2.2 (est.) |
| Flow model, 8 steps, guidance 2 | 0.02 | 0.18 | 0.17 | 0.57 |
| Flow model, 8 steps, no guidance | 0.01 | 0.09 | 0.09 | 0.27 |
| Vocoder `vocoder-src3` (122.5 M, BigVGAN-v2) | 0.11 | **3.9** | **4.4** | **11.3** |

Untrained vocoder layouts, timing only (CPU, 4 threads / 1 thread):

| Vocoder layout | Parameters | RTF, 4 threads | RTF, 1 thread |
|---|---|---|---|
| BigVGAN, 512 / 256 / 128 channels | 13.9 / 3.6 / 1.0 M | 2.5–2.9 (all three) | 10.5–11 |
| Vocos-like (ConvNeXt at frame rate + iSTFT, hop 512) 512 dim, 8 blocks | 14.2 M | **0.016** | 0.033 |
| Vocos-like, 256 dim, 8 blocks | 3.9 M | **0.006** | 0.012 |

- **The vocoder is the problem, not the model.** BigVGAN runs at the audio rate (44,100
  steps per second through every layer); on a CPU it is 4–11× slower than real time, and
  shrinking it doesn't help much: in PyTorch on CPU most of the time goes to depthwise
  (anti-aliasing) and transposed convolutions over long, narrow tensors (`torch.profiler`:
  90 % in `conv_transpose1d`; rewriting the anti-aliasing upsampler as a plain convolution
  didn't change the totals much). Frame-rate vocoders with an inverse-FFT head (Vocos,
  iSTFTNet, HiFTNet) avoid this: the same 10 s take 0.06–0.16 s on 4 threads, 150–400×
  faster. The source-filter idea (the tab's pitches as excitation) carries over to them
  (HiFTNet is exactly that).
- **The flow model already runs faster than real time on a CPU** (0.7 as tested), and 8
  steps instead of 32 make it 0.17. Distilling it to 1–2 steps (consistency or rectified-flow
  distillation, as in current TTS) would bring it near 0.03, guidance included.
- **What a laptop would need:** flow model (8 steps or distilled) + an iSTFT vocoder ≈ RTF
  0.05–0.2 on 4 cores: a 4-minute guitar track renders in 12–50 s in the background, once,
  and only the edited bars again after a change. That fits a notation editor (render ahead,
  cache, like freezing a track), not live playing from a MIDI keyboard. For comparison, the
  waveguide engine costs ~0.1 % of a 128-frame block per string, a few thousand times less,
  in real time and with no warm-up.
- Size: 19.6 M parameters for the flow model (≈40 MB in fp16, ≈20 MB int8) plus a 4–14 M
  vocoder: fine for a download, not for the web player.

Measured with throwaway scripts (`Renderer` on `device="cpu"` and `torch.set_num_threads`);
nothing in the repository depends on them.
