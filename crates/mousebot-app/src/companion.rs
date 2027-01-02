mod accounts;
use mousebot_agent::{
    AgentHarness, LiveStatus, TestCaseResult, TestMode, run_sandbox_deterministic_tests,
    run_test_case,
};
pub(crate) use mousebot_core::SpeechModel;
use mousebot_core::{
    AppConfig, NotchMode, ProviderKind, ReasoningEffort, RunTrace, SteerEvent, SteeringHub,
    TraceEventKind,
};
use mousebot_providers::{
    ModelInfo, ProviderStatus, discovery::fallback_models, probe_all_providers,
    test_byok_connection,
};
pub(crate) use mousebot_voice::list_input_devices;
use mousebot_voice::{IncrementalWordSteerer, SteerDecision, VoiceEngine, VoiceUiState};
use parking_lot::RwLock;
use rune::{
    App, AppHandle, AppSpec, CloseResponse, Color, ColorScheme, Cx, El, Icon, Key, KeyEvent,
    ScrollSpec, TextEdit, Titlebar, Tx, col, el, icon, row, text,
};
use rune_kit::{Button, ButtonVariant, ControlSize, Kit, SegmentedControl, TextInput};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;
mod settings;
mod sidebar;
mod tests_pane;
mod theme;
mod timeline;
mod titlebar;
mod welcome;
mod widgets;

use settings::*;
use sidebar::*;
use theme::*;
use timeline::*;
use titlebar::*;
pub(crate) use welcome::welcome_marker;
use welcome::*;
use widgets::*;
pub(crate) use widgets::{self_mic_matches, short_model, truncate};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ActiveTab {
    Timeline,
    Models,
    Tests,
}

pub struct AppDeps {
    pub harness: AgentHarness,
    pub voice: VoiceEngine,
    pub hub: SteeringHub,
    pub config: Arc<RwLock<AppConfig>>,
    pub runtime: tokio::runtime::Handle,
    pub open_companion_signal: Arc<AtomicBool>,
    pub quit_signal: Arc<AtomicBool>,
    pub instance: Arc<crate::instance::Instance>,
    pub new_session_signal: Arc<AtomicBool>,
    pub start_in_background: bool,
}

pub struct CompanionState {
    pub(super) deps: Option<Arc<AppDeps>>,
    pub(super) app_handle: Option<AppHandle<CompanionState>>,

    pub(super) tab: ActiveTab,
    pub(super) goal_edit: TextEdit,
    pub(super) custom_test_edit: TextEdit,
    pub(super) model_edit: TextEdit,
    pub(super) hotkey_edit: TextEdit,
    pub(super) openai_key_edit: TextEdit,
    pub(super) openai_url_edit: TextEdit,
    pub(super) anthropic_key_edit: TextEdit,
    pub(super) anthropic_url_edit: TextEdit,
    pub(super) gemini_key_edit: TextEdit,
    pub(super) gemini_url_edit: TextEdit,

    pub(super) recording_hotkey: bool,
    pub(super) hotkey_error: Option<String>,
    pub(super) byok_testing: bool,
    pub(super) byok_test_status: Option<(bool, String)>,
    pub(super) network_checking: bool,
    pub(super) network_summary: Option<String>,
    pub(super) cli_startup: Option<String>,
    pub(super) active_lens_label: Option<String>,
    /// Speech model picked in Settings. It becomes active once its file is installed.
    pub(super) speech_model: SpeechModel,
    pub(super) speech_installed: bool,

    pub(super) live_word_steer: bool,
    pub(super) text_steerer: IncrementalWordSteerer,
    pub(super) text_session: u64,
    pub(super) selected_run_id: Option<String>,
    pub(super) details: bool,
    pub(super) settings_page: usize,
    pub(super) update_status: String,
    pub(super) checking: bool,
    pub(super) connecting: Option<ProviderKind>,
    pub(super) signout_confirm: Option<ProviderKind>,
    pub(super) logging_out: bool,
    pub(super) account_name: TextEdit,
    pub(super) adding_account: Option<ProviderKind>,
    pub(super) remove_confirm: bool,
    pub(super) discovery_version: u64,
    pub(super) connection_note: Option<String>,
    pub(super) installing: Option<u8>,
    pub(super) setup_error: Option<String>,
    pub(super) setup_page: Option<usize>,
    pub(super) intro_seconds: f32,
    pub(super) toast: Option<String>,

    // Cached snapshots updated from background events / sync tick
    pub(super) cfg_snapshot: AppConfig,
    pub(super) live_status: LiveStatus,
    pub(super) voice_ui: VoiceUiState,
    pub(super) input_devices: Vec<String>,
    pub(super) runs: Vec<RunTrace>,
    pub(super) providers: Vec<ProviderStatus>,
    pub(super) discovering_providers: bool,
    pub(super) test_results: Vec<TestCaseResult>,
    pub(super) test_running: bool,
    pub(super) effort_menu_open: bool,
    pub(super) glass: rusty_glass::Stage,
}

impl CompanionState {
    pub(super) fn from_deps(deps: Arc<AppDeps>, handle: Option<AppHandle<CompanionState>>) -> Self {
        let cfg = deps.config.read().clone();
        let stride = cfg.voice.steer_word_stride;
        Self {
            tab: ActiveTab::Timeline,
            goal_edit: TextEdit::new(""),
            custom_test_edit: TextEdit::new("Open Calculator and compute 57 * 8"),
            model_edit: TextEdit::new(&cfg.model),
            hotkey_edit: TextEdit::new(&cfg.hotkeys.toggle_notch),
            openai_key_edit: TextEdit::new(&cfg.api().openai_api_key),
            openai_url_edit: TextEdit::new(&cfg.api().openai_base_url),
            anthropic_key_edit: TextEdit::new(&cfg.api().anthropic_api_key),
            anthropic_url_edit: TextEdit::new(&cfg.api().anthropic_base_url),
            gemini_key_edit: TextEdit::new(&cfg.api().gemini_api_key),
            gemini_url_edit: TextEdit::new(&cfg.api().gemini_base_url),
            recording_hotkey: false,
            hotkey_error: None,
            byok_testing: false,
            byok_test_status: None,
            network_checking: false,
            network_summary: None,
            cli_startup: deps.harness.providers.startup_status_for(&cfg.provider),
            active_lens_label: None,
            speech_model: SpeechModel::from_path(&cfg.voice.stt_model_path),
            speech_installed: SpeechModel::from_path(&cfg.voice.stt_model_path)
                .installed_path()
                .is_some(),
            live_word_steer: true,
            text_session: mousebot_voice::next_session(),
            text_steerer: IncrementalWordSteerer::new(stride),
            details: false,
            settings_page: 0,
            update_status: "Automatic updates enabled".into(),
            checking: false,
            connecting: None,
            signout_confirm: None,
            logging_out: false,
            account_name: TextEdit::new(""),
            adding_account: None,
            remove_confirm: false,
            discovery_version: 0,
            connection_note: None,
            installing: None,
            setup_error: None,
            setup_page: (!welcome_marker().is_file()).then_some(0),
            intro_seconds: 0.,
            selected_run_id: None,
            toast: None,
            live_status: deps.harness.status(),
            voice_ui: deps.voice.ui_state(),
            input_devices: Vec::new(),
            runs: deps.harness.traces.runs(),
            providers: Vec::new(),
            discovering_providers: true,
            test_results: Vec::new(),
            test_running: false,
            effort_menu_open: false,
            glass: rusty_glass::Stage::default(),
            cfg_snapshot: cfg,
            deps: Some(deps),
            app_handle: handle,
        }
    }

