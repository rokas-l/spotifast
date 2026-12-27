//! Native Soloist audio adapters. The Mac controller holds source volume at
//! unity after redirecting; Windows observation undoes the source volume for
//! the visualizers.
//! The OS callbacks never run Rust DSP: a dedicated worker owns this state.
#[cfg(any(target_os = "macos", target_os = "windows"))]
use super::{Bridge, State};
use std::sync::Arc;

/// The gain Soloist itself applies at a source volume percent: 0.5 dB per
/// percent down to 10%, then a linear fade to silence.
fn soloist_gain(volume: u8) -> f64 {
    let volume = f64::from(volume.min(100));
    if volume >= 10.0 {
        10_f64.powf((volume - 100.0) / 40.0)
    } else {
        volume / 10.0 * 10_f64.powf(-90.0 / 40.0)
    }
}

struct Audio {
    shared: crate::eq::SharedEq,
    eq: crate::eq::Processor,
    tap: Arc<crate::vis::AudioTap>,
    limiter: crate::limiter::Limiter,
    resampler: Option<crate::resample::Resampler>,
    rate: u32,
    process_output: bool,
    /// Windows captures after Soloist's volume, so a rerouted Windows output
    /// is equalized but never turned down a second time.
    captured_after_volume: bool,
}
impl Audio {
    fn new(
        shared: crate::eq::SharedEq,
        tap: Arc<crate::vis::AudioTap>,
        process_output: bool,
    ) -> Self {
        Self {
            eq: crate::eq::Processor::new(shared.clone()).blending(),
            shared,
            tap,
            limiter: crate::limiter::Limiter::new(44_100.0),
            resampler: None,
            rate: 44_100,
            process_output,
            captured_after_volume: false,
        }
    }
    /// The Windows route: observe until the output is rerouted, then shape it.
    fn rerouted(&mut self, on: bool) {
        self.process_output = on;
        self.reset(self.rate);
    }
    fn reset(&mut self, rate: u32) {
        self.rate = rate;
        self.eq = crate::eq::Processor::at_rate(self.shared.clone(), rate).blending();
        self.limiter = crate::limiter::Limiter::new(f64::from(rate));
        self.resampler = crate::resample::Resampler::new(rate, 44_100, 2);
        self.tap.clear();
    }
    fn process(&mut self, samples: &mut [f32], rate: u32, volume: u8) {
        if !(8_000..=192_000).contains(&rate) || !samples.len().is_multiple_of(2) {
            samples.fill(0.0);
            return;
        }
        if self.rate != rate {
            self.reset(rate);
        }
        let mut output: Vec<f64> = samples
            .iter()
            .map(|v| if v.is_finite() { f64::from(*v) } else { 0.0 })
            .collect();
        if self.process_output {
            self.eq.process(&mut output);
        }
        // Windows captures after Soloist's volume, so the tap undoes it and
        // the visualizers see the same pre-volume signal as on Mac.
        let source = soloist_gain(volume);
        let tap_gain = if self.process_output && !self.captured_after_volume {
            1.0
        } else if source > 0.0 {
            (1.0 / source) as f32
        } else {
            0.0
        };
        // Only the visualization copy is resampled. The Mac output stays at
        // the tap's native rate. Windows never modifies the audible signal.
        if let Some(resampler) = &mut self.resampler {
            let copy: Vec<f32> = output.iter().map(|v| *v as f32).collect();
            let copy: Vec<f64> = resampler
                .process(&copy)
                .into_iter()
                .map(f64::from)
                .collect();
            self.tap.push(&copy, tap_gain);
        } else {
            self.tap.push(&output, tap_gain);
        }
        if self.process_output {
            self.limiter.process(&mut output, 1.0);
            // Apply volume after the tap and limiter, including held audio.
            // Cubic gain matches the built-in player and PipeWire route.
            // A Windows capture already carries Soloist's own volume.
            let gain = if self.captured_after_volume {
                1.0
            } else {
                (f64::from(volume.min(100)) / 100.0).powi(3)
            };
            for (sample, output) in samples.iter_mut().zip(output) {
                *sample = (output * gain) as f32;
            }
        }
    }
}

