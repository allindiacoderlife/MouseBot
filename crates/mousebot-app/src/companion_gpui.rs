//! Native Windows GPUI + Liquid Glass Companion UI.

mod settings;
mod sidebar;
mod timeline;
mod welcome;

use std::sync::Arc;
use std::sync::atomic::Ordering;
use std::time::Duration;

use gpui_liquid_glass::{
    ActionButton, ButtonStyle, Mode, Notice, Palette, Placement, Settings, WindowConfig,
    appearance,
    components::{col, row},
    gpui::{
        assets::IconName as Icon,
        component::input::{InputEvent, InputState},
        prelude::*,
        *,
    },
    surfaces::toolbar,
};
use mousebot_agent::LiveStatus;
use mousebot_core::{AppConfig, ProviderKind, RunTrace, SteerEvent, Uuid};
use mousebot_providers::{
    ProviderStatus,
    discovery::{fallback_models, probe_all_providers},
    test_byok_connection,
};
use mousebot_voice::{IncrementalWordSteerer, SteerDecision, VoiceUiState};

use crate::companion::{ActiveTab, AppDeps, SpeechModel, list_input_devices, welcome_marker};

type UiTask = Box<dyn FnOnce(&mut GpuiCompanion, &mut Context<GpuiCompanion>) + Send>;

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum HotkeyTarget {
    Mic,
    Prompt,
}

pub(crate) struct GpuiCompanion {
    pub(super) deps: Arc<AppDeps>,
    pub(super) ui_tx: tokio::sync::mpsc::UnboundedSender<UiTask>,
    pub(super) tab: ActiveTab,
    pub(super) settings_page: usize,
    pub(super) setup_page: Option<usize>,
    pub(super) details: bool,
    pub(super) selected_run_id: Option<String>,

    // Inputs
    pub(super) goal_input: Entity<InputState>,
    pub(super) model_input: Entity<InputState>,
    pub(super) openai_key_input: Entity<InputState>,
    pub(super) openai_url_input: Entity<InputState>,
    pub(super) anthropic_key_input: Entity<InputState>,
    pub(super) anthropic_url_input: Entity<InputState>,
    pub(super) gemini_key_input: Entity<InputState>,
    pub(super) gemini_url_input: Entity<InputState>,
    pub(super) ollama_url_input: Entity<InputState>,
    pub(super) llamacpp_url_input: Entity<InputState>,
    pub(super) account_name_input: Entity<InputState>,

    // Scroll handles
    pub(super) timeline_scroll: ScrollHandle,
    pub(super) settings_scroll: ScrollHandle,

    // Voice & steering
    pub(super) live_word_steer: bool,
    pub(super) text_steerer: IncrementalWordSteerer,
    pub(super) text_session: u64,
    pub(super) speech_model: SpeechModel,
    pub(super) speech_installed: bool,

    // Cached snapshots
    pub(super) cfg_snapshot: AppConfig,
    pub(super) live_status: LiveStatus,
    pub(super) voice_ui: VoiceUiState,
    pub(super) input_devices: Vec<String>,
    pub(super) runs: Vec<RunTrace>,
    pub(super) providers: Vec<ProviderStatus>,
    pub(super) discovering_providers: bool,
    pub(super) discovery_version: u64,

    // Transient UI state
    pub(super) toast: Notice,
    pub(super) cli_startup: Option<String>,
    pub(super) active_lens_label: Option<String>,
    pub(super) recording_hotkey: Option<HotkeyTarget>,
    pub(super) hotkey_error: Option<String>,
    pub(super) byok_testing: bool,
    pub(super) byok_test_status: Option<(bool, String)>,
    pub(super) network_checking: bool,
    pub(super) network_summary: Option<String>,
    pub(super) update_status: String,
    pub(super) checking: bool,
    pub(super) connecting: Option<ProviderKind>,
    pub(super) signout_confirm: Option<ProviderKind>,
    pub(super) adding_account: Option<ProviderKind>,
    pub(super) remove_confirm: bool,
    pub(super) connection_note: Option<String>,
    pub(super) installing: Option<u8>,
    pub(super) setup_error: Option<String>,
    pub(super) status_message: Option<String>,
    pub(super) hwnd_raw: isize,
}

pub fn run(deps: Arc<AppDeps>) {
    let config = WindowConfig {
        initial_size: (1160., 740.),
        min_size: (820., 540.),
        custom_titlebar: false,
    };
    gpui_liquid_glass::run_with_config("MouseBot", Settings::default(), config, move |w, cx| {
        appearance::set_mode(Mode::Dark, w, cx);
        gpui_liquid_glass::Tuning {
            optics: gpui_liquid_glass::Optics {
                refraction: 1.00,
                blur: 3.00,
                highlights: 1.00,
                dispersion: 1.00,
            },
            dynamics: gpui_liquid_glass::Dynamics {
                stiffness: 1.00,
                damping: 1.00,
            },
        }
        .apply(cx);
        GpuiCompanion::new(deps, w, cx)
    });
}