    /// Demo / preview state used for headless `--snap` visual verification.
    pub fn preview_demo() -> Self {
        let cfg = AppConfig::default();
        let mut demo_run = RunTrace::new(
            "open youtube and go to mrbeast",
            "antigravity",
            "gemini-helium",
            "low",
        );
        demo_run.events.push(
            mousebot_core::TraceEvent::new(
                0,
                TraceEventKind::DomSnapshot,
                "Initial UIA DOM (42 nodes)",
                "WIN: \"Calculator\" (ApplicationFrameHost.exe)\ne8 text \"Display is 456\" @(1706,533)\ne19 btn \"Clear\" @(1784,727) [inv]",
            )
            .with_duration(64),
        );
        demo_run.events.push(mousebot_core::TraceEvent::new(
            1,
            TraceEventKind::WordSteer,
            "Live 3-Word Steer (6 words)",
            "Full: \"open youtube and go to mrbeast\" | New: \"go to mrbeast\"",
        ));
        demo_run.events.push(
            mousebot_core::TraceEvent::new(
                1,
                TraceEventKind::ModelThought,
                "Plan Thought",
                "Open MrBeast channel videos directly via fast-path URL.",
            )
            .with_duration(1820),
        );
        demo_run.events.push(
            mousebot_core::TraceEvent::new(1, TraceEventKind::ToolCall, "Tool: open_url", "")
                .with_tool(
                    "open_url",
                    serde_json::json!({ "url": "https://www.youtube.com/@MrBeast/videos" }),
                ),
        );
        demo_run.events.push(
            mousebot_core::TraceEvent::new(
                1,
                TraceEventKind::ToolResult,
                "Opening youtube.com/@MrBeast (485ms)",
                "Opened URL https://www.youtube.com/@MrBeast/videos",
            )
            .with_duration(485),
        );
        demo_run.events.push(
            mousebot_core::TraceEvent::new(
                2,
                TraceEventKind::DomChangeSteer,
                "Live UIA DOM Change",
                "~ window changed: \"Main: MrBeast - YouTube\" (Dia.exe)\n+ e25 text \"MrBeast, verified\"\n+ e26 text \"@MrBeast\"",
            )
            .with_duration(88),
        );
        demo_run.events.push(
            mousebot_core::TraceEvent::new(
                2,
                TraceEventKind::RunCompleted,
                "Done",
                "Opened YouTube and navigated to MrBeast's channel videos.",
            )
            .with_duration(6420),
        );
        demo_run.total_ms = Some(6420);
        demo_run.success = Some(true);
        let rid = demo_run.run_id.clone();

        Self {
            deps: None,
            app_handle: None,
            tab: ActiveTab::Timeline,
            goal_edit: TextEdit::new(""),
            custom_test_edit: TextEdit::new("Open Calculator and compute 57 * 8"),
            model_edit: TextEdit::new(&cfg.model),
            hotkey_edit: TextEdit::new(&cfg.hotkeys.toggle_notch),
            openai_key_edit: TextEdit::new(""),
            openai_url_edit: TextEdit::new(""),
            anthropic_key_edit: TextEdit::new(""),
            anthropic_url_edit: TextEdit::new(""),
            gemini_key_edit: TextEdit::new(""),
            gemini_url_edit: TextEdit::new(""),
            recording_hotkey: false,
            hotkey_error: None,
            byok_testing: false,
            byok_test_status: None,
            network_checking: false,
            network_summary: Some("Online Â· 24 ms".into()),
            cli_startup: None,
            active_lens_label: None,
            speech_model: SpeechModel::Moonshine,
            speech_installed: true,
            live_word_steer: true,
            text_session: mousebot_voice::next_session(),
            text_steerer: IncrementalWordSteerer::new(3),
            details: false,
            settings_page: 0,
            update_status: "Automatic updates enabled".into(),
            checking: false,
            connecting: None,
            signout_confirm: None,
            logging_out: false,
            account_name: TextEdit::new(""),
            adding_account: None,
            remove_confirm: false,
            discovery_version: 0,
            connection_note: None,
            installing: None,
            setup_error: None,
            setup_page: None,
            intro_seconds: 3.,
            selected_run_id: Some(rid.clone()),
            toast: None,
            live_status: LiveStatus {
                running: false,
                step: 2,
                goal: "open youtube and go to mrbeast".into(),
                status_text: "Ready Â· Moonshine Medium Streaming Â· Alt+Shift+Space".into(),
                last_run_id: None,
                thinking_text: "Open MrBeast channel videos directly via fast-path URL.".into(),
                tool_text: "Opening youtube.com/@MrBeast (485ms)".into(),
                tool_history: vec!["Opening youtube.com/@MrBeast (485ms)".into()],
                output_text: "Opened YouTube and navigated to MrBeast's channel videos.".into(),
                output_updated_at: None,
                ..LiveStatus::default()
            },
            voice_ui: VoiceUiState {
                ready: true,
                listening: true,
                mic_name: "Microphone (Brio 105)".into(),
                backend_label: "Cohere Transcribe 2 Nano (0.6.0)".into(),
                last_heard: "open youtube and go to mrbeast".into(),
                rms_level: 0.012,
                ..Default::default()
            },
            input_devices: vec![
                "Microphone (Brio 105)".into(),
                "Microphone Array (Intel Smart Sound Technology)".into(),
            ],
            runs: vec![demo_run],
            providers: vec![
                ProviderStatus {
                    kind: ProviderKind::Antigravity,
                    id: "antigravity".into(),
                    label: "Antigravity (agy acp)".into(),
                    short_label: "Antigravity".into(),
                    command: "agy".into(),
                    installed: true,
                    signed_in: Some(true),
                    account_email: None,
                    executable_path: Some(r"C:\Users\alish\AppData\Local\agy\bin\agy.EXE".into()),
                    protocol: "acp-stdio (warm)".into(),
                    login_command: "agy acp --login".into(),
                    supports_effort: true,
                    effort_levels: vec!["low".into(), "medium".into(), "high".into(), "xhigh".into()],
                    supports_vision: true,
                    models: vec![
                        ModelInfo {
                            id: "gemini-helium".into(),
                            name: "Gemini Helium".into(),
                            description: "Ultra-fast default".into(),
                            supported_efforts: vec!["low".into(), "medium".into(), "high".into(), "xhigh".into()],
                        },
                        ModelInfo {
                            id: "gemini-4-neon".into(),
                            name: "Gemini Neon".into(),
                            description: "Balanced reasoning".into(),
                            supported_efforts: vec!["low".into(), "medium".into(), "high".into(), "xhigh".into()],
                        },
                        ModelInfo {
                            id: "gemini-4-carbon".into(),
                            name: "Gemini Carbon".into(),
                            description: "Deep reasoning".into(),
                            supported_efforts: vec!["low".into(), "medium".into(), "high".into()],
                        },
                    ],
                    source: "live-acp".into(),
                },
                ProviderStatus {
                    kind: ProviderKind::Codex,
                    id: "codex".into(),
                    label: "OpenAI Codex".into(),
                    short_label: "Codex".into(),
                    command: "codex".into(),
                    installed: true,
                    signed_in: Some(true),
                    account_email: None,
                    executable_path: Some(r"C:\Users\alish\AppData\Roaming\npm\codex.cmd".into()),
                    protocol: "codex exec".into(),
                    login_command: "codex login".into(),
                    supports_effort: true,
                    effort_levels: vec!["low".into(), "medium".into(), "high".into(), "xhigh".into()],
                    supports_vision: true,
                    models: vec![ModelInfo {
                        id: "gpt-6.3-astra".into(),
                        name: "GPT-6.3-Astra".into(),
                        description: "OpenAI Codex flagship".into(),
                        supported_efforts: vec!["low".into(), "medium".into(), "high".into(), "xhigh".into()],
                    }],
                    source: "live-rpc".into(),
                },
                ProviderStatus {
                    kind: ProviderKind::Claude,
                    id: "claude".into(),
                    label: "Claude Code".into(),
                    short_label: "Claude".into(),
                    command: "claude".into(),
                    installed: true,
                    signed_in: Some(true),
                    account_email: None,
                    executable_path: Some(r"C:\Users\alish\AppData\Roaming\npm\claude.cmd".into()),
                    protocol: "stream-json".into(),
                    login_command: "claude auth login".into(),
                    supports_effort: true,
                    effort_levels: vec!["low".into(), "medium".into(), "high".into()],
                    supports_vision: true,
                    models: vec![ModelInfo {
                        id: "sonnet".into(),
                        name: "Claude Sonnet".into(),
                        description: "Fast Claude model".into(),
                        supported_efforts: vec!["low".into(), "medium".into(), "high".into()],
                    }],
                    source: "catalog".into(),
                },
            ],
            discovering_providers: false,
            test_results: vec![
                TestCaseResult {
                    name: "Live Calculator (57 * 8 = 456)".into(),
                    mode: TestMode::Live,
                    passed: true,
                    steps: 2,
                    duration_ms: 11720,
                    details: "Batched Clear + 57*8 + Enter, verified Display is 456 via UIA DOM.".into(),
                    run_id: Some(rid.clone()),
                },
                TestCaseResult {
                    name: "3-Word Mid-Flight Voice Steer (YouTube -> MrBeast)".into(),
                    mode: TestMode::Live,
                    passed: true,
                    steps: 3,
                    duration_ms: 16610,
                    details: "Steered mid-flight after 1.2s; Chromium UIA woke Dia.exe and navigated to @MrBeast/videos.".into(),
                    run_id: Some(rid.clone()),
                },
            ],
            test_running: false,
            effort_menu_open: false,
            glass: rusty_glass::Stage::default(),
            cfg_snapshot: cfg,
        }
    }