#[cfg(any(target_os = "macos", target_os = "windows"))]
mod adapter {
    use super::*;
    use std::{cell::UnsafeCell, ffi::c_void, sync::atomic::Ordering, time::Duration};
    struct Context {
        state: Arc<State>,
        audio: UnsafeCell<Audio>,
    }
    // The native function borrows Context until it returns. Only its worker
    // calls process/event, sequentially; real-time callbacks only call control.
    unsafe extern "C" {
        fn spotifast_soloist_audio(
            pid: u32,
            context: *mut c_void,
            control: extern "C" fn(*mut c_void) -> u32,
            process: extern "C" fn(*mut c_void, *mut f32, usize, u32),
            event: extern "C" fn(*mut c_void, u32),
        ) -> i32;
        #[cfg(target_os = "windows")]
        fn spotifast_soloist_release(pid: u32) -> bool;
    }
    #[cfg(all(test, target_os = "windows"))]
    mod windows_test {
        include!("native/windows_test.rs");
    }
    extern "C" fn control(context: *mut c_void) -> u32 {
        // SAFETY: the native worker joins its callbacks before returning.
        let state = unsafe { &(*context.cast::<Context>()).state };
        u32::from(state.stop.load(Ordering::Acquire))
            | (u32::from(state.playing.load(Ordering::Acquire)) << 1)
    }
    extern "C" fn process(context: *mut c_void, data: *mut f32, count: usize, rate: u32) {
        // SAFETY: exclusive buffer for this call; Audio has one worker owner.
        let context = unsafe { &*context.cast::<Context>() };
        let samples = unsafe { std::slice::from_raw_parts_mut(data, count) };
        let audio = unsafe { &mut *context.audio.get() };
        if std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            #[cfg(target_os = "macos")]
            let volume = context.state.output_volume.percent();
            #[cfg(not(target_os = "macos"))]
            let volume = context.state.volume.load(Ordering::Relaxed);
            audio.process(samples, rate, volume)
        }))
        .is_err()
        {
            samples.fill(0.0);
            context.state.fail("native capture stopped");
        }
    }
    extern "C" fn event(context: *mut c_void, event: u32) {
        // SAFETY: events and processing run serially on the native worker.
        let context = unsafe { &*context.cast::<Context>() };
        match event {
            1 => {
                context.state.routed.store(true, Ordering::Release);
                log::info!("Soloist native audio capture is ready");
            }
            2 => {
                let audio = unsafe { &mut *context.audio.get() };
                audio.reset(audio.rate);
            }
            3 => {
                context.state.fail("native capture stopped");
            }
            // Windows: Soloist now plays on a spare output, and Spotifast's
            // equalized copy is the one heard (4), or no longer (5).
            4 | 5 => {
                let audio = unsafe { &mut *context.audio.get() };
                audio.rerouted(event == 4);
                context
                    .state
                    .processing
                    .store(event == 4, Ordering::Release);
                log::info!(
                    "Soloist equalizer route {}",
                    if event == 4 { "on" } else { "off" }
                );
            }
            _ => {}
        }
    }
    pub fn open(
        config: crate::player::EngineConfig,
        output_volume: super::super::OutputVolume,
    ) -> Option<Bridge> {
        let state = State::new();
        #[cfg(target_os = "macos")]
        let state = State {
            output_volume,
            ..state
        };
        #[cfg(not(target_os = "macos"))]
        let _ = output_volume;
        let state = Arc::new(state);
        let worker = state.clone();
        let (ended, done) = tokio::sync::oneshot::channel::<()>();
        std::thread::Builder::new().name("soloist-native-audio".into()).spawn(move || {
            // Dropped however this thread ends, which `Bridge::finish` awaits.
            let _ended = ended;
            while worker.child.load(Ordering::Acquire) == 0 && !worker.stop.load(Ordering::Acquire) {
                std::thread::sleep(Duration::from_millis(20));
            }
            if worker.stop.load(Ordering::Acquire) { return; }
            let mut context = Context {
                audio: UnsafeCell::new(Audio {
                    captured_after_volume: cfg!(target_os = "windows"),
                    ..Audio::new(config.eq, config.tap, cfg!(target_os = "macos"))
                }),
                state: worker.clone(),
            };
            // SAFETY: Context stays alive until every native callback ends.
            let status = unsafe { spotifast_soloist_audio(worker.child.load(Ordering::Acquire),
                (&mut context as *mut Context).cast(), control, process, event) };
            worker.routed.store(false, Ordering::Release);
            worker.processing.store(false, Ordering::Release);
            // Errors before the Mac source is muted, and all Windows capture
            // errors, leave ordinary Soloist playback alone. The muted Mac
            // failure path sends event 3 and waits for child shutdown instead.
            if status != 0 && !worker.stop.load(Ordering::Acquire) {
                log::warn!("Soloist native audio capture unavailable (OS code {status}); using its ordinary output");
            }
            // No visual samples from the old child survive a reconnect.
            unsafe { &*context.audio.get() }.tap.clear();
            #[cfg(target_os = "windows")]
            if status != 0 {
                release(&worker);
            }
        }).ok()?;
        Some(Bridge {
            state,
            done: Some(done),
        })
    }

    /// Without the capture nothing plays Soloist's sound but Soloist, which
    /// an earlier Spotifast that crashed may have left on a silent output.
    /// Windows moves it back only once it has played.
    #[cfg(target_os = "windows")]
    fn release(worker: &State) {
        let pid = worker.child.load(Ordering::Acquire);
        let mut wait = Duration::ZERO;
        while !worker.stop.load(Ordering::Acquire) {
            if worker.playing.load(Ordering::Acquire) && wait.is_zero() {
                // SAFETY: takes a process id and keeps nothing.
                if unsafe { spotifast_soloist_release(pid) } {
                    return;
                }
                wait = Duration::from_secs(2);
            }
            let nap = Duration::from_millis(50);
            std::thread::sleep(nap);
            wait = wait.saturating_sub(nap);
        }
    }
}
#[cfg(any(target_os = "macos", target_os = "windows"))]
pub(super) use adapter::open;

