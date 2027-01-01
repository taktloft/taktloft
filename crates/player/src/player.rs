// SPDX-FileCopyrightText: 2026 Andreas Strasser
// SPDX-License-Identifier: GPL-3.0-or-later

//! [`Player`]: plays scores on one output device.

use std::sync::Arc;
use std::time::Instant;

use audio::{Engine, Graph, Insert, Mixer, NewInstrument, Output, OutputRequest};
use model::Score;
use synth::SoundFont;

use crate::output::OutputState;
use crate::plan::{
    Origin, Plan, Recued, build_track, mixer_for, preset_switches, swappable, tracks,
};
use crate::sounds::{Available, resolve};
use crate::timeline::Timeline;
use crate::{
    AmpSettings, AudioStats, Error, FALLBACK_RATE, Inserts, MASTER, Meters, MixState, PlayFrom,
    PlayTimes, Settings, Sound, SoundChoice, Status, initial_mix,
};

/// Plays scores on one output device.
pub struct Player {
    pub(crate) font: Arc<SoundFont>,
    /// The drum kit drum tracks play on, once it has loaded.
    pub(crate) kit: Option<Arc<sampler::Kit>>,
    pub(crate) request: OutputRequest,
    /// The output that opened last (`output.rs`).
    pub(crate) output: Option<OutputState>,
    pub(crate) engine: Option<Engine>,
    pub(crate) routes: audio::Routing,
    pub(crate) drums: Vec<crate::mix::DrumFader>,
    /// The test sound's engine, until the song's opens again.
    pub(crate) test: Option<Engine>,
    pub(crate) sample_rate: f64,
    /// What plays each graph track, to know when the graph must be rebuilt.
    pub(crate) instruments: Vec<Sound>,
    /// The latency of each instrument in frames (the amps'), to compensate in the sequences.
    latencies: Vec<usize>,
    pub(crate) timeline: Option<Timeline>,
    /// The mixer of the song being played; kept across plays and graph rebuilds.
    pub(crate) mix: MixState,
    /// The running graph's controls (its channels: one per score track, then the metronome).
    mixer: Option<Arc<Mixer>>,
    /// The plugin inserts of the song; kept across plays and graph rebuilds.
    pub(crate) inserts: Inserts,
    /// How the music playing now was started, to cue it again after an edit.
    pub(crate) active: Option<(PlayFrom, Settings)>,
    /// A timeline cued ([`Player::recue`]) that takes over when the engine's position reaches
    /// its frame.
    pub(crate) next: Option<(Timeline, u64)>,
    /// The score that plays, while the speed trainer needs it for its next step.
    pub(crate) song: Option<Score>,
    /// Seconds the last re-cue took to compile, to schedule the next one far enough ahead.
    pub(crate) recue_cost: f64,
    /// Where the time of the last play went.
    pub(crate) times: PlayTimes,
    /// While an audition starts: the track heard whatever the mixer says (`audition.rs`).
    pub(crate) heard: Option<usize>,
    /// How many auditions started.
    pub(crate) auditions: u64,
}

impl Player {
    /// A player that opens the device on the first play.
    pub fn new(font: Arc<SoundFont>, request: OutputRequest) -> Player {
        Player {
            font,
            kit: None,
            request,
            output: None,
            engine: None,
            test: None,
            routes: Default::default(),
            drums: vec![],
            sample_rate: 48_000.0,
            instruments: Vec::new(),
            latencies: Vec::new(),
            timeline: None,
            mix: MixState::default(),
            mixer: None,
            inserts: Inserts::new(),
            active: None,
            next: None,
            song: None,
            recue_cost: 0.0,
            times: PlayTimes::default(),
            heard: None,
            auditions: 0,
        }
    }

    /// When the first block after the last play is heard (see [`Engine::first_sound`]), and
    /// the driver's output latency in seconds (0 if it doesn't report one). `None` until the
    /// audio thread has played that block.
    pub fn first_sound(&self) -> Option<(Instant, f64)> {
        let engine = self.engine.as_ref()?;
        Some((engine.first_sound()?, engine.output_latency()))
    }

    /// Where the time of the last play went (see [`PlayTimes`]).
    pub fn play_times(&self) -> PlayTimes {
        self.times
    }