    pub(super) fn sync_from_live(&mut self) {
        let Some(ref deps) = self.deps else { return };
        let prior = self.runs.last().map(|r| r.run_id.clone());
        self.live_status = deps.harness.status();
        self.voice_ui = deps.voice.ui_state();
        self.runs = deps.harness.traces.runs();
        self.cli_startup = deps
            .harness
            .providers
            .startup_status_for(&self.cfg_snapshot.provider);
        self.active_lens_label = deps.harness.lens.current().map(|sel| {
            let win = if sel.window_title.is_empty() {
                "selected region".to_string()
            } else {
                truncate(&sel.window_title, 28)
            };
            format!("Dive Lens ({:?}) Â· {}", sel.mode, win)
        });
        if self.selected_run_id.is_none()
            || self.live_status.running
            || self.runs.last().map(|r| &r.run_id) != prior.as_ref()
        {
            if let Some(last) = self.runs.last() {
                self.selected_run_id = Some(last.run_id.clone());
            }
        }
    }

    pub(super) fn copy_text(&mut self, payload: &str, label: &str) {
        match arboard::Clipboard::new().and_then(|mut cb| cb.set_text(payload.to_string())) {
            Ok(_) => self.toast = Some(format!("Copied {} to clipboard", label)),
            Err(e) => self.toast = Some(format!("Clipboard error: {}", e)),
        }
    }

    pub(super) fn handle_goal_changed(&mut self) {
        if self.goal_edit.text.trim().is_empty() {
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
        } = self.text_steerer.on_partial(&self.goal_edit.text, true)
        {
            if let Some(deps) = &self.deps {
                deps.hub.send(
                    SteerEvent::text_partial(full, delta, word_count).in_session(self.text_session),
                );
            }
        }
    }

    pub(super) fn submit_goal(&mut self) {
        let raw = self.goal_edit.text.trim();
        if raw.is_empty() {
            return;
        }
        if let SteerDecision::Finalize {
            full, word_count, ..
        } = self.text_steerer.on_final(raw)
        {
            if let Some(deps) = &self.deps {
                deps.hub
                    .send(SteerEvent::text_final(full, word_count).in_session(self.text_session));
            }
        }
        self.tab = ActiveTab::Timeline;
        self.text_session = mousebot_voice::next_session();
        self.goal_edit = TextEdit::new("");
    }

    pub(super) fn finish_setup(&mut self, settings: bool) {
        let path = welcome_marker();
        if let Err(err) =
            std::fs::create_dir_all(path.parent().unwrap()).and_then(|_| std::fs::write(path, "1"))
        {
            self.toast = Some(format!("Could not remember setup: {err}"));
        }
        self.setup_page = None;
        self.tab = if settings {
            ActiveTab::Models
        } else {
            ActiveTab::Timeline
        };
        self.settings_page = 0;
    }