impl GpuiCompanion {
    fn new(deps: Arc<AppDeps>, w: &mut Window, cx: &mut Context<Self>) -> Self {
        let cfg = deps.config.read().clone();
        let stride = cfg.voice.steer_word_stride;
        let speech_model = SpeechModel::from_path(&cfg.voice.stt_model_path);
        let speech_installed = speech_model.installed_path().is_some();
        let (ui_tx, mut ui_rx) = tokio::sync::mpsc::unbounded_channel::<UiTask>();

        let hwnd_raw = active_mousebot_hwnd();
        if hwnd_raw != 0 {
            crate::companion::apply_window_icon_to_hwnd(hwnd_raw);
            if deps.start_in_background && crate::notch::tray_ready() {
                hide_hwnd(hwnd_raw);
            }
        }

        // Intercept close (X / Alt+F4) to hide to tray when close_to_tray && tray_ready.
        let entity = cx.entity().clone();
        w.on_window_should_close(cx, move |_w, cx| {
            let (hide, hwnd) = {
                let s = entity.read(cx);
                (s.hide_to_tray(crate::notch::tray_ready()), s.hwnd_raw)
            };
            if hide {
                if hwnd != 0 {
                    hide_hwnd(hwnd);
                }
                false
            } else {
                true
            }
        });

        let goal_input =
            cx.new(|cx| InputState::new(w, cx).placeholder("What would you like to do?"));
        let model_input = cx.new(|cx| InputState::new(w, cx).default_value(cfg.model.clone()));
        let api = cfg.api();
        let openai_key_input = cx.new(|cx| {
            InputState::new(w, cx)
                .masked(true)
                .placeholder("sk-...")
                .default_value(api.openai_api_key.clone())
        });
        let openai_url_input = cx.new(|cx| {
            InputState::new(w, cx)
                .placeholder("https://api.openai.com/v1")
                .default_value(api.openai_base_url.clone())
        });
        let anthropic_key_input = cx.new(|cx| {
            InputState::new(w, cx)
                .masked(true)
                .placeholder("sk-ant-...")
                .default_value(api.anthropic_api_key.clone())
        });
        let anthropic_url_input = cx.new(|cx| {
            InputState::new(w, cx)
                .placeholder("https://api.anthropic.com")
                .default_value(api.anthropic_base_url.clone())
        });
        let gemini_key_input = cx.new(|cx| {
            InputState::new(w, cx)
                .masked(true)
                .placeholder("AIza...")
                .default_value(api.gemini_api_key.clone())
        });
        let gemini_url_input = cx.new(|cx| {
            InputState::new(w, cx)
                .placeholder("https://generativelanguage.googleapis.com")
                .default_value(api.gemini_base_url.clone())
        });
        let ollama_url_input = cx.new(|cx| {
            InputState::new(w, cx)
                .placeholder("http://127.0.0.1:11434/v1")
                .default_value(api.ollama_base_url.clone())
        });
        let llamacpp_url_input = cx.new(|cx| {
            InputState::new(w, cx)
                .placeholder("http://127.0.0.1:8080/v1")
                .default_value(api.llamacpp_base_url.clone())
        });
        let account_name_input = cx.new(|cx| InputState::new(w, cx).placeholder("Account name"));

        // Subscribe to goal_input Enter/Change
        cx.subscribe_in(&goal_input, w, |this, _, ev: &InputEvent, w, cx| match ev {
            InputEvent::Change => this.handle_goal_changed(cx),
            InputEvent::PressEnter { .. } => this.submit_goal(w, cx),
            _ => {}
        })
        .detach();

        // Subscribe to model/byok blur -> save
        for input in [
            &model_input,
            &openai_key_input,
            &openai_url_input,
            &anthropic_key_input,
            &anthropic_url_input,
            &gemini_key_input,
            &gemini_url_input,
            &ollama_url_input,
            &llamacpp_url_input,
        ] {
            cx.subscribe_in(input, w, |this, _, ev: &InputEvent, _, cx| {
                if matches!(ev, InputEvent::Blur | InputEvent::PressEnter { .. }) {
                    this.commit_config(true, cx);
                }
            })
            .detach();
        }

        // Drain tokio -> GPUI tasks cleanly
        cx.spawn(async move |view, cx| {
            while let Some(task) = ui_rx.recv().await {
                let _ = view.update(cx, |this, cx| {
                    task(this, cx);
                    cx.notify();
                });
            }
        })
        .detach();

        // Background audio device enumeration
        {
            let tx = ui_tx.clone();
            deps.runtime.spawn(async move {
                if let Ok(devs) = tokio::task::spawn_blocking(list_input_devices).await {
                    let _ = tx.send(Box::new(move |s, _| {
                        s.input_devices = devs;
                    }));
                }
            });
        }

        // Initial provider probe (fast then live)
        {
            let tx = ui_tx.clone();
            deps.runtime.spawn(async move {
                let quick = probe_all_providers(false).await;
                let _ = tx.send(Box::new(move |s, _| {
                    if s.discovery_version == 0 {
                        s.providers = quick;
                        s.discovering_providers = false;
                    }
                }));
                let live = probe_all_providers(true).await;
                let _ = tx.send(Box::new(move |s, _| {
                    if s.discovery_version == 0 {
                        s.providers = live;
                    }
                }));
            });
        }

        // TraceStore reactive subscription
        {
            let tx = ui_tx.clone();
            let deps_t = Arc::clone(&deps);
            deps.runtime.spawn(async move {
                let mut rx = deps_t.harness.traces.subscribe();
                while !matches!(
                    rx.recv().await,
                    Err(tokio::sync::broadcast::error::RecvError::Closed)
                ) {
                    while rx.try_recv().is_ok() {}
                    let _ = tx.send(Box::new(|s, _| s.sync_from_live()));
                }
            });
        }

        // Lightweight 120ms heartbeat for tray open, quit, voice/agent updates
        {
            let deps_p = Arc::clone(&deps);
            cx.spawn(async move |view, cx| {
                let mut was_active = false;
                let mut was_running = false;
                let mut voice_state = None;
                loop {
                    cx.background_executor()
                        .timer(Duration::from_millis(120))
                        .await;
                    if deps_p.quit_signal.load(Ordering::SeqCst) {
                        let _ = cx.update(|cx| cx.quit());
                        break;
                    }
                    let running = deps_p.harness.status().running;
                    let listening = deps_p.voice.is_listening();
                    let open_req = deps_p.open_companion_signal.swap(false, Ordering::SeqCst)
                        | deps_p.instance.open_requested();
                    if (running || listening) && !was_active {
                        crate::notch::wake();
                    }
                    let pulse_voice = deps_p.voice.ui_state();
                    let next = (pulse_voice.ready, pulse_voice.last_error.clone());
                    let voice_changed = voice_state.as_ref() != Some(&next);
                    voice_state = Some(next);
                    if running || listening || was_active || open_req || voice_changed {
                        let status = deps_p.harness.status();
                        let _ = view.update(cx, |this, cx| {
                            if open_req && this.hwnd_raw != 0 {
                                show_hwnd(this.hwnd_raw);
                                cx.activate(true);
                            }
                            this.live_status = status;
                            this.voice_ui = pulse_voice;
                            if !running && was_running {
                                this.sync_from_live();
                            }
                            cx.notify();
                        });
                    }
                    was_active = running || listening;
                    was_running = running;
                }
            })
            .detach();
        }

        Self {
            cli_startup: deps.harness.providers.startup_status_for(&cfg.provider),
            live_status: deps.harness.status(),
            voice_ui: deps.voice.ui_state(),
            runs: deps.harness.traces.runs(),
            deps,
            ui_tx,
            tab: ActiveTab::Timeline,
            settings_page: 0,
            setup_page: (!welcome_marker().is_file()).then_some(0),
            details: false,
            selected_run_id: None,
            goal_input,
            model_input,
            openai_key_input,
            openai_url_input,
            anthropic_key_input,
            anthropic_url_input,
            gemini_key_input,
            gemini_url_input,
            ollama_url_input,
            llamacpp_url_input,
            account_name_input,
            timeline_scroll: ScrollHandle::new(),
            settings_scroll: ScrollHandle::new(),
            live_word_steer: true,
            text_steerer: IncrementalWordSteerer::new(stride),
            text_session: mousebot_voice::next_session(),
            speech_model,
            speech_installed,
            cfg_snapshot: cfg,
            input_devices: Vec::new(),
            providers: Vec::new(),
            discovering_providers: true,
            discovery_version: 0,
            toast: Notice::default(),
            active_lens_label: None,
            recording_hotkey: None,
            hotkey_error: None,
            byok_testing: false,
            byok_test_status: None,
            network_checking: false,
            network_summary: None,
            update_status: "Automatic updates enabled".into(),
            checking: false,
            connecting: None,
            signout_confirm: None,
            adding_account: None,
            remove_confirm: false,
            connection_note: None,
            installing: None,
            setup_error: None,
            status_message: None,
            hwnd_raw,
        }
    }