    /// What the running graph's tracks play on, as text for reports: e.g. `16 guitar engine
    /// (8 high-gain, 4 crunch, 4 clean DI), 2 SoundFont`; a guitar is named by the first amp
    /// insert of its chain. The metronome isn't counted.
    pub fn instruments_summary(&self) -> String {
        let mut amps: Vec<(String, usize)> = Vec::new();
        let (mut guitars, mut soundfont, mut kits, mut plugins) = (0, 0, 0, 0);
        for (track, sound) in self.instruments.iter().enumerate() {
            match sound {
                Sound::Guitar(_) => {
                    guitars += 1;
                    let preset = self.inserts.amps(track).first().map(|(_, s)| s.preset);
                    let name = preset.map_or_else(
                        || "clean DI".to_string(),
                        |p| match p {
                            amp::Preset::Clean => "clean amp".to_string(),
                            amp::Preset::Crunch => "crunch".to_string(),
                            amp::Preset::HighGain => "high-gain".to_string(),
                            amp::Preset::Bass => "bass amp".to_string(),
                        },
                    );
                    match amps.iter_mut().find(|(n, _)| *n == name) {
                        Some((_, count)) => *count += 1,
                        None => amps.push((name, 1)),
                    }
                }
                Sound::SoundFont { .. } => soundfont += 1,
                Sound::Kit => kits += 1,
                Sound::Plugin { .. } => plugins += 1,
            }
        }
        let amps: Vec<String> = amps.iter().map(|(n, c)| format!("{c} {n}")).collect();
        let mut text = format!(
            "{guitars} guitar engine ({}), {soundfont} SoundFont",
            amps.join(", ")
        );
        if kits > 0 {
            text.push_str(&format!(", {kits} drum kit"));
        }
        if plugins > 0 {
            text.push_str(&format!(", {plugins} instrument plugin"));
        }
        text
    }

    /// Hands the player the drum kit (or none) that drum tracks play on. The next play uses
    /// it; a graph that is running with another kit is stopped.
    pub fn set_kit(&mut self, kit: Option<Arc<sampler::Kit>>) {
        let same = match (&self.kit, &kit) {
            (Some(a), Some(b)) => Arc::ptr_eq(a, b),
            (None, None) => true,
            _ => false,
        };
        if !same {
            self.release_engine();
            self.kit = kit;
        }
    }

    /// What the plans choose from now: the kit's keys and the tracks with an instrument plugin.
    pub(crate) fn available(&self) -> Available {
        Available {
            kit_keys: self.kit.as_ref().map(|kit| kit.keys()),
            plugin_tracks: self.inserts.instrument_tracks(),
        }
    }

    /// How the music playing now was started: where and with which settings (without the
    /// mixer).
    pub fn active(&self) -> Option<&(PlayFrom, Settings)> {
        self.active.as_ref()
    }

    /// The audio callback's counters so far, the sample rate and the errors the driver
    /// reported; `None` while no device is open. Subtract an earlier snapshot
    /// ([`StatsSnapshot::since`]) for an interval.
    pub fn audio_stats(&self) -> Option<AudioStats> {
        let engine = self.engine.as_ref()?;
        Some(AudioStats {
            snapshot: engine.stats().snapshot(),
            sample_rate: engine.sample_rate(),
            errors: engine.reported_errors(),
        })
    }

    /// The song's plugin inserts.
    pub fn inserts(&self) -> &Inserts {
        &self.inserts
    }

    pub(crate) fn inserts_mut(&mut self) -> &mut Inserts {
        &mut self.inserts
    }

    /// Takes in the inserts the audio thread has handed back (removed ones, whose plugins
    /// are shut down here).
    pub(crate) fn reclaim(&mut self) {
        if let Some(engine) = &mut self.engine {
            for insert in engine.take_removed() {
                self.inserts.returned(insert);
            }
        }
    }

    /// The sample rate plugins have to be activated for: the running engine's, else what the
    /// device offers.
    /// The sample rate plugins are loaded at: the device's. Without a device (unplugged, or a
    /// machine without sound), 48 kHz, so that inserts can still be set up; they are loaded
    /// again at the device's rate when music plays.
    pub(crate) fn plugin_rate(&mut self) -> Result<u32, Error> {
        if self.engine.is_some() {
            return Ok(self.sample_rate as u32);
        }
        Ok(self.output_rate().unwrap_or(FALLBACK_RATE))
    }