    pub(super) fn connect_provider(&mut self, kind: ProviderKind, installed: bool, logout: bool) {
        let (Some(deps), Some(handle)) = (self.deps.clone(), self.app_handle.clone()) else {
            return;
        };
        if self.connecting.is_some() || deps.harness.status().running {
            return;
        }
        if logout && self.signout_confirm.as_ref() != Some(&kind) {
            self.signout_confirm = Some(kind.clone());
            self.connection_note = Some(if self.cfg_snapshot.account(&kind).is_none() {
                format!(
                    "Sign out of the shared {} CLI? This affects other apps using it.",
                    kind.short_name()
                )
            } else {
                format!("Sign out of this {} account?", kind.short_name())
            });
            return;
        }
        self.signout_confirm = None;
        self.logging_out = logout;
        self.discovery_version += 1;
        self.discovering_providers = false;
        self.connection_note = if kind == ProviderKind::Pi {
            Some("Use /login or /logout in Pi, then close the terminal.".into())
        } else {
            None
        };
        let id = self.cfg_snapshot.account_id(&kind);
        let engine = deps.harness.providers.for_account(id);
        self.connecting = Some(kind.clone());
        let onboarding = self.setup_page.is_some();
        deps.runtime.spawn(async move {
            engine.disconnect(&kind).await;
            let result = crate::dependencies::setup(&kind, installed, id, logout).await;
            engine.disconnect(&kind).await;
            let list = probe_all_providers(false).await;
            handle.update(move |s, _| {
                s.connecting = None;
                s.logging_out = false;
                s.providers = list;
                if result.is_ok() && installed {
                    s.reset_session();
                }
                if onboarding && result.is_ok() && s.setup_page.is_some() {
                    if s.providers.iter().any(|p| p.kind == kind && p.installed) {
                        s.choose_account(kind, id);
                    }
                }
                s.connection_note = match result {
                    Ok(_) if installed && !logout => {
                        s.prewarm_selected_provider();
                        s.trigger_provider_discovery(true);
                        None
                    }
                    other => Some(other.unwrap_or_else(|e| format!("{e:#}"))),
                };
            });
        });
    }

    pub(super) fn check_updates(&mut self) {
        let (Some(deps), Some(handle)) = (self.deps.clone(), self.app_handle.clone()) else {
            return;
        };
        if self.checking {
            return;
        }
        self.checking = true;
        deps.runtime.spawn(async move {
            let result = crate::updates::check().await;
            handle.update(move |s, _| {
                s.checking = false;
                s.update_status = result.unwrap_or_else(|e| format!("Check failed Â· {e}"));
            });
        });
    }

    pub(super) fn restart_for_update(&mut self) {
        if let (Some(deps), Some(app)) = (&self.deps, &self.app_handle) {
            if deps.harness.status().running
                || deps.voice.is_listening()
                || self.test_running
                || self.connecting.is_some()
                || self.installing.is_some()
            {
                return;
            }
            crate::updates::restart();
            app.quit();
        }
    }

    /// Switch the recognition language. A model that is not on disk yet only offers its download.
    pub(super) fn choose_speech_model(&mut self, model: SpeechModel) {
        if self.installing.is_some() || model == self.speech_model {
            return;
        }
        self.speech_model = model;
        self.setup_error = None;
        let path = model.installed_path();
        self.speech_installed = path.is_some();
        if let Some(path) = path {
            self.cfg_snapshot.voice.stt_model_path = path;
            self.activate_speech_model("active");
        }
    }

    pub(super) fn activate_speech_model(&mut self, status: &str) {
        let label = self.speech_model.label();
        self.cfg_snapshot.voice.enabled = true;
        self.speech_installed = true;
        self.commit_config(true);
        if let Some(d) = &self.deps {
            d.voice.reload(self.cfg_snapshot.voice.clone());
            self.voice_ui.last_error = None;
            self.voice_ui.backend_label = format!("Loading {label}â€¦");
        }
        self.toast = Some(format!("{label} {status}"));
    }

    pub(super) fn install_voice(&mut self) {
        let (Some(deps), Some(handle)) = (self.deps.clone(), self.app_handle.clone()) else {
            return;
        };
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
        deps.runtime.spawn(async move {
            let result = if runtime_ready {
                let p = crate::install::download_model(model, |percent| {
                    handle.update(move |s, _| {
                        s.installing = Some(percent);
                    });
                })
                .await;
                p.map(|model_path| (None, Some(model_path)))
            } else {
                async {
                    crate::dependencies::speech_runtime().await?;
                    let dir = crate::install::folder()?;
                    crate::install::download(&dir, model, |percent| {
                        handle.update(move |s, _| {
                            s.installing = Some(percent);
                        });
                    })
                    .await?;
                    Ok::<_, anyhow::Error>((Some(dir), None))
                }
                .await
            };
            handle.update(move |s, _| {
                s.installing = None;
                match result {
                    Ok((Some(dir), _)) => {
                        crate::install::configure(&mut s.cfg_snapshot.voice, &dir, model);
                        s.activate_speech_model("installed and active");
                    }
                    Ok((None, Some(model_path))) => {
                        s.cfg_snapshot.voice.stt_model_path =
                            model_path.to_string_lossy().into_owned();
                        s.activate_speech_model("installed and active");
                    }
                    Ok((None, None)) => {}
                    Err(e) => s.setup_error = Some(format!("{e:#}")),
                }
            });
        });
    }

    pub(super) fn test_current_byok(&mut self) {
        let (Some(deps), Some(handle)) = (self.deps.clone(), self.app_handle.clone()) else {
            return;
        };
        if self.byok_testing {
            return;
        }
        self.commit_config(true);
        let kind = self.cfg_snapshot.provider.clone();
        let byok = self.cfg_snapshot.api().clone();
        let model = self.cfg_snapshot.model.clone();
        self.byok_testing = true;
        self.byok_test_status = None;
        deps.runtime.spawn(async move {
            let res = test_byok_connection(&kind, &byok, &model).await;
            handle.update(move |s, _| {
                s.byok_testing = false;
                match res {
                    Ok(msg) => {
                        s.byok_test_status = Some((true, msg.clone()));
                        s.toast = Some(msg);
                    }
                    Err(e) => {
                        let emsg = format!("{e:#}");
                        s.byok_test_status = Some((false, emsg.clone()));
                        s.toast = Some(emsg);
                    }
                }
            });
        });
    }

    pub(super) fn start_recording_hotkey(&mut self) {
        self.recording_hotkey = !self.recording_hotkey;
        self.hotkey_error = None;
        if self.recording_hotkey {
            self.toast = Some("Press your new shortcut combination (Esc to cancel)".into());
        }
    }

    pub(super) fn apply_recorded_hotkey(&mut self, chord: String) {
        self.recording_hotkey = false;
        self.hotkey_error = None;
        if self.deps.is_some() {
            if let Err(e) = crate::notch::rebind(&self.cfg_snapshot.hotkeys.toggle_notch, &chord) {
                let msg = e.to_string();
                self.hotkey_error = Some(msg.clone());
                self.toast = Some(msg);
                return;
            }
        }
        self.cfg_snapshot.hotkeys.toggle_notch = chord.clone();
        self.hotkey_edit = TextEdit::new(&chord);
        self.commit_config(true);
        self.toast = Some(format!("Shortcut updated Â· {}", chord));
    }

    pub(super) fn prewarm_selected_provider(&self) {
        let Some(ref deps) = self.deps else { return };
        let providers = deps
            .harness
            .providers
            .for_account(self.cfg_snapshot.account_id(&self.cfg_snapshot.provider));
        let kind = self.cfg_snapshot.provider.clone();
        let model = self.cfg_snapshot.model.clone();
        let effort = self.cfg_snapshot.reasoning_effort;
        deps.runtime.spawn(async move {
            let _ = providers
                .warm_up_session(kind, &model, effort, mousebot_agent::system_prompt())
                .await;
        });
    }

