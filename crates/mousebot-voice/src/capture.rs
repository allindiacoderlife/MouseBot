//! WASAPI / `cpal` microphone capture and dual STT `VoiceEngine` (`vendor/tinyasr` + `TranscribeEngine`).

use crate::asr::{AsrEvent, TinyAsrModels, TinyAsrSession};
use crate::corrector::ContextSpeechCorrector;
use crate::ffi::TranscribeEngine;
use crate::resampler::Resampler16k;
use crate::vad::SimpleVad;
use anyhow::{Result, anyhow};
use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use mousebot_core::{SteerEvent, SteeringHub, VoiceConfig};
use parking_lot::RwLock;
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, mpsc};
use std::time::{Duration, Instant};

#[derive(Debug, Clone, Default)]
pub struct VoiceUiState {
    pub ready: bool,
    pub listening: bool,
    pub unloaded_idle: bool,
    pub reloading: bool,
    pub mic_name: String,
    pub backend_label: String,
    pub partial_transcript: String,
    pub last_heard: String,
    pub rms_level: f32,
    pub waveform: [f32; 16],
    pub last_error: Option<String>,
}

enum VoiceCmd {
    Reload(VoiceConfig),
    StartListening,
    StopListening,
    SetDevice(Option<String>),
    Shutdown,
}

enum SttBackend {
    TinyAsr(TinyAsrModels),
    Transcribe(TranscribeEngine),
}

/// Lists available input microphones (system default first).
pub fn list_input_devices() -> Vec<String> {
    let host = cpal::default_host();
    let default_name = host.default_input_device().and_then(|d| d.name().ok());
    let mut names = Vec::new();
    if let Some(ref def) = default_name {
        names.push(def.clone());
    }
    if let Ok(devs) = host.input_devices() {
        for dev in devs {
            if let Ok(name) = dev.name()
                && !names.contains(&name)
            {
                names.push(name);
            }
        }
    }
    names
}

fn select_input_device(preferred_name: Option<&str>) -> Result<cpal::Device> {
    let host = cpal::default_host();
    if let Some(name) = preferred_name {
        if let Ok(devs) = host.input_devices() {
            for dev in devs {
                if dev.name().ok().as_deref() == Some(name) {
                    return Ok(dev);
                }
            }
        }
        return Err(anyhow!("input device '{name}' not found"));
    }
    host.default_input_device()
        .ok_or_else(|| anyhow!("no default input microphone found"))
}

/// Probes the default input device for `duration_ms` and returns a formatted summary string.
pub fn probe_microphone(duration_ms: u64) -> Result<String> {
    let device = select_input_device(None)?;
    let name = device.name().unwrap_or_else(|_| "Microphone".to_string());
    let cfg = device.default_input_config()?;
    let rate = cfg.sample_rate().0;
    let ch = cfg.channels();
    if duration_ms > 0 {
        std::thread::sleep(Duration::from_millis(duration_ms.min(250)));
    }
    Ok(format!("Microphone \"{name}\" ready ({rate} Hz, {ch} ch)"))
}

/// Thread-safe handle to the background voice capture & STT worker.
#[derive(Clone)]
pub struct VoiceEngine {
    tx: mpsc::Sender<VoiceCmd>,
    ui: Arc<RwLock<VoiceUiState>>,
    listening: Arc<AtomicBool>,
    confirm_intercept: Arc<AtomicBool>,
    confirm_text: Arc<RwLock<String>>,
    corrector: ContextSpeechCorrector,
}

impl VoiceEngine {
    pub fn start(cfg: VoiceConfig, hub: SteeringHub) -> Self {
        let (tx, rx) = mpsc::channel::<VoiceCmd>();
        let ui = Arc::new(RwLock::new(VoiceUiState::default()));
        let listening = Arc::new(AtomicBool::new(false));
        let confirm_intercept = Arc::new(AtomicBool::new(false));
        let confirm_text = Arc::new(RwLock::new(String::new()));
        let corrector = ContextSpeechCorrector::default();

        let ui_bg = Arc::clone(&ui);
        let listening_bg = Arc::clone(&listening);
        let confirm_bg = Arc::clone(&confirm_intercept);
        let confirm_text_bg = Arc::clone(&confirm_text);
        let corr_bg = corrector.clone();

        std::thread::Builder::new()
            .name("mousebot-voice-worker".into())
            .spawn(move || {
                run_worker(
                    cfg,
                    hub,
                    rx,
                    ui_bg,
                    listening_bg,
                    confirm_bg,
                    confirm_text_bg,
                    corr_bg,
                );
            })
            .ok();

        Self {
            tx,
            ui,
            listening,
            confirm_intercept,
            confirm_text,
            corrector,
        }
    }

    pub fn ui_state(&self) -> VoiceUiState {
        self.ui.read().clone()
    }