    /// Puts plugin `info` at `index` of the chain of `track` (0-based, or [`audio::MASTER`]),
    /// one of `tracks` tracks. While the music plays it is heard at once, without the audio
    /// thread allocating. Returns the insert's id. Loading takes as long as the plugin needs
    /// (hundreds of milliseconds).
    pub fn add_insert(
        &mut self,
        tracks: usize,
        track: usize,
        index: usize,
        info: &plugins::PluginInfo,
    ) -> Result<u64, Error> {
        self.add_insert_as(tracks, track, index, info, 0)
    }

    /// [`Player::add_insert`] with the `id` the song knows the insert by (0: a new one).
    pub(crate) fn add_insert_as(
        &mut self,
        tracks: usize,
        track: usize,
        index: usize,
        info: &plugins::PluginInfo,
        id: u64,
    ) -> Result<u64, Error> {
        if track != MASTER && !audio::is_bus(track) && track >= tracks {
            return Err(Error::Plugin(format!("the song has no track {track}")));
        }
        self.reclaim();
        let rate = self.plugin_rate()?;
        if self.engine.is_none() && self.inserts.rate().is_some_and(|r| r != rate) {
            self.inserts.reload(rate);
        }
        let insert = self
            .inserts
            .load(track, index, info, rate, id)
            .map_err(Error::Plugin)?;
        self.place(track, index, insert)
    }

    /// Puts the built-in amp with `settings` at `index` of the chain of `track` (as
    /// [`Player::add_insert`]). Returns the insert's id.
    pub fn add_amp(
        &mut self,
        tracks: usize,
        track: usize,
        index: usize,
        settings: AmpSettings,
    ) -> Result<u64, Error> {
        self.add_amp_as(tracks, track, index, settings, 0)
    }

    /// [`Player::add_amp`] with the `id` the song knows the insert by (0: a new one).
    pub(crate) fn add_amp_as(
        &mut self,
        tracks: usize,
        track: usize,
        index: usize,
        settings: AmpSettings,
        id: u64,
    ) -> Result<u64, Error> {
        if track != MASTER && !audio::is_bus(track) && track >= tracks {
            return Err(Error::Plugin(format!("the song has no track {track}")));
        }
        self.reclaim();
        let rate = self.plugin_rate()?;
        if self.engine.is_none() && self.inserts.rate().is_some_and(|r| r != rate) {
            self.inserts.reload(rate);
        }
        let insert = self
            .inserts
            .load_amp(track, index, settings, rate, id)
            .map_err(Error::Plugin)?;
        self.place(track, index, insert)
    }

    /// Gives the built-in amp `id` new settings: heard at once while the music plays,
    /// smoothed, without rebuilding anything.
    pub fn set_amp(&mut self, id: u64, settings: AmpSettings) -> Result<(), Error> {
        self.reclaim();
        self.inserts.set_amp(id, settings).map_err(Error::Plugin)
    }

    /// Puts a loaded insert into the running graph, or parks it.
    fn place(&mut self, track: usize, index: usize, insert: audio::Insert) -> Result<u64, Error> {
        let id = insert.id;
        match &mut self.engine {
            Some(engine) => {
                if let Err(back) = engine.add_insert(track, index, insert) {
                    self.inserts.park(back);
                    self.inserts.remove(id);
                    return Err(Error::Plugin("the audio engine is busy, try again".into()));
                }
            }
            None => self.inserts.park(insert),
        }
        Ok(id)
    }

    /// Each track's lead in frames: its instrument's latency and its amps'.
    pub(crate) fn leads(&self) -> Vec<usize> {
        self.latencies
            .iter()
            .enumerate()
            .map(|(track, l)| l + self.inserts.latency(track))
            .collect()
    }

    /// Takes insert `id` out of the song; its plugin is shut down (when the audio thread has
    /// let go of it, if the music plays).
    pub fn remove_insert(&mut self, id: u64) -> bool {
        self.reclaim();
        self.inserts.close_editor(id);
        let Some((track, parked)) = self.inserts.remove(id) else {
            return false;
        };
        if !parked
            && !self
                .engine
                .as_mut()
                .is_some_and(|engine| engine.remove_insert(track, id))
        {
            // No engine to take it back from (or its queue is full): the processor is lost
            // with the graph, the plugin is shut down without it.
            self.inserts.returned_lost(id);
        }
        true
    }