    pub(super) fn hide_to_tray(&self, tray_ready: bool) -> bool {
        self.cfg_snapshot.close_to_tray && tray_ready
    }

    pub(super) fn sync_from_live(&mut self) {
        let prior = self.runs.last().map(|r| r.run_id.clone());
        self.live_status = self.deps.harness.status();
        self.voice_ui = self.deps.voice.ui_state();
        self.runs = self.deps.harness.traces.runs();
        self.cli_startup = self
            .deps
            .harness
            .providers
            .startup_status_for(&self.cfg_snapshot.provider);
        self.active_lens_label = self.deps.harness.lens.current().map(|sel| {
            let win = if sel.window_title.is_empty() {
                "selected region".to_string()
            } else {
                crate::companion::truncate(&sel.window_title, 28)
            };
            format!("Dive Lens ({:?}) · {}", sel.mode, win)
        });
        let latest = self.runs.last().map(|r| r.run_id.clone());
        if latest != prior {
            self.selected_run_id = latest;
        }
    }

    pub(super) fn handle_goal_changed(&mut self, cx: &mut Context<Self>) {
        let txt = self.goal_input.read(cx).value().to_string();
        if txt.trim().is_empty() {
            self.text_steerer.reset();
            self.text_session = mousebot_voice::next_session();
            return;
        }
        if !self.live_word_steer {
            return;
        }
        if let SteerDecision::EmitPartial {
            full,
            delta,
            word_count,
            ..
        } = self.text_steerer.on_partial(&txt, true)
        {
            self.deps.hub.send(
                SteerEvent::text_partial(full, delta, word_count).in_session(self.text_session),
            );
        }
    }