    pub fn is_listening(&self) -> bool {
        self.listening.load(Ordering::Acquire)
    }

    pub fn start_listening(&self) {
        let _ = self.tx.send(VoiceCmd::StartListening);
    }

    pub fn stop_listening(&self) {
        let _ = self.tx.send(VoiceCmd::StopListening);
    }

    pub fn toggle_listening(&self) -> bool {
        if self.is_listening() {
            self.stop_listening();
            false
        } else {
            self.start_listening();
            true
        }
    }

    pub fn set_input_device(&self, device: Option<String>) {
        let _ = self.tx.send(VoiceCmd::SetDevice(device));
    }

    pub fn reload(&self, cfg: VoiceConfig) {
        let _ = self.tx.send(VoiceCmd::Reload(cfg));
    }

    pub fn set_confirm_intercept(&self, enabled: bool) {
        if !enabled {
            self.confirm_text.write().clear();
        }
        self.confirm_intercept.store(enabled, Ordering::Release);
    }

    pub fn confirm_transcript(&self) -> String {
        self.confirm_text.read().clone()
    }

    pub fn corrector(&self) -> &ContextSpeechCorrector {
        &self.corrector
    }

    pub fn shutdown(&self) {
        let _ = self.tx.send(VoiceCmd::Shutdown);
    }
}

fn load_stt_backend(cfg: &VoiceConfig) -> Result<Option<SttBackend>> {
    let asr_path = Path::new(cfg.stt_model_path.trim());
    let vad_path = Path::new(cfg.vad_model_path.trim());

    if asr_path
        .extension()
        .and_then(|e| e.to_str())
        .is_some_and(|e| e.eq_ignore_ascii_case("tzf"))
    {
        if asr_path.is_file() && vad_path.is_file() {
            let m = TinyAsrModels::load_files(asr_path, vad_path)?;
            return Ok(Some(SttBackend::TinyAsr(m)));
        }
        return Ok(None);
    }

    let dll_path = Path::new(cfg.transcribe_dll_path.trim());
    if dll_path.is_file() && asr_path.is_file() {
        let engine = TranscribeEngine::load(dll_path, asr_path, cfg.n_threads, cfg.use_vulkan)?;
        return Ok(Some(SttBackend::Transcribe(engine)));
    }
    Ok(None)
}

enum SessionExit {
    Stopped,
    Reload(VoiceConfig),
    RestartDevice(Option<String>),
    Shutdown,
}

#[allow(clippy::too_many_arguments)]
fn run_worker(
    mut cfg: VoiceConfig,
    hub: SteeringHub,
    rx: mpsc::Receiver<VoiceCmd>,
    ui: Arc<RwLock<VoiceUiState>>,
    listening: Arc<AtomicBool>,
    confirm_intercept: Arc<AtomicBool>,
    confirm_text: Arc<RwLock<String>>,
    corrector: ContextSpeechCorrector,
) {
    let mut backend = match load_stt_backend(&cfg) {
        Ok(b) => {
            update_ui_model_status(&cfg, &b, None, &ui);
            b
        }
        Err(e) => {
            update_ui_model_status(&cfg, &None, Some(e.to_string()), &ui);
            None
        }
    };
    let mut want_listen = cfg.enabled && cfg.always_listening;

    loop {
        if want_listen {
            match run_listening_session(
                &cfg,
                &mut backend,
                &hub,
                &rx,
                &ui,
                &listening,
                &confirm_intercept,
                &confirm_text,
                &corrector,
            ) {
                SessionExit::Stopped => want_listen = false,
                SessionExit::Shutdown => return,
                SessionExit::Reload(new_cfg) => {
                    cfg = new_cfg;
                    backend = match load_stt_backend(&cfg) {
                        Ok(b) => {
                            update_ui_model_status(&cfg, &b, None, &ui);
                            b
                        }
                        Err(e) => {
                            update_ui_model_status(&cfg, &None, Some(e.to_string()), &ui);
                            None
                        }
                    };
                    want_listen = false;
                }
                SessionExit::RestartDevice(dev) => {
                    cfg.input_device = dev;
                    want_listen = true;
                }
            }
            continue;
        }

        match rx.recv() {
            Ok(VoiceCmd::Shutdown) | Err(_) => return,
            Ok(VoiceCmd::StartListening) => want_listen = true,
            Ok(VoiceCmd::StopListening) => want_listen = false,
            Ok(VoiceCmd::SetDevice(dev)) => cfg.input_device = dev,
            Ok(VoiceCmd::Reload(new_cfg)) => {
                cfg = new_cfg;
                backend = match load_stt_backend(&cfg) {
                    Ok(b) => {
                        update_ui_model_status(&cfg, &b, None, &ui);
                        b
                    }
                    Err(e) => {
                        update_ui_model_status(&cfg, &None, Some(e.to_string()), &ui);
                        None
                    }
                };
            }
        }
    }
}