    /// Moves insert `id` to position `to` of its chain.
    pub fn move_insert(&mut self, id: u64, to: usize) -> bool {
        let Some(track) = self.inserts.reorder(id, to) else {
            return false;
        };
        let to = self.inserts.find(id).map_or(to, |(_, i)| i);
        if let Some(engine) = &mut self.engine {
            engine.move_insert(track, id, to);
        }
        true
    }

    pub fn set_insert_bypass(&mut self, id: u64, bypass: bool) -> bool {
        self.inserts.set_bypass(id, bypass)
    }

    pub fn open_insert_editor(&mut self, id: u64) -> Result<(), Error> {
        self.inserts.open_editor(id).map_err(Error::Plugin)
    }

    pub fn close_insert_editor(&mut self, id: u64) {
        self.inserts.close_editor(id);
    }

    /// Makes plugin `info` the instrument of `track` (a track of a song with `tracks` tracks),
    /// replacing the one it has; `None` unloads it. The audio engine is stopped (the next play
    /// opens it again with the new instrument) and the plugin loaded at the sample rate the
    /// device offers, which takes as long as the plugin needs.
    pub fn set_instrument_plugin(
        &mut self,
        tracks: usize,
        track: usize,
        info: Option<&plugins::PluginInfo>,
    ) -> Result<(), Error> {
        if track >= tracks {
            return Err(Error::Plugin(format!("the song has no track {track}")));
        }
        self.reclaim();
        self.release_engine();
        self.inserts.remove_instrument(track);
        let Some(info) = info else {
            return Ok(());
        };
        let rate = self.plugin_rate()?;
        if self.inserts.rate().is_some_and(|r| r != rate) {
            self.inserts.reload(rate);
        }
        self.inserts
            .load_instrument(track, info, rate)
            .map(|_| ())
            .map_err(Error::Plugin)
    }

    /// Another song has been opened: its inserts start empty. Stops the engine (the next
    /// play opens it again).
    pub fn reset_inserts(&mut self) {
        self.drums.clear();
        self.routes = Default::default();
        self.release_engine();
        self.inserts.clear();
    }

    /// The tracks of the song changed places (#579): track `i` is track `map[i]` now, or gone.
    /// The music stops and the engine is released (the next play builds the graph again, with
    /// the instruments of the new order); the inserts and instrument plugins go with their
    /// tracks, and the mixer is `mix`.
    pub fn remap_tracks(&mut self, map: &[Option<usize>], mix: &MixState) {
        self.pause();
        self.release_engine();
        self.inserts.remap_tracks(map);
        self.instruments.clear();
        self.latencies.clear();
        self.timeline = None;
        self.active = None;
        self.next = None;
        self.mix = mix.clone();
    }

    /// Stops the engine and parks the inserts of its graph.
    pub(crate) fn release_engine(&mut self) {
        if let Some(test) = self.test.take() {
            let _ = test.stop();
        }
        let Some(engine) = self.engine.take() else {
            return;
        };
        self.mixer = None;
        match engine.stop_with_removed() {
            Ok((graph, removed)) => self.park_graph(graph, removed),
            // The audio thread didn't answer: its graph, and the plugins' processors, are
            // gone.
            Err(_) => self.inserts.clear(),
        }
    }

    /// Keeps the plugins and amps of a graph that doesn't play any more.
    fn park_graph(&mut self, mut graph: Graph, removed: Vec<Insert>) {
        for insert in removed {
            self.inserts.returned(insert);
        }
        for (_, insert) in graph.take_inserts() {
            self.inserts.park(insert);
        }
        // Instrument plugins go back to their host; the other instruments are freed.
        for (track, instrument) in graph.take_instruments() {
            if matches!(self.instruments.get(track), Some(Sound::Plugin { .. })) {
                self.inserts.park_instrument(track, instrument);
            }
        }
    }

    /// The levels since the last call (which resets them); `None` while no engine runs. The
    /// metronome's channel is left out.
    pub fn meters(&self) -> Option<Meters> {
        let mixer = self.mixer.as_ref()?;
        let mut tracks = Vec::with_capacity(mixer.len());
        let master = mixer.take_peaks(&mut tracks);
        tracks.pop();
        let n = self
            .routes
            .buses
            .iter()
            .map(|(id, _, _)| id - audio::BUS_BASE + 1)
            .max()
            .unwrap_or(0);
        let (mut rms, bus_rms, master_rms) = mixer.take_rms(n);
        rms.pop();
        Some(Meters {
            drums: mixer.take_drums(),
            rms,
            bus_rms,
            master_rms,
            tracks,
            master,
            buses: mixer.take_bus_peaks(n),
        })
    }