    pub(super) fn toggle_voice(&mut self) {
        if !self.voice_ui.ready {
            self.tab = ActiveTab::Models;
            self.settings_page = 1;
            return;
        }
        if let Some(ref deps) = self.deps {
            deps.voice.toggle_listening();
            crate::notch::wake();
            self.voice_ui = deps.voice.ui_state();
        }
    }

    pub(super) fn select_microphone(&mut self, device: Option<String>) {
        self.cfg_snapshot.voice.input_device = device.clone();
        if let Some(ref deps) = self.deps {
            deps.voice.set_input_device(device.clone());
            crate::notch::wake();
            self.voice_ui = deps.voice.ui_state();
        }
        self.commit_config(true);
        self.toast = Some(format!(
            "Microphone Â· {}",
            device.as_deref().unwrap_or("System default")
        ));
    }

    pub(super) fn refresh_microphones(&mut self) {
        self.input_devices = list_input_devices();
        self.toast = Some(format!("Found {} microphone(s)", self.input_devices.len()));
    }

    pub(super) fn stop_active(&mut self) {
        if let Some(ref deps) = self.deps {
            let _ = mousebot_cursor::emergency_release_all_inputs();
            deps.harness.lens.clear();
            deps.hub.request_cancel();
            deps.voice.stop_listening();
            crate::notch::wake();
            self.toast = Some("Stopped execution and muted microphone".into());
        }
    }

    pub(super) fn clear_memory(&mut self) {
        let store = mousebot_core::MemoryStore::new_default();
        match store.clear_all() {
            Ok(_) => {
                if let Some(ref deps) = self.deps {
                    deps.new_session_signal.store(true, Ordering::SeqCst);
                }
                self.toast =
                    Some("Cleared saved memory, scratchpad, session log, and recent tabs".into());
            }
            Err(e) => {
                self.toast = Some(format!("Could not clear memory: {e:#}"));
            }
        }
    }

    pub(super) fn clear_lens(&mut self) {
        if let Some(ref deps) = self.deps {
            deps.harness.lens.clear();
        }
        self.active_lens_label = None;
        self.toast = Some("Cleared Dive Lens selection".into());
    }

    pub(super) fn check_network_now(&mut self) {
        let (Some(deps), Some(handle)) = (self.deps.clone(), self.app_handle.clone()) else {
            return;
        };
        if self.network_checking {
            return;
        }
        self.network_checking = true;
        let cfg = self.cfg_snapshot.clone();
        let rt = deps.runtime.clone();
        rt.spawn(async move {
            let snap = deps.harness.refresh_network_status(&cfg, true).await;
            crate::notch::wake();
            let summary = match &snap.status {
                mousebot_core::NetworkStatus::Healthy { rtt_ms } => {
                    format!("Online Â· {} ms", rtt_ms)
                }
                mousebot_core::NetworkStatus::Degraded {
                    rtt_ms, loss_pct, ..
                } => {
                    format!("Slow network Â· {} ms ({}% loss)", rtt_ms, loss_pct)
                }
                mousebot_core::NetworkStatus::Offline { .. } => {
                    "Offline Â· no internet reachability".into()
                }
                mousebot_core::NetworkStatus::Unknown => "Not checked".into(),
            };
            let toast = snap
                .user_prompt()
                .unwrap_or_else(|| format!("Internet healthy ({})", summary));
            handle.update(move |s, _| {
                s.network_checking = false;
                s.network_summary = Some(summary);
                s.toast = Some(toast);
                s.sync_from_live();
            });
        });
    }

    /// Hides the window to the tray when that setting is on. Returns `false` when the window
    /// should close as usual, including when there is no tray icon to bring it back.
    pub(super) fn hide_to_tray(&self, tray_ready: bool) -> bool {
        let Some(app) = &self.app_handle else {
            return false;
        };
        if !self.cfg_snapshot.close_to_tray || !tray_ready {
            return false;
        }
        app.hide();
        true
    }

    pub(super) fn commit_config(&mut self, save_to_disk: bool) {
        self.cfg_snapshot.model = self.model_edit.text.trim().to_string();
        self.cfg_snapshot.normalize_model_variant();
        self.model_edit = TextEdit::new(&self.cfg_snapshot.model);
        self.cfg_snapshot.save_model();
        let api = self
            .cfg_snapshot
            .accounts
            .iter_mut()
            .find(|a| a.kind.is_byok() && a.kind == self.cfg_snapshot.provider && a.selected)
            .map_or(&mut self.cfg_snapshot.byok, |a| &mut a.api);
        api.openai_api_key = self.openai_key_edit.text.trim().to_string();
        api.openai_base_url = self.openai_url_edit.text.trim().to_string();
        api.anthropic_api_key = self.anthropic_key_edit.text.trim().to_string();
        api.anthropic_base_url = self.anthropic_url_edit.text.trim().to_string();
        api.gemini_api_key = self.gemini_key_edit.text.trim().to_string();
        api.gemini_base_url = self.gemini_url_edit.text.trim().to_string();

        if let Some(ref deps) = self.deps {
            let account = self.cfg_snapshot.account_id(&self.cfg_snapshot.provider);
            deps.harness
                .providers
                .for_account(account)
                .invalidate_readiness(&self.cfg_snapshot.provider);
            *deps.config.write() = self.cfg_snapshot.clone();
            crate::notch::wake();
        }
        if save_to_disk {
            match self.cfg_snapshot.save() {
                Ok(_) => self.toast = Some("Saved settings".into()),
                Err(e) => self.toast = Some(format!("Save error: {}", e)),
            }
        }
    }

    pub(super) fn trigger_provider_discovery(&mut self, live: bool) {
        let Some(deps) = self.deps.clone() else {
            return;
        };
        let Some(handle) = self.app_handle.clone() else {
            return;
        };
        self.discovery_version += 1;
        let version = self.discovery_version;
        self.discovering_providers = true;
        if live {
            self.toast = Some("Probing installed CLIs via ACP / app-server...".into());
        }
        deps.runtime.spawn(async move {
            let list = probe_all_providers(live).await;
            handle.update(move |s, _| {
                if version != s.discovery_version {
                    return;
                }
                s.providers = list;
                s.connection_note = None;
                s.discovering_providers = false;
                if live {
                    s.toast = Some("Discovered live subscription models".into());
                }
            });
        });
    }

    pub(super) fn run_deterministic_sandbox(&mut self) {
        let Some(deps) = self.deps.clone() else {
            return;
        };
        let Some(handle) = self.app_handle.clone() else {
            return;
        };
        if self.test_running {
            return;
        }
        self.test_running = true;
        let cfg = deps.config.read().clone();
        let rt = deps.runtime.clone();
        rt.spawn(async move {
            let res = run_sandbox_deterministic_tests(&deps.harness, &cfg).await;
            handle.update(move |s, _| {
                s.test_results.extend(res);
                s.test_running = false;
            });
        });
    }