    pub(super) fn submit_goal(&mut self, w: &mut Window, cx: &mut Context<Self>) {
        let raw = self.goal_input.read(cx).value().trim().to_string();
        if raw.is_empty() {
            return;
        }
        if let SteerDecision::Finalize {
            full, word_count, ..
        } = self.text_steerer.on_final(&raw)
        {
            self.deps
                .hub
                .send(SteerEvent::text_final(full, word_count).in_session(self.text_session));
        }
        self.tab = ActiveTab::Timeline;
        self.text_session = mousebot_voice::next_session();
        self.goal_input.update(cx, |i, cx| i.set_value("", w, cx));
        cx.notify();
    }

    pub(super) fn toggle_voice(&mut self, cx: &mut Context<Self>) {
        if !self.voice_ui.ready {
            if let Some(ref err) = self.voice_ui.last_error {
                self.toast.error(err.clone());
            } else {
                self.toast
                    .done("Install a local speech model in Settings → Voice first.");
            }
            self.tab = ActiveTab::Models;
            self.settings_page = 1;
            cx.notify();
            return;
        }
        self.deps.voice.toggle_listening();
        self.voice_ui = self.deps.voice.ui_state();
        cx.notify();
    }

    pub(super) fn stop_active(&mut self, cx: &mut Context<Self>) {
        let _ = mousebot_cursor::emergency_release_all_inputs();
        self.deps.harness.lens.clear();
        self.deps.hub.request_cancel();
        self.deps.voice.stop_listening();
        crate::notch::wake();
        self.voice_ui = self.deps.voice.ui_state();
        self.toast.done("Stopped execution and muted microphone");
        cx.notify();
    }

    pub(super) fn clear_lens(&mut self, cx: &mut Context<Self>) {
        self.deps.harness.lens.clear();
        self.active_lens_label = None;
        self.toast.done("Cleared Dive Lens selection");
        cx.notify();
    }

    pub(super) fn copy_text(&mut self, text: &str, label: &str, cx: &mut Context<Self>) {
        cx.write_to_clipboard(ClipboardItem::new_string(text.to_string()));
        self.toast.done(format!("Copied {label}"));
        cx.notify();
    }

    pub(super) fn commit_config(&mut self, quiet: bool, cx: &mut Context<Self>) {
        let model = self.model_input.read(cx).value().trim().to_string();
        if !model.is_empty() {
            self.cfg_snapshot.model = model;
        }
        self.cfg_snapshot.normalize_model_variant();
        self.cfg_snapshot.save_model();
        let oa_k = self.openai_key_input.read(cx).value().trim().to_string();
        let oa_u = self.openai_url_input.read(cx).value().trim().to_string();
        let an_k = self.anthropic_key_input.read(cx).value().trim().to_string();
        let an_u = self.anthropic_url_input.read(cx).value().trim().to_string();
        let ge_k = self.gemini_key_input.read(cx).value().trim().to_string();
        let ge_u = self.gemini_url_input.read(cx).value().trim().to_string();
        let ol_u = self.ollama_url_input.read(cx).value().trim().to_string();
        let lc_u = self.llamacpp_url_input.read(cx).value().trim().to_string();
        {
            let api = self
                .cfg_snapshot
                .accounts
                .iter_mut()
                .find(|a| a.kind.is_byok() && a.kind == self.cfg_snapshot.provider && a.selected)
                .map_or(&mut self.cfg_snapshot.byok, |a| &mut a.api);
            api.openai_api_key = oa_k;
            api.openai_base_url = oa_u;
            api.anthropic_api_key = an_k;
            api.anthropic_base_url = an_u;
            api.gemini_api_key = ge_k;
            api.gemini_base_url = ge_u;
            api.ollama_base_url = ol_u;
            api.llamacpp_base_url = lc_u;
        }
        {
            let account = self.cfg_snapshot.account_id(&self.cfg_snapshot.provider);
            self.deps
                .harness
                .providers
                .for_account(account)
                .invalidate_readiness(&self.cfg_snapshot.provider);
            let mut guard = self.deps.config.write();
            *guard = self.cfg_snapshot.clone();
            let _ = self.cfg_snapshot.save();
            crate::notch::wake();
        }
        if !quiet {
            self.toast.done("Settings saved");
        }
        cx.notify();
    }