    pub(crate) fn set_drums(&mut self, values: &[crate::mix::DrumFader]) {
        if let Some(mixer) = &self.mixer {
            crate::mix::apply_drums(mixer, values);
        }
        self.drums = values.to_vec();
    }
    /// Replaces the mixer; takes effect at once (smoothed) if the engine runs, and is what
    /// the next play starts with otherwise.
    pub fn set_mix(&mut self, mix: &MixState) {
        self.mix = mix.clone();
        if let Some(mixer) = &self.mixer {
            self.mix.apply_to(mixer);
        }
    }

    pub fn mix(&self) -> &MixState {
        &self.mix
    }

    /// Gets everything ready that a play of `score` with `settings` needs and that doesn't
    /// depend on where it starts: the mixer, the instruments and the running (paused) device
    /// stream. A play right after it only compiles and cues the music. Does nothing when
    /// the engine already has these instruments.
    pub fn prepare(&mut self, score: &Score, settings: &Settings) -> Result<(), Error> {
        // Only the instruments are needed, and what plays a track depends on the track alone:
        // no need to compile the whole song (it takes a while for a long one, with the
        // player locked).
        let available = self.available();
        let instruments: Vec<Sound> = (0..score.tracks.len())
            .map(|track| resolve(score, track, settings, &available))
            .collect();
        if let Some(mix) = &settings.mix {
            self.mix = mix.clone();
        } else if self.mix.tracks.len() != instruments.len() {
            self.mix = initial_mix(score);
        }
        if self.engine.is_none() || instruments != self.instruments || self.output_stale() {
            self.start_engine(&instruments)?;
        }
        Ok(())
    }

    /// Starts playing `score` at master bar `from_bar` (its first occurrence).
    pub fn play(
        &mut self,
        score: &Score,
        from_bar: usize,
        settings: &Settings,
    ) -> Result<(), Error> {
        self.play_from(score, PlayFrom::bar(from_bar), settings)
    }

    /// Starts playing `score` at `from`: a beat inside a bar plays from that beat on (notes
    /// that still sound there are picked up), after the count-in if there is one.
    pub fn play_from(
        &mut self,
        score: &Score,
        from: PlayFrom,
        settings: &Settings,
    ) -> Result<(), Error> {
        self.times = PlayTimes::default();
        let started = Instant::now();
        let plan = Plan::build(score, Origin::Start(from), settings, &self.available())?;
        self.times.compile = started.elapsed();
        if let Some(mix) = &settings.mix {
            self.mix = mix.clone();
        } else if self.mix.tracks.len() != plan.instruments.len() {
            self.mix = initial_mix(score);
        }
        if self.engine.is_none() || plan.instruments != self.instruments || self.output_stale() {
            self.start_engine(&plan.instruments)?;
        }
        let started = Instant::now();
        let sequences = plan.sequences(score, self.sample_rate, &self.leads());
        let automation = plan.automation(self.sample_rate);
        self.times.sequences = started.elapsed();
        // A running graph takes the mixer as it is now (a play may come with a new one).
        if let Some(mixer) = &self.mixer {
            match self.heard {
                Some(track) => crate::audition::hearing(&self.mix, track).apply_to(mixer),
                None => self.mix.apply_to(mixer),
            }
        }
        let engine = self.engine.as_mut().expect("engine started above");
        engine.pause();
        engine.cue(sequences, automation, 0);
        engine.play();
        self.song = settings.trainer.map(|_| score.clone());
        self.timeline = Some(plan.timeline);
        self.next = None;
        self.active = Some((
            from,
            Settings {
                mix: None,
                ..settings.clone()
            },
        ));
        Ok(())
    }