    pub(super) fn run_single_test(&mut self, name: &'static str, goal: String, mode: TestMode) {
        let Some(deps) = self.deps.clone() else {
            return;
        };
        let Some(handle) = self.app_handle.clone() else {
            return;
        };
        if self.test_running {
            return;
        }
        self.test_running = true;
        let cfg = deps.config.read().clone();
        let rt = deps.runtime.clone();
        rt.spawn(async move {
            let res = run_test_case(&deps.harness, &cfg, name, goal, mode).await;
            handle.update(move |s, _| {
                s.test_results.push(res);
                s.test_running = false;
                s.sync_from_live();
            });
        });
    }
}

pub fn view(s: &CompanionState, cx: &mut Cx<CompanionState>) -> El {
    let k = zinc_kit();
    let scheme = rusty_glass::material3::Seed::new(Color::srgb(0x003B_82F6))
        .system_contrast(cx)
        .scheme(true);
    s.glass.set_env(rusty_glass::Env::of(cx, scheme.on_surface));

    let mut glass_group = s.glass.group("quick-glass");
    let show_glass = s.setup_page.is_none() && s.tab == ActiveTab::Timeline;
    let voice_btn = rusty_glass::components::Button::new(
        &scheme,
        "glass-voice",
        if s.voice_ui.listening {
            "Mic On"
        } else {
            "Mic"
        },
    )
    .checked(s.voice_ui.listening)
    .on_press(|s: &mut CompanionState| {
        if let Some(d) = s.deps.clone() {
            d.voice.toggle_listening();
            s.voice_ui = d.voice.ui_state();
        }
    })
    .el(&mut glass_group);
    let notch_btn = rusty_glass::components::Button::new(&scheme, "glass-notch", "Notch")
        .color(rusty_glass::material3::Role::Primary)
        .on_press(|_: &mut CompanionState| {
            crate::notch::wake();
        })
        .el(&mut glass_group);
    let glass_bar = glass_group.el(row().gap(8.0).child(voice_btn).child(notch_btn));

    let inner = if let Some(page) = s.setup_page {
        welcome(s, page, &k)
    } else {
        let mut main_col = col().grow(1.0).shrink().min_w(0.0).h_full().fill(bg_void());
        if let Some(banner) = speech_model_banner(s, &k) {
            main_col = main_col.child(banner);
        }
        main_col = main_col.child(match s.tab {
            ActiveTab::Timeline => col()
                .w_full()
                .grow(1.0)
                .shrink()
                .min_h(0.0)
                .child(build_timeline_pane(s, &k))
                .child(build_top_composer(s, &k)),
            ActiveTab::Models => build_models_pane(s, &k),
            ActiveTab::Tests => build_timeline_pane(s, &k),
        });
        row()
            .w_full()
            .grow(1.0)
            .shrink()
            .min_h(0.0)
            .fill(bg_void())
            .child(build_sidebar(s, &k))
            .child(main_col)
    };

    let mut body = el()
        .w_full()
        .grow(1.0)
        .shrink()
        .min_h(0.0)
        .child(inner.w_full().h_full());
    if show_glass {
        body = body.child(glass_bar.pin(None, Some(16.0), Some(20.0), None));
    }

    col()
        .w_full()
        .h_full()
        .fill(bg_void())
        .child(build_custom_titlebar(s))
        .child(body)
}

/// Captures a live key chord when interactive shortcut recording is active.
fn handle_key_capture(s: &mut CompanionState, ev: &KeyEvent, _tx: &mut Tx) -> bool {
    if !s.recording_hotkey {
        return false;
    }
    if ev.key == Key::Escape {
        s.recording_hotkey = false;
        s.hotkey_error = None;
        s.toast = Some("Shortcut recording cancelled".into());
        return true;
    }
    if matches!(ev.key, Key::Modifier { .. }) {
        return true;
    }

    let key_part = match &ev.key {
        Key::Text(t) if t == " " => Some("Space".to_string()),
        Key::Text(t) if t.len() == 1 && t.as_bytes()[0].is_ascii_alphanumeric() => {
            Some(t.to_ascii_uppercase())
        }
        Key::Command(' ') => Some("Space".to_string()),
        Key::Command(c) if c.is_ascii_alphanumeric() => Some(c.to_ascii_uppercase().to_string()),
        Key::Function(n) if (1..=24).contains(n) && *n != 12 => Some(format!("F{}", n)),
        _ => None,
    };

    let Some(key_name) = key_part else {
        s.hotkey_error = Some("Use Ctrl, Alt, or Shift + Space, letter, digit, or F1â€“F11".into());
        return true;
    };

    let mut parts = Vec::new();
    #[cfg(target_os = "macos")]
    if ev.mods.cmd {
        parts.push("Cmd".to_string());
    }
    if ev.mods.ctrl || (ev.mods.cmd && cfg!(not(target_os = "macos"))) {
        parts.push("Ctrl".to_string());
    }
    if ev.mods.alt {
        parts.push("Alt".to_string());
    }
    if ev.mods.shift {
        parts.push("Shift".to_string());
    }
    if parts.is_empty() {
        s.hotkey_error =
            Some("Hold at least one modifier (Ctrl, Alt, or Shift) with the key".into());
        return true;
    }
    parts.push(key_name);
    let chord = parts.join("+");
    s.apply_recorded_hotkey(chord);
    true
}

/// Where the app lives while its window is closed.
const TRAY: &str = if cfg!(target_os = "macos") {
    "menu bar"
} else {
    "tray"
};

/// Handles closes that come from the system, such as Alt+F4, Cmd+W or the taskbar's Close window.
fn handle_close_request(s: &mut CompanionState, _tx: &mut Tx) -> CloseResponse {
    if s.hide_to_tray(crate::notch::tray_ready()) {
        CloseResponse::Defer
    } else {
        CloseResponse::Close
    }
}

/// Applies the executable's embedded BUA PNG icon (`mousebot.ico` resource #1) to our Win32 window
/// so the Windows taskbar and Alt-Tab switcher show the crisp MouseBot logo instead of a generic exe icon.
#[cfg(windows)]
pub(crate) fn apply_window_icon_to_hwnd(raw_hwnd: isize) {
    use windows::Win32::Foundation::{HWND, LPARAM, WPARAM};
    use windows::Win32::System::LibraryLoader::GetModuleHandleW;
    use windows::Win32::UI::WindowsAndMessaging::{
        ICON_BIG, ICON_SMALL, IMAGE_ICON, LR_DEFAULTCOLOR, LoadImageW, SendMessageW, WM_SETICON,
    };
    use windows::core::PCWSTR;
    unsafe {
        let hwnd = HWND(raw_hwnd as *mut _);
        if hwnd.0.is_null() {
            return;
        }
        let Ok(hmod) = GetModuleHandleW(None) else {
            return;
        };
        let res_id = PCWSTR(1usize as *const u16);
        if let Ok(sm) = LoadImageW(hmod, res_id, IMAGE_ICON, 16, 16, LR_DEFAULTCOLOR) {
            if !sm.is_invalid() {
                let _ = SendMessageW(
                    hwnd,
                    WM_SETICON,
                    WPARAM(ICON_SMALL as usize),
                    LPARAM(sm.0 as isize),
                );
            }
        }
        if let Ok(lg) = LoadImageW(hmod, res_id, IMAGE_ICON, 64, 64, LR_DEFAULTCOLOR) {
            if !lg.is_invalid() {
                let _ = SendMessageW(
                    hwnd,
                    WM_SETICON,
                    WPARAM(ICON_BIG as usize),
                    LPARAM(lg.0 as isize),
                );
            }
        }
    }
}