    pub(super) fn prewarm_selected_provider(&self) {
        let cfg = self.cfg_snapshot.clone();
        let engine = self
            .deps
            .harness
            .providers
            .for_account(cfg.account_id(&cfg.provider));
        self.deps.runtime.spawn(async move {
            let _ = engine
                .warm_up_session(
                    cfg.provider,
                    &cfg.model,
                    cfg.reasoning_effort,
                    mousebot_agent::system_prompt(),
                )
                .await;
        });
    }

    pub(super) fn reset_session(&self) {
        let p = self.cfg_snapshot.provider.clone();
        let id = self.cfg_snapshot.account_id(&p);
        let engine = self.deps.harness.providers.for_account(id);
        self.deps.runtime.spawn(async move {
            engine.disconnect(&p).await;
        });
    }

    pub(super) fn choose_account(
        &mut self,
        kind: ProviderKind,
        id: Option<Uuid>,
        w: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let fallback = fallback_models(&kind)
            .first()
            .map(|m| m.id.clone())
            .unwrap_or_default();
        self.cfg_snapshot.select_account(kind, id, &fallback);
        let m = self.cfg_snapshot.model.clone();
        let api = self.cfg_snapshot.api();
        self.model_input.update(cx, |i, cx| i.set_value(m, w, cx));
        self.openai_key_input
            .update(cx, |i, cx| i.set_value(api.openai_api_key.clone(), w, cx));
        self.openai_url_input
            .update(cx, |i, cx| i.set_value(api.openai_base_url.clone(), w, cx));
        self.anthropic_key_input.update(cx, |i, cx| {
            i.set_value(api.anthropic_api_key.clone(), w, cx)
        });
        self.anthropic_url_input.update(cx, |i, cx| {
            i.set_value(api.anthropic_base_url.clone(), w, cx)
        });
        self.gemini_key_input
            .update(cx, |i, cx| i.set_value(api.gemini_api_key.clone(), w, cx));
        self.gemini_url_input
            .update(cx, |i, cx| i.set_value(api.gemini_base_url.clone(), w, cx));
        self.ollama_url_input
            .update(cx, |i, cx| i.set_value(api.ollama_base_url.clone(), w, cx));
        self.llamacpp_url_input.update(cx, |i, cx| {
            i.set_value(api.llamacpp_base_url.clone(), w, cx)
        });
        self.signout_confirm = None;
        self.remove_confirm = false;
        self.connection_note = None;
        self.commit_config(true, cx);
        self.prewarm_selected_provider();
    }

    pub(super) fn trigger_provider_discovery(&mut self, live: bool, cx: &mut Context<Self>) {
        if self.discovering_providers {
            return;
        }
        self.discovering_providers = true;
        self.discovery_version += 1;
        let ver = self.discovery_version;
        let tx = self.ui_tx.clone();
        self.deps.runtime.spawn(async move {
            let list = probe_all_providers(live).await;
            let _ = tx.send(Box::new(move |s, _| {
                if s.discovery_version == ver {
                    s.providers = list;
                    s.discovering_providers = false;
                }
            }));
        });
        cx.notify();
    }

    pub(super) fn check_network_now(&mut self, cx: &mut Context<Self>) {
        if self.network_checking {
            return;
        }
        self.network_checking = true;
        let harness = self.deps.harness.clone();
        let cfg = self.cfg_snapshot.clone();
        let tx = self.ui_tx.clone();
        self.deps.runtime.spawn(async move {
            let snap = harness.refresh_network_status(&cfg, true).await;
            crate::notch::wake();
            let summary = match &snap.status {
                mousebot_core::NetworkStatus::Healthy { rtt_ms } => {
                    format!("Online · {} ms", rtt_ms)
                }
                mousebot_core::NetworkStatus::Degraded {
                    rtt_ms, loss_pct, ..
                } => {
                    format!("Slow network · {} ms ({}% loss)", rtt_ms, loss_pct)
                }
                mousebot_core::NetworkStatus::Offline { .. } => {
                    "Offline · no internet reachability".into()
                }
                mousebot_core::NetworkStatus::Unknown => "Not checked".into(),
            };
            let _ = tx.send(Box::new(move |s, _| {
                s.network_checking = false;
                s.network_summary = Some(summary);
                s.sync_from_live();
            }));
        });
        cx.notify();
    }