fn update_ui_model_status(
    cfg: &VoiceConfig,
    backend: &Option<SttBackend>,
    err: Option<String>,
    ui: &Arc<RwLock<VoiceUiState>>,
) {
    let mut st = ui.write();
    if let Ok(dev) = select_input_device(cfg.input_device.as_deref())
        && let Ok(name) = dev.name()
    {
        st.mic_name = name;
    }
    st.last_error = err;
    match backend {
        Some(SttBackend::TinyAsr(_)) => {
            st.ready = true;
            st.backend_label = format!("TinyASR v{}", TinyAsrModels::library_version());
        }
        Some(SttBackend::Transcribe(eng)) => {
            st.ready = true;
            st.backend_label = format!("{} ({})", eng.model_label(), eng.version());
        }
        None => {
            st.ready = false;
            st.backend_label = "Speech model not installed".to_string();
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn run_listening_session(
    cfg: &VoiceConfig,
    backend: &mut Option<SttBackend>,
    hub: &SteeringHub,
    rx: &mpsc::Receiver<VoiceCmd>,
    ui: &Arc<RwLock<VoiceUiState>>,
    listening: &Arc<AtomicBool>,
    confirm_intercept: &Arc<AtomicBool>,
    confirm_text: &Arc<RwLock<String>>,
    corrector: &ContextSpeechCorrector,
) -> SessionExit {
    let Ok((stream, audio_rx, mut resampler)) = open_audio_stream(cfg, ui) else {
        return SessionExit::Stopped;
    };

    let mut vad = SimpleVad::new(cfg.vad_silence_ms.max(300), 32);
    listening.store(true, Ordering::Release);
    ui.write().listening = true;

    let exit = match backend {
        Some(SttBackend::TinyAsr(models)) => {
            let mut session = TinyAsrSession::new(models, "en").ok();
            loop {
                if let Some(exit) = poll_cmds(rx, |is_stop| {
                    if let Some(s) = session.take() {
                        if is_stop {
                            for ev in s.finish() {
                                handle_asr_event(
                                    ev,
                                    hub,
                                    ui,
                                    confirm_intercept,
                                    confirm_text,
                                    corrector,
                                );
                            }
                        }
                    }
                }) {
                    break exit;
                }
                let deadline = Instant::now() + Duration::from_millis(25);
                while Instant::now() < deadline {
                    let Ok(chunk) = audio_rx.try_recv() else {
                        break;
                    };
                    let pcm16k = resampler.push_interleaved(&chunk);
                    if pcm16k.is_empty() {
                        continue;
                    }
                    let (_voiced, rms, _ended) = vad.process(&pcm16k);
                    ui.write().rms_level = rms;
                    if let Some(sess) = session.as_mut() {
                        for ev in sess.push_samples(&pcm16k) {
                            handle_asr_event(
                                ev,
                                hub,
                                ui,
                                confirm_intercept,
                                confirm_text,
                                corrector,
                            );
                        }
                    }
                }
                std::thread::sleep(Duration::from_millis(16));
            }
        }
        Some(SttBackend::Transcribe(eng)) => {
            let _ = eng.begin_stream();
            loop {
                if let Some(exit) = poll_cmds(rx, |is_stop| {
                    if is_stop
                        && let Ok(final_text) = eng.finalize()
                        && !final_text.trim().is_empty()
                    {
                        commit_text(
                            &final_text,
                            hub,
                            ui,
                            confirm_intercept,
                            confirm_text,
                            corrector,
                        );
                    }
                }) {
                    break exit;
                }
                let deadline = Instant::now() + Duration::from_millis(25);
                while Instant::now() < deadline {
                    let Ok(chunk) = audio_rx.try_recv() else {
                        break;
                    };
                    let pcm16k = resampler.push_interleaved(&chunk);
                    if pcm16k.is_empty() {
                        continue;
                    }
                    let (voiced, rms, ended) = vad.process(&pcm16k);
                    ui.write().rms_level = rms;
                    if let Ok(partial) = eng.feed_voiced(&pcm16k, voiced)
                        && !partial.trim().is_empty()
                    {
                        if confirm_intercept.load(Ordering::Acquire) {
                            *confirm_text.write() = partial.clone();
                        }
                        ui.write().partial_transcript = partial;
                    }
                    if ended {
                        if let Ok(final_text) = eng.finalize()
                            && !final_text.trim().is_empty()
                        {
                            commit_text(
                                &final_text,
                                hub,
                                ui,
                                confirm_intercept,
                                confirm_text,
                                corrector,
                            );
                        }
                        let _ = eng.begin_stream();
                    }
                }
                std::thread::sleep(Duration::from_millis(16));
            }
        }
        None => loop {
            if let Some(exit) = poll_cmds(rx, |_| {}) {
                break exit;
            }
            while let Ok(chunk) = audio_rx.try_recv() {
                let pcm16k = resampler.push_interleaved(&chunk);
                if !pcm16k.is_empty() {
                    let (_voiced, rms, _ended) = vad.process(&pcm16k);
                    ui.write().rms_level = rms;
                }
            }
            std::thread::sleep(Duration::from_millis(16));
        },
    };

    drop(stream);
    listening.store(false, Ordering::Release);
    ui.write().listening = false;
    exit
}

fn poll_cmds(rx: &mpsc::Receiver<VoiceCmd>, mut on_exit: impl FnMut(bool)) -> Option<SessionExit> {
    while let Ok(cmd) = rx.try_recv() {
        match cmd {
            VoiceCmd::Shutdown => {
                on_exit(false);
                return Some(SessionExit::Shutdown);
            }
            VoiceCmd::StopListening => {
                on_exit(true);
                return Some(SessionExit::Stopped);
            }
            VoiceCmd::Reload(new_cfg) => {
                on_exit(false);
                return Some(SessionExit::Reload(new_cfg));
            }
            VoiceCmd::SetDevice(dev) => {
                on_exit(false);
                return Some(SessionExit::RestartDevice(dev));
            }
            VoiceCmd::StartListening => {}
        }
    }
    None
}

fn open_audio_stream(
    cfg: &VoiceConfig,
    ui: &Arc<RwLock<VoiceUiState>>,
) -> Result<(cpal::Stream, mpsc::Receiver<Vec<f32>>, Resampler16k)> {
    let device = select_input_device(cfg.input_device.as_deref())?;
    let mic_name = device.name().unwrap_or_else(|_| "Microphone".to_string());
    let stream_cfg = device.default_input_config()?;
    let src_rate = stream_cfg.sample_rate().0;
    let channels = stream_cfg.channels() as usize;

    let (tx, rx) = mpsc::channel::<Vec<f32>>();
    let cpal_cfg: cpal::StreamConfig = stream_cfg.clone().into();
    let err_fn = |err| tracing::warn!("cpal input error: {err}");

    let stream = match stream_cfg.sample_format() {
        cpal::SampleFormat::F32 => device.build_input_stream(
            &cpal_cfg,
            move |data: &[f32], _| {
                let _ = tx.send(data.to_vec());
            },
            err_fn,
            None,
        )?,
        cpal::SampleFormat::I16 => device.build_input_stream(
            &cpal_cfg,
            move |data: &[i16], _| {
                let _ = tx.send(data.iter().map(|&s| s as f32 / 32768.0).collect());
            },
            err_fn,
            None,
        )?,
        cpal::SampleFormat::U16 => device.build_input_stream(
            &cpal_cfg,
            move |data: &[u16], _| {
                let _ = tx.send(
                    data.iter()
                        .map(|&s| (s as f32 - 32768.0) / 32768.0)
                        .collect(),
                );
            },
            err_fn,
            None,
        )?,
        other => return Err(anyhow!("unsupported sample format: {other:?}")),
    };
    stream.play()?;

    let mut st = ui.write();
    st.mic_name = mic_name;
    st.last_error = None;
    Ok((stream, rx, Resampler16k::new(src_rate, channels)))
}

fn commit_text(
    text: &str,
    hub: &SteeringHub,
    ui: &Arc<RwLock<VoiceUiState>>,
    confirm_intercept: &Arc<AtomicBool>,
    confirm_text: &Arc<RwLock<String>>,
    corrector: &ContextSpeechCorrector,
) {
    let outcome = corrector.correct(text);
    let final_text = outcome.corrected;
    {
        let mut st = ui.write();
        st.partial_transcript.clear();
        st.last_heard = final_text.clone();
    }
    if confirm_intercept.load(Ordering::Acquire) {
        *confirm_text.write() = final_text;
    } else if !final_text.trim().is_empty() {
        let words = final_text.split_whitespace().count();
        hub.send(SteerEvent::voice_final(final_text, words));
    }
}

fn handle_asr_event(
    ev: AsrEvent,
    hub: &SteeringHub,
    ui: &Arc<RwLock<VoiceUiState>>,
    confirm_intercept: &Arc<AtomicBool>,
    confirm_text: &Arc<RwLock<String>>,
    corrector: &ContextSpeechCorrector,
) {
    match ev {
        AsrEvent::Partial(text) => {
            if confirm_intercept.load(Ordering::Acquire) {
                *confirm_text.write() = text.clone();
            }
            ui.write().partial_transcript = text;
        }
        AsrEvent::Commit(text) | AsrEvent::Replace(text) => {
            commit_text(&text, hub, ui, confirm_intercept, confirm_text, corrector);
        }
        AsrEvent::Eou { .. } => {}
    }
}