    /// The song was edited while it plays: compiles `score` again and swaps it into the
    /// running music at the play position, so the edit is heard from there on. Notes that
    /// are sounding at that moment start again there (the old ones are released), so
    /// nothing is doubled and nothing falls silent. Does nothing (false) when nothing plays,
    /// or when the edit changed what the tracks play on (the next play opens the graph
    /// again); another SoundFont preset of a track (a variation or a kit, #487) is no such
    /// change: the running instrument switches to it there. The compile runs on the calling thread, the swap on the audio thread between
    /// two blocks, at a frame chosen far enough ahead for the compile to be done.
    pub fn recue(&mut self, score: &Score) -> Result<bool, Error> {
        let Some((from, settings)) = self.active.clone() else {
            return Ok(false);
        };
        match self.cue_again(score, &settings.clone().going_on(), false)? {
            Recued::Yes => Ok(true),
            Recued::No => Ok(false),
            // Still in the count-in: nothing is lost by starting from the top.
            Recued::CountingIn => self.play_from(score, from, &settings).map(|()| true),
        }
    }

    /// The loop (#614), the speed, the speed trainer or the metronome changed while the music
    /// plays: it goes on where it is, as `new` says from there on. A count-in starts again.
    /// False when nothing plays (the caller then plays again).
    pub fn change_play(&mut self, score: &Score, new: &Settings) -> Result<bool, Error> {
        let Some((from, settings)) = self.active.clone() else {
            return Ok(false);
        };
        let changed = Settings {
            speed: new.speed,
            trainer: new.trainer,
            metronome: new.metronome,
            looping: new.looping.clone(),
            loop_start: new.loop_start,
            loop_end: new.loop_end,
            ..settings.clone()
        };
        if changed == settings.clone().going_on() {
            return Ok(true);
        }
        match self.cue_again(score, &changed, false)? {
            Recued::Yes => {
                self.active = Some((from, changed));
                Ok(true)
            }
            Recued::No => Ok(false),
            Recued::CountingIn => {
                let mut changed = changed;
                if let (Some(new), Some(old)) = (&mut changed.trainer, settings.trainer)
                    && new.same_plan(&old)
                {
                    new.at = new.at.or(old.at);
                }
                self.play_from(score, from, &changed).map(|()| true)
            }
        }
    }

    /// The sounds of the tracks changed while the music plays (`sounds`, by track: the amp
    /// switched on or off, the SoundFont chosen instead of the guitar engine, ...): the new
    /// instruments take over in the running graph at the play position, together with the
    /// music cued for them, so playback goes on where it is, without a break. False when that
    /// can't be done: nothing plays, the count-in is still on, or an instrument plugin comes
    /// or goes (the graph has to be built anew; the caller starts again where the music is).
    pub fn swap_sounds(&mut self, score: &Score, sounds: &[SoundChoice]) -> Result<bool, Error> {
        let Some((from, settings)) = self.active.clone() else {
            return Ok(false);
        };
        let settings = Settings {
            sounds: sounds.to_vec(),
            ..settings.going_on()
        };
        let swapped = self.cue_again(score, &settings, true)? == Recued::Yes;
        if swapped {
            self.active = Some((from, settings));
        }
        Ok(swapped)
    }