    pub(super) fn clear_memory(&mut self, cx: &mut Context<Self>) {
        let store = mousebot_core::MemoryStore::new_default();
        match store.clear_all() {
            Ok(_) => {
                self.deps.new_session_signal.store(true, Ordering::SeqCst);
                self.toast
                    .done("Cleared saved memory and started fresh session");
            }
            Err(e) => {
                self.toast.error(format!("Could not clear memory: {e:#}"));
            }
        }
        cx.notify();
    }

    pub(super) fn select_microphone(&mut self, dev: Option<String>, cx: &mut Context<Self>) {
        self.cfg_snapshot.voice.input_device = dev.clone();
        self.deps.voice.set_input_device(dev);
        crate::notch::wake();
        self.voice_ui = self.deps.voice.ui_state();
        self.commit_config(true, cx);
    }

    pub(super) fn refresh_microphones(&mut self, cx: &mut Context<Self>) {
        let tx = self.ui_tx.clone();
        self.deps.runtime.spawn(async move {
            if let Ok(devs) = tokio::task::spawn_blocking(list_input_devices).await {
                let _ = tx.send(Box::new(move |s, _| s.input_devices = devs));
            }
        });
        cx.notify();
    }

    pub(super) fn choose_speech_model(&mut self, model: SpeechModel, cx: &mut Context<Self>) {
        if self.installing.is_some() || model == self.speech_model {
            return;
        }
        self.speech_model = model;
        self.setup_error = None;
        let path = model.installed_path();
        self.speech_installed = path.is_some();
        if let Some(path) = path {
            self.cfg_snapshot.voice.stt_model_path = path;
            self.activate_speech_model("active", cx);
        } else {
            cx.notify();
        }
    }

    pub(super) fn activate_speech_model(&mut self, status: &str, cx: &mut Context<Self>) {
        let label = self.speech_model.label();
        self.cfg_snapshot.voice.enabled = true;
        self.speech_installed = true;
        self.commit_config(true, cx);
        self.deps.voice.reload(self.cfg_snapshot.voice.clone());
        self.voice_ui.last_error = None;
        self.voice_ui.backend_label = format!("Loading {label}…");
        self.toast.done(format!("{label} {status}"));
        cx.notify();
    }

    pub(super) fn install_voice(&mut self, cx: &mut Context<Self>) {
        if self.installing.is_some() {
            return;
        }
        let model = self.speech_model;
        let dll_path = std::path::Path::new(&self.cfg_snapshot.voice.transcribe_dll_path);
        let vad_path = std::path::Path::new(&self.cfg_snapshot.voice.vad_model_path);
        let dll_supports_cohere2 = self
            .cfg_snapshot
            .voice
            .transcribe_dll_path
            .contains("voice-0.6")
            || self.voice_ui.backend_label.contains("0.6.");
        let runtime_ready = dll_path.is_file()
            && vad_path.is_file()
            && (model != SpeechModel::Cohere2Nano || dll_supports_cohere2);
        self.installing = Some(0);
        self.setup_error = None;
        let tx = self.ui_tx.clone();
        self.deps.runtime.spawn(async move {
            let tx_prog = tx.clone();
            let result = if runtime_ready {
                crate::install::download_model(model, move |percent| {
                    let _ = tx_prog.send(Box::new(move |s, _| s.installing = Some(percent)));
                })
                .await
                .map(|model_path| (None, Some(model_path)))
            } else {
                async {
                    crate::dependencies::speech_runtime().await?;
                    let dir = crate::install::folder()?;
                    crate::install::download(&dir, model, move |percent| {
                        let _ = tx_prog.send(Box::new(move |s, _| s.installing = Some(percent)));
                    })
                    .await?;
                    Ok::<_, anyhow::Error>((Some(dir), None))
                }
                .await
            };
            let _ = tx.send(Box::new(move |s, cx| {
                s.installing = None;
                match result {
                    Ok((Some(dir), _)) => {
                        crate::install::configure(&mut s.cfg_snapshot.voice, &dir, model);
                        s.activate_speech_model("installed and active", cx);
                    }
                    Ok((None, Some(model_path))) => {
                        s.cfg_snapshot.voice.stt_model_path =
                            model_path.to_string_lossy().into_owned();
                        s.activate_speech_model("installed and active", cx);
                    }
                    Ok((None, None)) => {}
                    Err(e) => {
                        s.setup_error = Some(format!("{e:#}"));
                    }
                }
            }));
        });
        cx.notify();
    }

