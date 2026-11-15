---
updated: 2026-11-15
area: sounds
---

# Neural audio generation: TTS architectures, GAN vocoders, flow matching

**Summary:** Speech synthesis in 2025–2026 splits the work in two. A generative "acoustic"
model (flow matching: E2/F5-TTS, Matcha-TTS, CosyVoice's flow decoder; or codec language
models: VALL-E, MaskGCT) turns text into a mel spectrogram or codec latents and handles the
one-to-many problem (many valid ways to say, or play, the same thing). A GAN vocoder
(HiFi-GAN, BigVGAN, Vocos, HiFTNet) then makes the waveform, judged by discriminators. GANs
are therefore no longer the main generator, but still the standard last stage; flow-matching
vocoders exist and are usually GAN fine-tuned (PeriodWave-Turbo, Flow2GAN). For pitch-exact
signals, source-filter GANs (an explicit sine source at the known F0: SiFi-GAN, HiFTNet) help.
NVIDIA's BigVGAN-v2 has MIT-licensed 44.1 kHz checkpoints trained on speech, environmental
sound and instruments.

**Used by:** `ml/neural/` on branch `neural-sound` (the first learned DI model, 2026-11-14:
flow matching notes → mel, BigVGAN-v2 fine-tuned as the vocoder)

**Related:** [neural-guitar-synthesis](neural-guitar-synthesis.md) (guitar-specific papers and
our data), [nam-inference](nam-inference.md) (the amp after the DI),
[sound-content-licences](sound-content-licences.md) (model licences)

## Findings

### Where the field is (TTS)