    /// Cues `score` with `settings` again at the play position (see [`Player::recue`]).
    /// With `swap`, tracks whose instrument changes get the new one at the same frame.
    /// The speed trainer goes on where it is, or to the step the settings name.
    fn cue_again(
        &mut self,
        score: &Score,
        settings: &Settings,
        swap: bool,
    ) -> Result<Recued, Error> {
        self.reclaim();
        let available = self.available();
        let font = self.font.clone();
        let kit = self.kit.clone();
        let Some(engine) = &mut self.engine else {
            return Ok(Recued::No);
        };
        let rate = self.sample_rate;
        let amp_leads: Vec<usize> = (0..self.latencies.len())
            .map(|track| self.inserts.latency(track))
            .collect();
        let started = std::time::Instant::now();
        let now = position(engine) as f64 / rate;
        let current = match &self.next {
            Some((next, at)) if position(engine) >= *at => next,
            _ => match &self.timeline {
                Some(timeline) => timeline,
                None => return Ok(Recued::No),
            },
        };
        if now - current.origin < current.count_in {
            return Ok(Recued::CountingIn);
        }
        // The new instruments and the latencies with them, made once.
        let mut swapped: Option<(Vec<NewInstrument>, Vec<usize>)> = None;
        let mut margin = self.recue_cost * 1.5 + 0.03;
        let mut settings = settings.clone();
        let wanted = settings.trainer;
        for attempt in 0..3 {
            let at = position(engine) + (margin * rate) as u64;
            let clock = at as f64 / rate;
            // The timeline in force at `at`: a re-cue that hasn't taken effect yet may be it.
            let timeline = match &self.next {
                Some((next, next_at)) if at >= *next_at => next,
                _ => self.timeline.as_ref().ok_or(Error::NoBar(0))?,
            };
            let seconds = timeline.performance_seconds(clock);
            let Some(cursor) = timeline.performance.locate(seconds) else {
                return Ok(Recued::No);
            };
            let goes_on = timeline.training.filter(|now| {
                wanted.is_some_and(|new| new.at.is_none() && new.same_plan(&now.trainer))
            });
            let mut passes = 0;
            if let (Some(now), Some(trainer)) = (goes_on, &mut settings.trainer) {
                trainer.at = Some(now.step);
                passes = now.passes + timeline.passes_over(at, rate);
            }
            let mut plan = Plan::build(
                score,
                Origin::Resume {
                    occurrence: cursor.occurrence,
                    bar: cursor.bar,
                    offset: cursor.offset,
                    clock,
                },
                &settings,
                &available,
            )?;
            if let Some(training) = &mut plan.timeline.training {
                training.passes = passes;
            }
            // Tracks that only switch to another SoundFont preset keep their instrument.
            let switches = preset_switches(&self.instruments, &plan.instruments);
            if plan.instruments != self.instruments && swapped.is_none() && switches.is_none() {
                if !swap || !swappable(&self.instruments, &plan.instruments) {
                    return Ok(Recued::No);
                }
                let mut instruments = Vec::new();
                let mut latencies = self.latencies.clone();
                let changed = plan.instruments.iter().zip(&self.instruments).enumerate();
                for (track, (new, _)) in changed.filter(|(_, (new, old))| new != old) {
                    let name = format!("track {}", track + 1);
                    let (made, latency) =
                        build_track(&font, kit.as_ref(), name, new, rate as u32, |_| None)?;
                    if let Some(l) = latencies.get_mut(track) {
                        *l = latency;
                    }
                    instruments.push(NewInstrument {
                        track,
                        instrument: made.instrument,
                        gain: made.gain,
                    });
                }
                swapped = Some((instruments, latencies));
            }
            let latencies = swapped.as_ref().map_or(&self.latencies, |(_, l)| l);
            let leads: Vec<usize> = latencies
                .iter()
                .enumerate()
                .map(|(i, l)| l + amp_leads.get(i).copied().unwrap_or(0))
                .collect();
            let mut sequences = plan.sequences(score, rate, &leads);
            if swapped.is_none() {
                for &(track, bank, program) in switches.iter().flatten() {
                    if let Some(sequence) = sequences.get_mut(track) {
                        let preset = audio::EventKind::Preset { bank, program };
                        *sequence = std::mem::take(sequence).with_event_at(at, preset);
                    }
                }
            }
            let automation = plan.automation(rate);
            let cost = started.elapsed().as_secs_f64();
            self.recue_cost = cost.max(0.5 * self.recue_cost + 0.5 * cost);
            if engine.position() < at || attempt == 2 {
                let busy = || Error::Plugin("the audio engine is busy, try again".into());
                match swapped.take() {
                    Some((instruments, latencies)) => {
                        engine
                            .cue_with(sequences, automation, at, instruments)
                            .map_err(|_| busy())?;
                        self.instruments = plan.instruments.clone();
                        self.latencies = latencies;
                    }
                    None => {
                        if !engine.cue_at(sequences, automation, at) {
                            return Err(busy());
                        }
                        self.instruments = plan.instruments.clone();
                    }
                }
                self.next = Some((plan.timeline, at));
                self.song = settings.trainer.map(|_| score.clone());
                return Ok(Recued::Yes);
            }
            // The compile took longer than the time allowed for it: look further ahead.
            margin = cost * 2.0 + 0.05;
        }
        Ok(Recued::No)
    }

    /// Pauses the stream with the mixer as the song has it (the end of an audition).
    pub(crate) fn restore_mix(&mut self) {
        if let Some(engine) = &mut self.engine {
            engine.pause();
        }
        if let Some(mixer) = &self.mixer {
            self.mix.apply_to(mixer);
        }
    }

    pub fn pause(&mut self) {
        if let Some(engine) = &mut self.engine {
            engine.pause();
        }
        self.timeline = None;
        self.next = None;
        self.active = None;
        self.song = None;
    }