    pub(super) fn check_updates(&mut self, cx: &mut Context<Self>) {
        if self.checking {
            return;
        }
        self.checking = true;
        let tx = self.ui_tx.clone();
        self.deps.runtime.spawn(async move {
            let res = crate::updates::check().await;
            let _ = tx.send(Box::new(move |s, _| {
                s.checking = false;
                s.update_status = res.unwrap_or_else(|e| format!("Check failed · {e}"));
            }));
        });
        cx.notify();
    }

    pub(super) fn restart_for_update(&mut self, cx: &mut Context<Self>) {
        if self.deps.harness.status().running
            || self.deps.voice.is_listening()
            || self.connecting.is_some()
            || self.installing.is_some()
        {
            return;
        }
        crate::updates::restart();
        cx.quit();
    }

    pub(super) fn connect_provider(
        &mut self,
        kind: ProviderKind,
        installed: bool,
        logout: bool,
        cx: &mut Context<Self>,
    ) {
        if self.connecting.is_some() || self.deps.harness.status().running {
            return;
        }
        if logout && self.signout_confirm.as_ref() != Some(&kind) {
            self.signout_confirm = Some(kind.clone());
            self.connection_note = Some(format!("Sign out of {}?", kind.short_name()));
            cx.notify();
            return;
        }
        self.signout_confirm = None;
        self.discovery_version += 1;
        self.discovering_providers = false;
        let id = self.cfg_snapshot.account_id(&kind);
        let engine = self.deps.harness.providers.for_account(id);
        self.connecting = Some(kind.clone());
        let tx = self.ui_tx.clone();
        self.deps.runtime.spawn(async move {
            engine.disconnect(&kind).await;
            let result = crate::dependencies::setup(&kind, installed, id, logout).await;
            engine.disconnect(&kind).await;
            let list = probe_all_providers(false).await;
            let _ = tx.send(Box::new(move |s, cx| {
                s.connecting = None;
                s.providers = list;
                if result.is_ok() && installed {
                    s.reset_session();
                }
                s.connection_note = match result {
                    Ok(_) if installed && !logout => {
                        s.prewarm_selected_provider();
                        s.trigger_provider_discovery(true, cx);
                        None
                    }
                    other => Some(other.unwrap_or_else(|e| format!("{e:#}"))),
                };
            }));
        });
        cx.notify();
    }

    pub(super) fn test_current_byok(&mut self, cx: &mut Context<Self>) {
        if self.byok_testing {
            return;
        }
        self.commit_config(true, cx);
        self.byok_testing = true;
        self.byok_test_status = None;
        let kind = self.cfg_snapshot.provider.clone();
        let byok = self.cfg_snapshot.api().clone();
        let model = self.cfg_snapshot.model.clone();
        let tx = self.ui_tx.clone();
        self.deps.runtime.spawn(async move {
            let res = test_byok_connection(&kind, &byok, &model).await;
            let _ = tx.send(Box::new(move |s, _| {
                s.byok_testing = false;
                s.byok_test_status = Some(match res {
                    Ok(msg) => (true, msg),
                    Err(e) => (false, format!("{e:#}")),
                });
            }));
        });
        cx.notify();
    }

    pub(super) fn finish_setup(&mut self, settings: bool, cx: &mut Context<Self>) {
        let path = welcome_marker();
        if let Some(parent) = path.parent() {
            let _ = std::fs::create_dir_all(parent);
        }
        let _ = std::fs::write(path, "1");
        self.setup_page = None;
        self.tab = if settings {
            ActiveTab::Models
        } else {
            ActiveTab::Timeline
        };
        self.settings_page = 0;
        cx.notify();
    }

    pub(super) fn start_recording_hotkey(&mut self, target: HotkeyTarget, cx: &mut Context<Self>) {
        self.recording_hotkey = if self.recording_hotkey == Some(target) {
            None
        } else {
            Some(target)
        };
        self.hotkey_error = None;
        cx.notify();
    }

    fn handle_key_down(&mut self, e: &KeyDownEvent, w: &mut Window, cx: &mut Context<Self>) {
        let Some(target) = self.recording_hotkey else {
            return;
        };
        let key_str = e.keystroke.key.as_str();
        if key_str == "escape" {
            self.recording_hotkey = None;
            self.hotkey_error = None;
            w.prevent_default();
            cx.stop_propagation();
            cx.notify();
            return;
        }
        if matches!(key_str, "control" | "shift" | "alt" | "platform") {
            return;
        }
        let mut parts = Vec::new();
        if e.keystroke.modifiers.control {
            parts.push("Ctrl");
        }
        if e.keystroke.modifiers.alt {
            parts.push("Alt");
        }
        if e.keystroke.modifiers.shift {
            parts.push("Shift");
        }
        if parts.is_empty() {
            self.hotkey_error = Some("Include Ctrl, Alt, or Shift".into());
            cx.notify();
            return;
        }
        let key_up = key_str.to_uppercase();
        let combo = format!("{}+{}", parts.join("+"), key_up);
        let res = match target {
            HotkeyTarget::Mic => {
                crate::notch::rebind(&self.cfg_snapshot.hotkeys.toggle_notch, &combo)
            }
            HotkeyTarget::Prompt => {
                crate::notch::rebind_quick_prompt(&self.cfg_snapshot.hotkeys.quick_prompt, &combo)
            }
        };
        match res {
            Ok(()) => {
                match target {
                    HotkeyTarget::Mic => self.cfg_snapshot.hotkeys.toggle_notch = combo,
                    HotkeyTarget::Prompt => self.cfg_snapshot.hotkeys.quick_prompt = combo,
                }
                self.recording_hotkey = None;
                self.hotkey_error = None;
                self.commit_config(false, cx);
            }
            Err(err) => {
                self.hotkey_error = Some(err.to_string());
                cx.notify();
            }
        }
        w.prevent_default();
        cx.stop_propagation();
    }
}