#[cfg(windows)]
fn apply_window_icon_from_exe() {
    use windows::Win32::UI::WindowsAndMessaging::FindWindowW;
    use windows::core::{PCWSTR, w};
    unsafe {
        let hwnd = FindWindowW(PCWSTR::null(), w!("MouseBot")).unwrap_or_default();
        apply_window_icon_to_hwnd(hwnd.0 as isize);
    }
}

/// Launches the Companion App window (GPUI + Liquid Glass on Windows).
pub fn run_rune_companion(deps: Arc<AppDeps>) {
    #[cfg(windows)]
    {
        crate::companion_gpui::run(deps);
        return;
    }
    #[allow(unreachable_code)]
    let spec = AppSpec::<CompanionState> {
        fonts: rune_theme_opencode::FONTS,
        families: rune_theme_opencode::FAMILIES,
        ..AppSpec::new(
            "MouseBot",
            (1140.0, 720.0),
            CompanionState::preview_demo,
            view,
        )
    };

    let _warming = rusty_glass::warm();
    let app = App::new(spec)
        .color_scheme(ColorScheme::Dark)
        .titlebar(Titlebar::new(34.0).controls(false))
        .compositor(rusty_glass::GlassCompositor::new(|s: &CompanionState| {
            &s.glass
        }))
        .on_key_capture(handle_key_capture)
        .on_close_request(handle_close_request);
    let handle = app.handle();
    let ready_handle = handle.clone();
    let init_handle = handle.clone();
    let init_deps = Arc::clone(&deps);
    let ready_deps = Arc::clone(&deps);

    app.init(move || CompanionState::from_deps(Arc::clone(&init_deps), Some(init_handle.clone())))
        .on_ready(move |_| {
            #[cfg(windows)]
            apply_window_icon_from_exe();
            if ready_deps.start_in_background && crate::notch::tray_ready() {
                ready_handle.hide();
            }
            #[cfg(target_os = "macos")]
            crate::notch::attach(ready_handle.clone());
            if !welcome_marker().is_file() {
                let intro = ready_handle.clone();
                ready_deps.runtime.spawn(async move {
                    let start = std::time::Instant::now();
                    loop {
                        let seconds = start.elapsed().as_secs_f32();
                        intro.update(move |s, _| s.intro_seconds = seconds);
                        if seconds >= 1.45 {
                            break;
                        }
                        tokio::time::sleep(Duration::from_millis(16)).await;
                    }
                });
            }
            let updates = ready_handle.clone();
            ready_deps.runtime.spawn(async move {
                loop {
                    updates.update(|s, _| s.check_updates());
                    tokio::time::sleep(Duration::from_secs(6 * 60 * 60)).await;
                }
            });
            // Reconcile external CLI sign-ins as well as browser callbacks after the login terminal exits.
            let auth_handle = ready_handle.clone();
            let auth_deps = Arc::clone(&ready_deps);
            ready_deps.runtime.spawn(async move {
                loop {
                    tokio::time::sleep(Duration::from_secs(15)).await;
                    let kind = ProviderKind::Antigravity;
                    let cfg = auth_deps.config.read().clone();
                    if cfg.provider != kind || auth_deps.harness.status().running {
                        continue;
                    }
                    let id = cfg.account_id(&kind);
                    let fresh =
                        mousebot_providers::discovery::discover_provider(kind.clone(), false).await;
                    if fresh.signed_in.is_none() {
                        continue;
                    }
                    auth_handle.update(move |s, _| {
                        if s.connecting.is_some()
                            || s.live_status.running
                            || s.cfg_snapshot.provider != kind
                            || s.cfg_snapshot.account_id(&kind) != id
                        {
                            return;
                        }
                        let Some(old) = s.providers.iter_mut().find(|p| p.kind == kind) else {
                            return;
                        };
                        if old.signed_in == fresh.signed_in
                            && old.account_email == fresh.account_email
                        {
                            return;
                        }
                        *old = fresh;
                        s.connection_note = None;
                        s.reset_session();
                        if let Some(deps) = &s.deps {
                            let engine = deps.harness.providers.for_account(id);
                            deps.runtime.spawn(async move {
                                engine.disconnect(&kind).await;
                            });
                        }
                        s.trigger_provider_discovery(true);
                    });
                }
            });
            // Enumerate audio input devices off the UI thread so startup never blocks Win32.
            let dev_handle = ready_handle.clone();
            ready_deps.runtime.spawn(async move {
                if let Ok(devs) = tokio::task::spawn_blocking(list_input_devices).await {
                    dev_handle.update(move |s, _| s.input_devices = devs);
                }
            });
            // 1. Initial fast CLI probe + automatic background live model discovery
            let probe_handle = ready_handle.clone();
            let probe_deps = Arc::clone(&ready_deps);
            probe_deps.runtime.spawn(async move {
                let quick = probe_all_providers(false).await;
                probe_handle.update(move |s, _| {
                    if s.discovery_version != 0 {
                        return;
                    }
                    s.providers = quick;
                    s.discovering_providers = false;
                });
                let live = probe_all_providers(true).await;
                probe_handle.update(move |s, _| {
                    if s.discovery_version != 0 {
                        return;
                    }
                    s.providers = live;
                });
            });

            // 2. Reactive TraceStore event stream -> pushes UI updates immediately (0% idle spin!)
            let trace_handle = ready_handle.clone();
            let trace_deps = Arc::clone(&ready_deps);
            let trace_rt = trace_deps.runtime.clone();
            trace_rt.spawn(async move {
                let mut rx = trace_deps.harness.traces.subscribe();
                while !matches!(
                    rx.recv().await,
                    Err(tokio::sync::broadcast::error::RecvError::Closed)
                ) {
                    while rx.try_recv().is_ok() {}
                    trace_handle.update(|s, _| s.sync_from_live());
                }
            });

            // 3. Lightweight heartbeat ONLY while voice/agent is active or Notch requested Companion focus
            let pulse_handle = ready_handle.clone();
            let pulse_deps = Arc::clone(&ready_deps);
            let pulse_rt = pulse_deps.runtime.clone();
            pulse_rt.spawn(async move {
                let mut was_active = false;
                let mut was_running = false;
                let mut voice_state = None;
                loop {
                    tokio::time::sleep(Duration::from_millis(120)).await;
                    if pulse_deps.quit_signal.load(Ordering::SeqCst) {
                        pulse_handle.quit();
                        break;
                    }
                    let running = pulse_deps.harness.status().running;
                    let listening = pulse_deps.voice.is_listening();
                    let open_req = pulse_deps
                        .open_companion_signal
                        .swap(false, Ordering::SeqCst)
                        | pulse_deps.instance.open_requested();

                    if open_req {
                        pulse_handle.open();
                    }
                    if (running || listening) && !was_active {
                        crate::notch::wake();
                    }
                    let pulse_voice = pulse_deps.voice.ui_state();
                    let next = (pulse_voice.ready, pulse_voice.last_error.clone());
                    let voice_changed = voice_state.as_ref() != Some(&next);
                    voice_state = Some(next);
                    if running || listening || was_active || open_req || voice_changed {
                        let pulse_deps_status = pulse_deps.harness.status();
                        pulse_handle.update(move |s, _| {
                            s.live_status = pulse_deps_status;
                            s.voice_ui = pulse_voice;
                            if !running && was_running {
                                s.sync_from_live();
                            }
                        });
                    }
                    was_active = running || listening;
                    was_running = running;
                }
            });
        })
        .run();
}