- Recent TTS has moved to codec language models, flow matching and hybrids; E2 TTS (flow
  matching + vocoder, no duration model or aligner) is the template of F5-TTS; Voxtral TTS
  pairs autoregressive semantic tokens with flow-matching acoustics. **reported**:
  [awesome-text-to-speech list](https://github.com/ai4s-research/awesome-text-to-speech),
  checked 2026-11-14
- F5-TTS (flow matching, Diffusion Transformer) uses Vocos as its vocoder (default checkpoint
  charactr/vocos-mel-24khz). **reported**: [F5-TTS repository](https://github.com/SWivid/F5-TTS)
  README via search summary, checked 2026-11-14
- CosyVoice: a conditional flow-matching model turns speech tokens into mel spectrograms,
  then a HiFi-GAN makes the waveform. **reported**:
  [SpeechLM survey, arXiv 2410.03751v4](https://arxiv.org/html/2410.03751v4), checked
  2026-11-14 (whether CosyVoice's vocoder is HiFTNet was not confirmed)
- Matcha-TTS: conditional flow matching with a 1-D U-Net decoder (Snake-beta activations),
  about 18 M parameters (18× smaller than VoiceBox's 330 M), trained on LJ Speech, waveform by
  a pretrained HiFi-GAN; 10 ODE steps by default. **reported**:
  [arXiv 2309.03199](https://arxiv.org/pdf/2309.03199) via search summary, checked 2026-11-14
- FastSpeech 2's variance adaptor: pitch, energy and duration are given from the recording
  during training and predicted at inference, to ease the one-to-many mapping.
  **reported**: [arXiv 2006.04558](https://arxiv.org/pdf/2006.04558) via search summary,
  checked 2026-11-14
- VITS (VAE + normalizing flow + GAN, end to end) reached MOS 4.43 on LJ Speech (about 24 h);
  no published result on a few hours of data was found. **reported**:
  [arXiv 2106.06103](https://arxiv.org/pdf/2106.06103) via search summary, checked 2026-11-14

### GAN vocoders

- **BigVGAN** (arXiv 2206.04658): HiFi-GAN generator with AMP blocks: Snake activations
  x + 1/α·sin²(αx) (α per channel) run at twice the rate between Kaiser-windowed sinc filters
  (anti-aliasing). Multi-period discriminator (periods 2, 3, 5, 7, 11) plus a multi-resolution
  spectrogram discriminator (replacing HiFi-GAN's MSD improved quality). LSGAN + feature
  matching + mel L1 with HiFi-GAN's weights. Batch 32, segment 8,192, lr 1e-4 (2e-4 collapsed
  the 112 M model), 1 M steps on 8 V100. Spectral norm and data augmentation made it worse;
  global gradient clipping fixed early collapse. On MUSDB18-HQ music, SMOS 4.26 vs HiFi-GAN
  4.08 (ground truth 4.57). **verified**: [ar5iv 2206.04658](https://ar5iv.labs.arxiv.org/html/2206.04658)
  (sections 3–4.6 read; appendix values reported only), checked 2026-11-14
- **BigVGAN-v2** (July 2024; checkpoints at 5 M steps from September 2024): trained on
  "diverse audio types, including speech in multiple languages, environmental sounds, and
  instruments", with a multi-scale sub-band CQT discriminator and a multi-scale mel loss.
  Code MIT ("Copyright (c) 2024 NVIDIA CORPORATION"); the model card lists the weights as MIT.
  **verified**: [GitHub NVIDIA/BigVGAN](https://github.com/NVIDIA/BigVGAN) and
  [model card](https://huggingface.co/nvidia/bigvgan_v2_44khz_128band_512x), checked 2026-11-14
- bigvgan_v2_44khz_128band_512x: 44.1 kHz, n_fft 2048, hop 512, 128 mel bands 0–22.05 kHz,
  upsampling [8,4,2,2,2,2] from 1536 channels, SnakeBeta with log-scale parameters, no tanh
  (output clamped to ±1), 122 M parameters. Mel: reflect padding of (n_fft − hop)/2, no
  centring, magnitude STFT, Slaney mel, natural log clamped at 1e-5. Their training normalizes
  each file to peak 0.95. Training config: AdamW lr 1e-4, β (0.8, 0.99), mel loss ×15,
  gradient clip 500, segment 65,536, batch 4 per GPU. **verified**:
  [config](https://raw.githubusercontent.com/NVIDIA/BigVGAN/main/configs/bigvgan_v2_44khz_128band_512x.json),
  [meldataset.py](https://raw.githubusercontent.com/NVIDIA/BigVGAN/main/meldataset.py), checked 2026-11-14
- **DAC** (Descript Audio Codec, arXiv 2306.06546 v2): Snake activations (the largest single
  gain in its ablation), MPD + a complex multi-scale STFT discriminator (windows 2048/1024/512,
  5 sub-bands), multi-scale log10 mel L1 (windows 32…2048, 5…320 mel bins; the small hops help
  music's fast transients), weights mel 15, feature matching 2, adversarial 1, hinge loss,
  AdamW lr 1e-4 β (0.8, 0.9). Without adversarial losses: "buzzing". **verified**:
  [arXiv HTML](https://arxiv.org/html/2306.06546), checked 2026-11-14
- **Vocos** (arXiv 2306.00814 v3): ConvNeXt blocks at the frame rate and an iSTFT head (no
  learned upsampling); MPD + MRD, hinge loss; about 13× faster than HiFi-GAN and 70× faster
  than BigVGAN on GPU; on MUSDB18 (trained on speech only) VISQOL 4.55 vs BigVGAN 4.54.
  **verified**: [arXiv HTML v3](https://arxiv.org/html/2306.00814v3), checked 2026-11-14
- **Source-filter HiFi-GAN** (SiFi-GAN, arXiv 2210.15533 v3): a sine at the given F0 goes
  through a source network (downsampling CNNs and residual blocks) into HiFi-GAN's upsampling
  stages; LSGAN, mel ×45, a source regularization loss instead of feature matching; 4.35 h of
  singing from one singer (100/5/5 songs), 400 k steps, batch 16 × 8,400 samples. MOS 3.90
  vs HiFi-GAN+sine 3.86 (ground truth 3.99) on copy synthesis, and clearly better under F0
  changes. Feeding the sine directly (without the source network) was worse. **verified**:
  [arXiv HTML](https://arxiv.org/html/2210.15533), checked 2026-11-14
- **HiFTNet**: iSTFTNet with a harmonic-plus-noise source from F0; comparable to BigVGAN at a
  quarter of the time and a sixth of the parameters; "F0 estimation accuracy is essential".
  **reported**: [GitHub yl4579/HiFTNet](https://github.com/yl4579/HiFTNet),
  [arXiv 2309.09493](https://arxiv.org/abs/2309.09493), search summaries, checked 2026-11-14
- **MS-SB-CQT discriminator** (arXiv 2311.14957): a constant-Q discriminator with octave
  sub-bands; added to the STFT discriminators it raised HiFi-GAN's singing MOS from 3.27 to
  3.87 (seen singers). BigVGAN-v2 uses it. **reported**: [abstract](https://arxiv.org/abs/2311.14957),
  checked 2026-11-14

### Flow-matching vocoders and hybrids

- PeriodWave (ICLR 2025) is a flow-matching vocoder; PeriodWave-Turbo adds GAN fine-tuning;
  WaveFM says plain flow matching gives subpar vocoder quality without its fixes; Flow2GAN
  (arXiv 2512.23278) trains flow matching then GAN fine-tunes for one-step generation. In
  Flow2GAN's own benchmark (H20 GPU), real-time factors: Vocos ~6,400×, Flow2GAN ~850×,
  BigVGAN ~70×. **reported**: search summaries of
  [PeriodWave](https://arxiv.org/html/2408.07547v1) and [Flow2GAN](https://arxiv.org/pdf/2512.23278),
  checked 2026-11-14

### Training recipes for small data

- RAVE trains in two stages: reconstruction (multi-scale spectral loss) until it converges,
  then the encoder is frozen and the decoder fine-tuned adversarially (hinge + spectral +
  feature matching); 30 h of strings, 3 M steps, ~6 days on a TITAN V, batch 8. **verified**:
  [arXiv 2111.05011 v2](https://arxiv.org/html/2111.05011v2) (sections 3–4), checked 2026-11-14
- The DDSP review (arXiv 2308.15422): adversarial training improves naturalness and fine
  temporal structure, especially with multi-resolution discriminators, at the cost of a more
  complex setup; DDSP reproduced some monophonic instruments from 13 minutes of data; GAN
  audio has known pitch-coherence problems. **verified** (sections 4.1–4.2) /
  **reported** (section 6.3): [arXiv HTML](https://arxiv.org/html/2308.15422), checked 2026-11-14
- Spectrogram Diffusion (Hawthorne et al., arXiv 2206.05408 v3): MIDI events → T5 encoder →
  diffusion over 5.12 s of 128-bin mel at 16 kHz, previous segment as context (without it,
  boundary artifacts); a MelGAN-style inverter trained on 16 k hours; on GuitarSet it "adds
  fret and picking noises". **verified**: [arXiv HTML v3](https://arxiv.org/html/2206.05408v3)
  (first two thirds read), checked 2026-11-14

### Our own measurements (2026-11-14, RTX 2070 Super 8 GB)

- BigVGAN-v2 44 kHz copy synthesis of the band's held-out DI (electric, bass, acoustic):
  spectrogram and long-term spectrum match closely; level ~0.5–1 dB low; multi-scale log10
  mel L1 (windows 256/1024/4096) 0.09–0.19. Fine-tuning it with its discriminators needs one
  0.37 s crop per step to fit in 8 GB (~0.2–0.5 s per step). **verified**: own measurement
- A flow-matching model of 18.5 M parameters (ConvNeXt, 4 s crops, batch 16) trains at
  0.10 s per step with fp16 autocast, 0.15 s in fp32. **verified**: own measurement
- On the band's data the plain model (v1) overfits from about 15 k steps (validation flow
  loss flat at 0.223 while training loss falls) and smears the bass. The cause of the bass's
  noisy top end was the data, not the model: 70 % of the bass audio comes from one song whose
  DI is 8–10 dB brighter above 3 kHz than the others. Adding (a) a harmonic prior (the tab's
  partials drawn into the mel bands), (b) the take's tone profile (16-band long-term spectrum
  + level, like a voice prompt) and (c) dropout 0.05 (v3): validation loss 0.214 at 20 k and
  still falling; against the real held-out recordings, frame-level envelope correlation
  0.49/0.38/0.44 → 0.58/0.51/0.52 (electric/bass/acoustic), bass top band +12 → +4 dB.
  Sampling: classifier-free guidance 2 with temperature 0.667 (Matcha's default) scored best
  of {2, 3} × {0.667, 1.0}; a later sweep put 0.5 slightly ahead (envelope r 0.63/0.58/0.53,
  level within ±1.5 dB); 0.3 gives the cleanest partials but drifts brighter.
  **verified**: own measurement (`ml/neural/evaluate.py`)
- Vocoding *generated* mels with BigVGAN-v2 leaves noise between the partials, the bass
  worst: its partials (41–55 Hz apart for the low notes) are barely resolved by 128 mel bands
  (~31 Hz wide below 1 kHz), and generated mels blur them. Harmonics-to-noise ratio
  (partials of the tab's notes vs the rest, 40 Hz–3 kHz), held-out passages: real
  8.7/2.5/−1.7 dB (electric/bass/acoustic), BigVGAN copy synthesis of the real mel
  6.7/0.6/−1.7, generated mel → BigVGAN 7.3/**−4.5**/1.5. A source-filter version (sine and
  partials at the tab's pitches added after every upsampling stage through zero-initialised
  branches, mel blurred below ~1.2 kHz in training and use, trained on noisy mels) gives
  7.4/**−0.9**/2.6: the bass 3.6 dB closer to the recording. Its copy synthesis from a clean
  real mel is worse than the pretrained model's (multi-scale mel distance 1.40/1.15/1.52 vs
  1.08/0.91/1.19 after 5.5 k steps), from a degraded mel better (1.49/1.20/1.64 vs
  1.65/1.25/1.89). Plain GAN fine-tuning of BigVGAN-v2 on 4.5 h with a fresh discriminator
  made copy synthesis ~10 % worse in 2 k steps. **verified**: own measurement
  (`ml/neural/hnr_check.py`, `train_vocoder.py`)
- The recordings' tuning against A440 (partials of isolated held notes): electric median
  +2.3 cents, acoustic +4.7, bass +10.3 (5–14 per song): the source must be tuned per take.
  **verified**: own measurement (`ml/neural/measure.py`)
- Fine-tuning the 122 M BigVGAN on an 8 GB card: one 0.37 s crop (or two of 0.19 s) per
  step, ~0.5–0.9 s per step; fp16 autocast saves memory but not time; freezing the first
  upsampling stage (93 M of the 122 M parameters) doesn't save memory either: the
  high-rate activations dominate. **verified**: own measurement

### Run time on CPU (consumer hardware)

- Vocos paper, Table 6 (AMD EPYC 7542 CPU / A100, PyTorch, no hardware-specific
  optimisation), times faster than real time on CPU: HiFi-GAN 5.84, BigVGAN 0.40 (slower than
  real time), iSTFTNet 14.44, Vocos 169.63 (GPU: 495.54 / 98.61 / 1,045.94 / 6,696.52). The
  "13× HiFi-GAN, 70× BigVGAN" headline is the GPU figure; on CPU the gap is about 29× and
  420×, credited to the iSTFT head instead of transposed convolutions. **reported**: search
  summary of [arXiv 2306.00814](https://arxiv.org/pdf/2306.00814), checked 2026-11-15
- On one Xeon Gold 6230 core: HiFi-GAN RTF 0.153, Vocos 0.040. **reported**: search summary
  of the QHARMA-GAN paper, [arXiv 2507.01611](https://arxiv.org/pdf/2507.01611), checked
  2026-11-15
- BigVGAN-base (14 M) is 70× faster than real time on GPU, slower than HiFi-GAN.
  **reported**: search summary of [arXiv 2206.04658](https://arxiv.org/pdf/2206.04658),
  checked 2026-11-15
- DDSP-VST (Magenta) runs as a real-time plugin on CPU by reducing the input to pitch and
  loudness and avoiding non-causal convolutions; no latency figure found. Many neural
  synthesisers with millions of parameters are not real-time on a CPU (lightweight
  waveshaping synthesis paper, arXiv 2107.05050). **reported**: search summaries of the
  [Magenta blog](https://magenta.tensorflow.org/ddsp-vst-blog) and
  [arXiv 2107.05050](https://arxiv.org/pdf/2107.05050v1), checked 2026-11-15
- Our models on a Ryzen 7 3800X (WSL2, PyTorch 2.5.1 eager, fp32, 10 s of audio; RTF =
  compute / audio time): flow model (19.6 M) with 32 steps and guidance 2 (as in the blind
  test) RTF 0.70 on 6 or 4 threads, 0.08 on the RTX 2070 S; 8 steps 0.17 (1 thread 0.57); 8
  steps without guidance 0.09. Source-filter BigVGAN (122.5 M) 3.9 (6 threads), 4.4 (4),
  11.3 (1), 0.11 on the GPU. **verified**: own measurement
- Untrained layouts, timing only (CPU, 4 threads / 1 thread): BigVGAN with 512, 256 or 128
  initial channels (13.9 / 3.6 / 1.0 M) all RTF 2.5–2.9 / 10.5–11: width barely matters;
  `torch.profiler` puts ~90 % in `conv_transpose1d` (depthwise, at the audio rate), and an
  equivalent zero-insertion + convolution upsampler (max difference 5e-7) didn't change the
  totals. A Vocos-like model (ConvNeXt at the frame rate, iSTFT n_fft 2048 hop 512): 512 dim
  × 8 blocks (14.2 M) RTF 0.016 / 0.033, 256 dim (3.9 M) 0.006 / 0.012. **verified**: own
  measurement (scratch scripts, 2026-11-15)

### Blind test of the first round (2026-11-15)

- One listener, one 8-bar excerpt per part from held-out songs; the real take was rated 100
  and chosen on every page. Electric (3 excerpts) mean DI neural 49.0 vs waveguide 34.0,
  amped 53.0 vs 55.3; lead 64 DI / 74 amped; bass 0 / 8 (waveguide 39 / 42); acoustic 9 / 0.
  Details in `ml/neural/README.md` on branch `neural-sound`. **verified**: own measurement

## Dead ends

- Running NVIDIA's downloaded BigVGAN code was refused by the session's safety check (code
  from the internet is untrusted); our own implementation (`ml/neural/vocoder.py`) loads the
  published weights with `torch.load(weights_only=True)` and gives the same architecture
  (2026-11-14).
- The DDSP review's full text past ~40k characters, RAVE's discriminator scales and Vocos's
  loss weights were not readable through the fetch tool (2026-11-14).

## Open questions

- Does GAN fine-tuning on our DI audibly improve on the pretrained BigVGAN-v2? The blind test
  didn't compare the two (both vocoders were used for different instruments).
- How does a source-filter iSTFT vocoder (HiFTNet layout) trained on our DI sound against the
  BigVGAN one, and what is its CPU cost once trained (only untrained layouts were timed)?
- Is a source-filter vocoder (sine at the tab's pitch) needed for in-tune low bass notes, or
  is BigVGAN from mel enough? Check the tuning of rendered bass notes.

## Changelog

- 2026-11-14: created for the first training round of the learned DI model (the owner asked
  whether GANs are still state of the art in speech synthesis).
- 2026-11-15: CPU run time (published vocoder speeds, own measurements of our models and of
  small vocoder layouts) and the first round's blind test result.