impl Render for GpuiCompanion {
    fn render(&mut self, w: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let p = Palette::get(cx);
        let notice = self
            .toast
            .layer(Placement::Bottom, w, cx, |this| &mut this.toast);

        let root_content = if let Some(page) = self.setup_page {
            welcome::render_welcome(self, page, p, w, cx).into_any_element()
        } else {
            let main_area = match self.tab {
                ActiveTab::Timeline | ActiveTab::Tests => {
                    timeline::render_timeline(self, p, w, cx).into_any_element()
                }
                ActiveTab::Models => settings::render_settings(self, p, w, cx).into_any_element(),
            };

            let show_floating_toolbar = self.tab == ActiveTab::Timeline;
            let floating_bar = show_floating_toolbar.then(|| {
                let voice_lbl = if self.voice_ui.listening {
                    "Mic On"
                } else {
                    "Mic"
                };
                toolbar(p)
                    .child(
                        ActionButton::new(
                            "glass-voice",
                            voice_lbl,
                            cx.listener(|this, _, _, cx| this.toggle_voice(cx)),
                        )
                        .icon(Icon::Mic)
                        .style(if self.voice_ui.listening {
                            ButtonStyle::Filled
                        } else {
                            ButtonStyle::Plain
                        }),
                    )
                    .child(
                        ActionButton::new(
                            "glass-prompt",
                            "Prompt",
                            cx.listener(|_, _, _, _| crate::notch::open_quick_prompt_window()),
                        )
                        .style(ButtonStyle::Plain),
                    )
                    .child(
                        ActionButton::new(
                            "glass-notch",
                            "Notch",
                            cx.listener(|_, _, _, _| crate::notch::wake()),
                        )
                        .style(ButtonStyle::Filled),
                    )
            });

            row()
                .size_full()
                .relative()
                .bg(rgb(0x060608))
                .p(px(10.))
                .gap(px(10.))
                .child(sidebar::render_sidebar(self, p, w, cx))
                .child(
                    col()
                        .flex_1()
                        .min_w(px(0.))
                        .h_full()
                        .relative()
                        .child(main_area)
                        .when_some(floating_bar, |d, bar| {
                            d.child(div().absolute().top(px(8.)).right(px(12.)).child(bar))
                        }),
                )
                .into_any_element()
        };

        div()
            .size_full()
            .relative()
            .on_key_down(cx.listener(Self::handle_key_down))
            .child(root_content)
            .children(notice)
    }
}

pub(super) fn mousebot_logo(size_px: f32) -> impl IntoElement {
    static LOGO: std::sync::OnceLock<Arc<Image>> = std::sync::OnceLock::new();
    let image = Arc::clone(LOGO.get_or_init(|| {
        Arc::new(Image::from_bytes(
            ImageFormat::Png,
            include_bytes!("../../../assets/cursor.png").to_vec(),
        ))
    }));
    img(ImageSource::Image(image)).size(px(size_px))
}

fn active_mousebot_hwnd() -> isize {
    use windows::Win32::UI::WindowsAndMessaging::FindWindowW;
    use windows::core::{PCWSTR, w};
    unsafe {
        FindWindowW(PCWSTR::null(), w!("MouseBot"))
            .map(|h| h.0 as isize)
            .unwrap_or(0)
    }
}

fn hide_hwnd(hwnd: isize) {
    use windows::Win32::Foundation::HWND;
    use windows::Win32::UI::WindowsAndMessaging::{SW_HIDE, ShowWindow};
    unsafe {
        let _ = ShowWindow(HWND(hwnd as *mut _), SW_HIDE);
    }
}

fn show_hwnd(hwnd: isize) {
    use windows::Win32::Foundation::HWND;
    use windows::Win32::UI::WindowsAndMessaging::{SW_SHOW, SetForegroundWindow, ShowWindow};
    unsafe {
        let h = HWND(hwnd as *mut _);
        let _ = ShowWindow(h, SW_SHOW);
        let _ = SetForegroundWindow(h);
    }
}