    /// Where playback is. Stops the device's graph once the music has ended.
    pub fn status(&mut self) -> Status {
        self.reclaim();
        self.take_over();
        if let Err(error) = self.cue_next_step() {
            // The loop goes on at this speed.
            eprintln!("the speed trainer's next step: {error}");
        }
        let Some(engine) = &mut self.engine else {
            return Status::Stopped;
        };
        if self.timeline.is_none() {
            return Status::Stopped;
        }
        let Some(timeline) = &self.timeline else {
            return Status::Stopped;
        };
        // What is heard now: rendered this much earlier.
        let late = engine.delay() as f64 / self.sample_rate + engine.output_latency();
        let t = position(engine) as f64 / self.sample_rate - late;
        if timeline.looping.is_none() && t >= timeline.end {
            engine.pause();
            self.timeline = None;
            self.next = None;
            self.active = None;
            return Status::Stopped;
        }
        timeline.status(t)
    }

    /// Starts the graph for `instruments` on `output`. The engine that ran has been released
    /// ([`Player::start_engine`]): its instruments are freed, its inserts are parked.
    pub(crate) fn start_engine_on(
        &mut self,
        output: &Output,
        instruments: &[Sound],
    ) -> Result<(), Error> {
        let started = Instant::now();
        let sample_rate = output.sample_rate();
        if self.inserts.rate().is_some_and(|r| r != sample_rate) {
            self.inserts.reload(sample_rate);
        }
        self.inserts.drop_beyond(instruments.len());
        let mixer = mixer_for(&self.mix, instruments.len());
        crate::mix::apply_drums(&mixer, &self.drums);
        let inserts = &mut self.inserts;
        let (mut tracks, latencies) = tracks(
            &self.font,
            self.kit.as_ref(),
            instruments,
            sample_rate,
            |track| inserts.take_instrument(track),
        )?;
        for (i, track) in tracks.iter_mut().enumerate().take(instruments.len()) {
            track.inserts = self.inserts.take_parked(i);
        }
        let master = self.inserts.take_parked(MASTER);
        let count = tracks.len();
        let mut graph = Graph::new_mixed(tracks, master, mixer.clone());
        self.wire_buses(&mut graph, count);
        self.times.instruments = started.elapsed();
        let started = Instant::now();
        self.instruments = instruments.to_vec();
        self.engine = match Engine::start(output, graph) {
            Ok(engine) => Some(engine),
            Err(failed) => {
                self.park_graph(failed.graph, Vec::new());
                return Err(failed.error.into());
            }
        };
        self.times.stream = started.elapsed();
        self.mixer = Some(mixer);
        self.sample_rate = f64::from(sample_rate);
        self.latencies = latencies;
        Ok(())
    }
}

impl Drop for Player {
    fn drop(&mut self) {
        // Plugins are deactivated on this side, with their processors back from the engine.
        self.release_engine();
    }
}

/// Where the music is, in frames. Until the first block after a play the engine still tells
/// where the music before it was: that is the start.
pub(crate) fn position(engine: &Engine) -> u64 {
    engine.first_sound().map_or(0, |_| engine.position())
}

impl Player {
    pub(crate) fn change_routing(
        &mut self,
        plan: Option<Box<audio::RoutePlan>>,
        routes: audio::Routing,
    ) -> bool {
        if let Some(engine) = &mut self.engine {
            // Effects on a strip that wasn't in use when the engine started (an instrument's
            // separate outputs, just switched on) are still parked: they go in first.
            for &(id, _, _) in &routes.buses {
                let mut parked = self.inserts.take_parked(id).into_iter();
                while let Some(insert) = parked.next() {
                    let index = self.inserts.find(insert.id).map_or(usize::MAX, |(_, i)| i);
                    if let Err(back) = engine.add_insert(id, index, insert) {
                        self.inserts.park(back);
                        parked.for_each(|i| self.inserts.park(i));
                        return false;
                    }
                }
            }
            if !engine.route(plan) {
                return false;
            }
        }
        self.routes = routes;
        true
    }
    pub(crate) fn wire_buses(&mut self, graph: &mut Graph, count: usize) {
        for &(id, _, _) in &self.routes.buses {
            graph.load_bus(id, self.inserts.take_parked(id));
        }
        if let Ok(plan) = self.routes.compile(count) {
            graph.set_routes(plan);
        }
    }
}