/// Windows: the output Soloist is heard on, through Spotifast's equalized copy
/// or, without a spare output, by itself. It is the endpoint id the devices
/// menu saves; `None` or an older build's saved name plays on the system
/// default.
#[cfg(target_os = "windows")]
pub(super) fn set_output(device: Option<&str>) {
    unsafe extern "C" {
        fn spotifast_soloist_output(id: *const u16, length: usize);
    }
    let id: Vec<u16> = device
        .filter(|id| id.starts_with('{'))
        .unwrap_or_default()
        .encode_utf16()
        .collect();
    // SAFETY: the native side copies the id before returning.
    unsafe { spotifast_soloist_output(id.as_ptr(), id.len()) };
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The checks in `native/windows_test.cpp`, which name the line that failed.
    #[cfg(target_os = "windows")]
    fn native_check(which: u32) {
        unsafe extern "C" {
            fn spotifast_soloist_selftest(which: u32) -> i32;
        }
        // SAFETY: takes a number, keeps nothing and lets no exception out.
        let line = unsafe { spotifast_soloist_selftest(which) };
        assert_eq!(line, 0, "windows_test.cpp, line {line}");
    }
    #[cfg(target_os = "windows")]
    #[test]
    fn the_windows_route_scans_closely_at_first_and_then_only_when_something_happens() {
        native_check(0);
    }
    #[cfg(target_os = "windows")]
    #[test]
    fn a_windows_route_that_fails_is_given_up_before_it_stays_silent() {
        native_check(1);
    }
    #[cfg(target_os = "windows")]
    #[test]
    fn the_windows_route_plays_soloist_plainly_unless_everything_is_in_place() {
        native_check(2);
    }
    #[cfg(target_os = "windows")]
    #[test]
    fn a_reused_process_id_does_not_join_soloists_processes() {
        native_check(3);
    }
    #[cfg(target_os = "windows")]
    #[test]
    fn the_windows_audio_thread_leaves_efficiency_mode_and_returns() {
        native_check(4);
    }
    #[cfg(target_os = "windows")]
    #[test]
    fn windows_session_notifications_are_unregistered_and_released() {
        native_check(5);
    }

    #[cfg(any(target_os = "macos", target_os = "windows"))]
    fn bridge(
        worker: impl FnOnce(Arc<State>, tokio::sync::oneshot::Sender<()>) + Send + 'static,
    ) -> (Bridge, Arc<State>) {
        let state = Arc::new(State::new());
        let (ended, done) = tokio::sync::oneshot::channel();
        let shared = state.clone();
        std::thread::spawn(move || worker(shared, ended));
        let done = Some(done);
        (
            Bridge {
                state: state.clone(),
                done,
            },
            state,
        )
    }
    #[cfg(any(target_os = "macos", target_os = "windows"))]
    #[tokio::test]
    async fn a_finished_bridge_has_let_the_worker_clean_up() {
        use std::sync::atomic::Ordering;
        let (bridge, state) = bridge(|state, ended| {
            while !state.stop.load(Ordering::Acquire) {
                std::thread::sleep(std::time::Duration::from_millis(1));
            }
            // Giving Soloist its output back takes a moment.
            std::thread::sleep(std::time::Duration::from_millis(50));
            state.child.store(77, Ordering::Release);
            drop(ended);
        });
        bridge.finish().await;
        assert_eq!(state.child.load(Ordering::Acquire), 77);
    }
    #[cfg(any(target_os = "macos", target_os = "windows"))]
    #[tokio::test]
    async fn a_stuck_worker_holds_up_the_stop_for_a_second_at_most() {
        let (release, held) = std::sync::mpsc::channel::<()>();
        let (bridge, _state) = bridge(move |_, ended| {
            let _ = held.recv();
            drop(ended);
        });
        let begun = std::time::Instant::now();
        bridge.finish().await;
        let took = begun.elapsed();
        assert!(took >= std::time::Duration::from_millis(900), "{took:?}");
        assert!(took < std::time::Duration::from_secs(5), "{took:?}");
        drop(release);
    }
    #[test]
    fn mac_eq_shapes_the_tap_and_output_but_windows_only_observes() {
        for processing in [false, true] {
            let eq = crate::eq::shared();
            {
                let mut settings = eq.lock().unwrap();
                settings.on = true;
                settings.preamp_db = 6.0;
            }
            let tap = crate::vis::AudioTap::new();
            let mut audio = Audio::new(eq, tap.clone(), processing);
            let mut samples = vec![0.1; 4410];
            audio.process(&mut samples, 44_100, 100);
            let expected = if processing {
                0.1 * 10_f32.powf(6.0 / 20.0)
            } else {
                0.1
            };
            assert!((tap.window(32, 0)[31] - expected).abs() < 0.0001);
            assert!((samples[samples.len() - 1] - expected).abs() < 0.0001);
        }
    }
    #[test]
    fn mac_output_fader_leaves_eq_visuals_unchanged_even_at_zero() {
        for rate in [44_100, 48_000] {
            let eq = crate::eq::shared();
            {
                let mut settings = eq.lock().unwrap();
                settings.on = true;
                settings.preamp_db = 6.0;
            }
            let tap = crate::vis::AudioTap::new();
            let mut audio = Audio::new(eq, tap.clone(), true);
            let expected = 0.1 * 10_f32.powf(6.0 / 20.0);
            // Changes use the same live processor, including its held samples.
            for volume in [100, 50, 0, 25, 100] {
                let mut samples = vec![0.1; rate as usize / 5];
                audio.process(&mut samples, rate, volume);
                assert!(
                    tap.window(256, 0)
                        .iter()
                        .all(|v| (*v - expected).abs() < 0.0001)
                );
                let gain = (f32::from(volume) / 100.0).powi(3);
                assert!((samples[samples.len() - 1] - expected * gain).abs() < 0.0001);
                if volume == 0 {
                    assert!(samples.iter().all(|v| *v == 0.0));
                }
            }
        }
    }
    /// A tone at every slider comes out of the Windows path as loud as its
    /// slider says: nothing on the way adds treble of its own.
    #[test]
    fn a_rerouted_output_plays_what_the_sliders_say() {
        let bands_db = [7.0, 6.92, 2.2, 0.33, 0.39, 2.61, 3.36, 3.71, 3.88, 3.95];
        for rate in [44_100, 48_000] {
            for (hz, slider) in crate::eq::BANDS.into_iter().zip(bands_db) {
                let eq = crate::eq::shared();
                {
                    let mut settings = eq.lock().unwrap();
                    settings.on = true;
                    settings.bands_db = bands_db;
                }
                let mut audio = Audio::new(eq, crate::vis::AudioTap::new(), false);
                audio.captured_after_volume = true;
                audio.rerouted(true);
                let tone: Vec<f32> = (0..rate)
                    .flat_map(|frame| {
                        let turn = f64::from(hz) * f64::from(frame) / f64::from(rate);
                        [(0.05 * (std::f64::consts::TAU * turn).sin()) as f32; 2]
                    })
                    .collect();
                let mut played = tone.clone();
                for block in played.chunks_mut(960) {
                    audio.process(block, rate, 50);
                }
                // The second half, long after the filters have settled.
                let level = |samples: &[f32]| {
                    let half = &samples[samples.len() / 2..];
                    half.iter().map(|v| f64::from(*v).powi(2)).sum::<f64>()
                };
                let gain = 10.0 * (level(&played) / level(&tone)).log10();
                assert!(
                    (gain - f64::from(slider)).abs() < 0.1,
                    "{hz} Hz at {rate}: {gain:.2} dB for a slider at {slider}"
                );
            }
        }
    }
    #[test]
    fn soloist_volume_curve_matches_its_output() {
        for (volume, db) in [
            (100, 0.0),
            (72, -14.0),
            (40, -30.0),
            (10, -45.0),
            (5, -51.02),
            (1, -65.0),
        ] {
            let measured = 20.0 * soloist_gain(volume).log10();
            assert!((measured - db).abs() < 0.05, "{volume}%: {measured} dB");
        }
        assert_eq!(soloist_gain(0), 0.0);
    }
    #[test]
    fn windows_observer_undoes_source_volume_only_for_the_visualizers() {
        let tap = crate::vis::AudioTap::new();
        let mut audio = Audio::new(crate::eq::shared(), tap.clone(), false);
        for volume in [100, 50, 10, 5, 1] {
            let heard = 0.1 * soloist_gain(volume) as f32;
            let mut samples = vec![heard; 4410];
            audio.process(&mut samples, 44_100, volume);
            assert!(samples.iter().all(|v| *v == heard));
            assert!(
                tap.window(100, 0).iter().all(|v| (*v - 0.1).abs() < 0.0001),
                "{volume}%"
            );
        }
        let mut samples = vec![0.1; 4410];
        audio.process(&mut samples, 44_100, 0);
        assert!(samples.iter().all(|v| *v == 0.1));
        assert!(tap.window(100, 0).iter().all(|v| *v == 0.0));
    }
    #[test]
    fn a_rerouted_windows_capture_is_equalized_but_not_turned_down_twice() {
        let eq = crate::eq::shared();
        {
            let mut settings = eq.lock().unwrap();
            settings.on = true;
            settings.preamp_db = 6.0;
        }
        let boost = 10_f32.powf(6.0 / 20.0);
        let tap = crate::vis::AudioTap::new();
        let mut audio = Audio {
            captured_after_volume: true,
            ..Audio::new(eq, tap.clone(), false)
        };
        // Observing only: the heard signal is left alone.
        let mut samples = vec![0.05; 4410];
        audio.process(&mut samples, 44_100, 100);
        assert!(samples.iter().all(|v| *v == 0.05));
        audio.rerouted(true);
        for volume in [100, 50] {
            let heard = 0.05 * soloist_gain(volume) as f32;
            let mut samples = vec![heard; 4410];
            audio.process(&mut samples, 44_100, volume);
            let last = samples[samples.len() - 1];
            assert!((last - heard * boost).abs() < 0.0001, "{volume}%: {last}");
            assert!(
                tap.window(100, 0)
                    .iter()
                    .all(|v| (*v - 0.05 * boost).abs() < 0.0001),
                "the visualizers see the equalized signal before volume at {volume}%"
            );
        }
        audio.rerouted(false);
        let mut samples = vec![0.05; 4410];
        audio.process(&mut samples, 44_100, 100);
        assert!(samples.iter().all(|v| *v == 0.05));
    }
    #[test]
    fn pause_and_format_changes_clear_old_audio() {
        let tap = crate::vis::AudioTap::new();
        let mut audio = Audio::new(crate::eq::shared(), tap.clone(), true);
        audio.process(&mut vec![0.25; 4800], 48_000, 100);
        assert!(tap.window(100, 0).iter().any(|v| *v > 0.1));
        audio.reset(48_000);
        audio.process(&mut vec![0.0; 4800], 48_000, 100);
        assert!(tap.window(100, 0).iter().all(|v| *v == 0.0));
        let mut silence = vec![0.0; 4410];
        audio.process(&mut silence, 44_100, 100);
        assert!(silence.iter().all(|v| *v == 0.0));
        assert!(tap.window(100, 0).iter().all(|v| *v == 0.0));
    }
    #[test]
    fn native_capture_never_invents_audio_when_the_source_is_muted() {
        let tap = crate::vis::AudioTap::new();
        let mut audio = Audio::new(crate::eq::shared(), tap.clone(), false);
        audio.process(&mut vec![0.0; 4800], 48_000, 100);
        assert!(tap.window(100, 0).iter().all(|v| *v == 0.0));
        let mut invalid = vec![f32::NAN; 200];
        audio.process(&mut invalid, 1, 100);
        assert!(invalid.iter().all(|v| *v == 0.0));
    }
}