/// Renders the Rune UI headlessly to a PNG file (zero display required!) so we can visually inspect it.
pub fn render_headless_snap(out_path: &str, tab: ActiveTab, screen: &str) -> anyhow::Result<()> {
    use rune::render::cpu_boot::{CpuPainter, Scene, Target};

    let mut state = CompanionState::preview_demo();
    state.tab = tab;
    match screen {
        "welcome" => state.setup_page = Some(0),
        "setup" => {
            state.setup_page = Some(1);
            state.voice_ui.ready = false;
            state.voice_ui.listening = false;
        }
        "ready" => state.setup_page = Some(2),
        "fresh" => {
            state.setup_page = Some(2);
            for p in &mut state.providers {
                p.installed = false;
                p.signed_in = None;
            }
        }
        "home" => state.runs.clear(),
        "details" => state.details = true,
        "providers" => {
            state.tab = ActiveTab::Models;
            state.settings_page = 3;
        }
        "add-provider" => {
            state.tab = ActiveTab::Models;
            state.settings_page = 3;
            state.adding_account = Some(ProviderKind::Codex);
            state.account_name = TextEdit::new("Work");
        }
        "accounts" => {
            state.tab = ActiveTab::Models;
            state.settings_page = 3;
            state
                .cfg_snapshot
                .add_account(ProviderKind::Codex, "Work", "gpt-6-luna")?;
            if let Some(p) = state
                .providers
                .iter_mut()
                .find(|p| p.kind == ProviderKind::Codex)
            {
                p.signed_in = Some(false);
            }
        }
        "updates" => {
            state.tab = ActiveTab::Models;
            state.settings_page = 4;
        }
        "controls" => {
            state.tab = ActiveTab::Models;
            state.settings_page = 2;
        }
        "byok" => {
            state.tab = ActiveTab::Models;
            state.settings_page = 0;
            state.cfg_snapshot.provider = ProviderKind::OpenAiByok;
            state.cfg_snapshot.model = "gpt-5.4-mini".into();
            state.model_edit = TextEdit::new("gpt-5.4-mini");
        }
        "voice" => {
            state.tab = ActiveTab::Models;
            state.settings_page = 1;
        }
        _ => {}
    }
    let w_pt = 1180.0f32;
    let h_pt = 740.0f32;
    let scale = 1.5f32;
    let mut rt = rune::Runtime::new(state, view, (w_pt, h_pt), rune::Env::new(true, scale));
    for font_bytes in rune_theme_opencode::FONTS {
        rt.add_font(font_bytes.to_vec());
    }
    rt.set_font_families(
        rune_theme_opencode::FAMILIES.0,
        rune_theme_opencode::FAMILIES.1,
    );
    rt.frame(0.0);
    rt.frame(0.1);

    let px_w = (w_pt * scale).round() as u32;
    let px_h = (h_pt * scale).round() as u32;
    let stride = px_w as usize * 4;
    let mut bgra = vec![0u8; stride * px_h as usize];
    let mut painter = CpuPainter::new(2);
    {
        let core = rt.core_mut();
        painter.fill_masks(&mut core.text.atlas);
        let scene = Scene::new(
            &core.instances,
            &core.text.atlas,
            &core.images,
            (px_w, px_h),
            core.clear_color(),
        )
        .srgb_blend(core.srgb_blend());
        painter
            .paint(
                &scene,
                &mut Target::with_stride(&mut bgra, px_w, px_h, stride),
            )
            .map_err(|e| anyhow::anyhow!("Rune CpuPainter failed: {:?}", e))?;
    }

    // Convert BGRA (premultiplied) -> straight RGBA for FramePixels::to_png()
    let mut rgba = vec![0u8; bgra.len()];
    for (src, dst) in bgra.chunks_exact(4).zip(rgba.chunks_exact_mut(4)) {
        let a = src[3];
        if a == 255 {
            dst[0] = src[2];
            dst[1] = src[1];
            dst[2] = src[0];
            dst[3] = 255;
        } else if a > 0 {
            let af = a as f32 / 255.0;
            dst[0] = ((src[2] as f32 / af).round().clamp(0.0, 255.0)) as u8;
            dst[1] = ((src[1] as f32 / af).round().clamp(0.0, 255.0)) as u8;
            dst[2] = ((src[0] as f32 / af).round().clamp(0.0, 255.0)) as u8;
            dst[3] = a;
        }
    }

    let fp = rune::FramePixels {
        width: px_w,
        height: px_h,
        scale,
        rgba: rgba.into(),
    };
    let png = fp
        .to_png()
        .ok_or_else(|| anyhow::anyhow!("FramePixels::to_png returned None"))?;
    std::fs::write(out_path, png)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn runtime(close_to_tray: bool) -> rune::Runtime<CompanionState> {
        let app = App::new(AppSpec::new(
            "MouseBot test",
            (1140.0, 720.0),
            CompanionState::preview_demo,
            view,
        ));
        let handle = app.handle();
        app.init(move || {
            let mut state = CompanionState::preview_demo();
            state.app_handle = Some(handle);
            state.cfg_snapshot.close_to_tray = close_to_tray;
            state
        })
        .headless_runtime((1140.0, 720.0), rune::Env::new(true, 1.0))
    }

    #[test]
    fn closing_only_hides_to_tray_when_enabled_and_recoverable() {
        assert!(runtime(true).state.hide_to_tray(true));
        assert!(
            !runtime(false).state.hide_to_tray(true),
            "off by default: close still quits"
        );
        assert!(
            !runtime(true).state.hide_to_tray(false),
            "never hide without a tray icon to return from"
        );

        let mut detached = CompanionState::preview_demo();
        detached.cfg_snapshot.close_to_tray = true;
        assert!(
            !detached.hide_to_tray(true),
            "nothing to hide without a window"
        );
    }

    #[test]
    fn system_close_request_quits_when_the_tray_icon_is_missing() {
        // No notch thread runs in tests, so there is no tray icon.
        let mut rt = runtime(true);
        let mut response = CloseResponse::Defer;
        rt.update(|s, tx| response = handle_close_request(s, tx));
        assert_eq!(response, CloseResponse::Close);
    }
}
