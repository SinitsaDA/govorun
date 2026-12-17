use crate::audio::AudioRecorder;
use crate::audio_file;
use crate::autostart;
use crate::clipboard::{self, InsertOutcome};
use crate::diag;
use crate::engine::{LiveStreamingSession, LoadedEngineMeta, TinyAsrEngine};
use crate::floating_button::{
    FloatingButtonController, FloatingButtonEvent, FloatingButtonMode,
};
use crate::hotkey::{self, HotkeyEvent, HotkeyMonitor, PolledKeyState};
use crate::hud::HudController;
use crate::model_manager::{
    CheckUpdatesOutcome, ModelManager, RemoteAppRelease, RemoteTinyAsrModel,
};
use crate::prosody::{self, SpeakerBaseline};
use crate::replacements::{
    is_standalone_undo_command, process_dictated_text, process_dictated_text_for_profile,
    refine_with_local_ai, suggest_replacement_from_edit, test_local_ai_connection,
};
use crate::settings::{
    DictationProfile, DictationRecord, HISTORY_RETENTION_FOREVER, HotkeySpec, HudAnimationStyle,
    HudPosition, LanguageChoice, ReplacementRule, SettingsStore, StoredSettings, TriggerMode,
    VoiceSnippet,
};
use crate::sound::{self, SoundCue};
use crate::tray::{TrayAction, TrayController};
use crate::win_util;
use chrono::Local;
use eframe::egui;
use std::sync::atomic::{AtomicBool, AtomicIsize, Ordering};
use std::sync::mpsc::{self, Sender};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant};

pub const APP_ICON_PNG: &[u8] = include_bytes!("../assets/icon-64.png");

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DictationPhase {
    LoadingModel,
    ModelError(String),
    Idle,
    Recording,
    Transcribing,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum SettingsTab {
    General,
    AudioInput,
    AudioFiles,
    Hud,
    Models,
    Dictionary,
    History,
}

pub enum CoreCommand {
    Hotkey(HotkeyEvent),
    Tray(TrayAction),
    ReloadEngine,
    SwitchModel(String),
    ApplySettings(StoredSettings),
    SetHotkeyDirect {
        spec: HotkeySpec,
        source: &'static str,
    },
    CaptureHotkeyResult {
        spec: HotkeySpec,
        source: &'static str,
    },
    CancelCaptureHotkey(&'static str),
    RefreshDevices,
    SetLaunchAtLogin(bool),
    SetCaptureHotkey(bool),
    PreviewHud,
    FloatingButtonMoved(i32, i32),
    ResetFloatingButtonPos,
    CheckUpdates,
    DownloadModel {
        model: RemoteTinyAsrModel,
        activate_after: bool,
    },
    RemoveModel(String),
    ClearHistory,
    DeleteHistoryItem(uuid::Uuid),
    UpdateHistoryItem {
        id: uuid::Uuid,
        new_text: String,
    },
    RestoreHistory(Vec<DictationRecord>),
    PasteLastDictation,
    ToggleFloatingButton,
    CycleLanguage,
    ToggleMicTest,
    StopMicTest,
    TestLocalAi,
    LocalAiTestDone(Result<String, String>),
    TranscribeFile(std::path::PathBuf),
    FileTranscribeProgress(f32),
    FileTranscribeDone {
        file_name: String,
        path: std::path::PathBuf,
        result: Result<(String, f64, u64), String>,
    },
    ToggleRecordingManual,
    EngineLoaded(Result<LoadedEngineMeta, String>),
    TranscriptionDone {
        result: Result<crate::engine::TranscriptionResult, String>,
        duration_sec: f64,
        resolved_profile: DictationProfile,
        live_typed_hwnd: isize,
        live_typed_chars: Vec<char>,
    },
    UpdatesChecked(Result<CheckUpdatesOutcome, String>),
    DownloadProgress(f32),
    DownloadFinished {
        model: RemoteTinyAsrModel,
        activate_after: bool,
        result: Result<(), String>,
    },
}

pub struct SharedUiState {
    pub phase: DictationPhase,
    pub status_message: String,
    pub settings: StoredSettings,
    pub history: Vec<DictationRecord>,
    pub input_devices: Vec<String>,
    pub available_languages: Vec<String>,
    pub launch_at_login: bool,
    pub launch_at_login_error: Option<String>,
    pub is_capturing_hotkey: bool,
    pub hotkey_feedback: Option<(String, bool)>,
    pub model_manager: ModelManager,
    pub is_checking_updates: bool,
    pub downloading_model_id: Option<String>,
    pub download_progress: f32,
    pub model_error: Option<String>,
    pub model_banner: Option<String>,
    pub last_tray_status: String,
    pub last_tray_recording: bool,
    pub mic_test_active: bool,
    pub mic_test_level: f32,
    pub mic_test_error: Option<String>,
    pub self_dictation_buffer: Vec<String>,
    pub local_ai_testing: bool,
    pub local_ai_status: Option<(String, bool)>,
    pub file_transcribing: bool,
    pub file_progress: f32,
    pub file_name: String,
    pub file_last_path: Option<std::path::PathBuf>,
    pub file_result_text: String,
    pub file_status: Option<(String, bool)>,
}

pub struct GovorunApp {
    shared: Arc<Mutex<SharedUiState>>,
    cmd_tx: Sender<CoreCommand>,
    should_quit: Arc<AtomicBool>,
    window_visible: Arc<AtomicBool>,
    hwnd_raw: Arc<AtomicIsize>,
    _tray: Option<TrayController>,
    synced_tray_status: String,
    synced_tray_recording: bool,
    synced_tray_floating: bool,
    synced_tray_lang: String,
    synced_tray_has_history: bool,
    active_tab: SettingsTab,
    new_rule_from: String,
    new_rule_to: String,
    new_snippet_trigger: String,
    new_snippet_expansion: String,
    dict_feedback: Option<(String, bool)>,
    history_search: String,
    cleared_history_backup: Option<Vec<DictationRecord>>,
    editing_history_id: Option<uuid::Uuid>,
    editing_history_old: String,
    editing_history_draft: String,
    learning_suggestion: Option<(String, String)>,
    self_check_results: Option<Vec<(bool, String)>>,
    manual_file_path: String,
    file_save_feedback: Option<String>,
    test_dictation_text: String,
    start_minimized: bool,
    minimized_applied: bool,
    frame_count: u32,
    capture_was_active: bool,
    capture_prev_poll: PolledKeyState,
    capture_pending_poll_mod: Option<u32>,
    manual_ctrl: bool,
    manual_alt: bool,
    manual_shift: bool,
    manual_win: bool,
    manual_vk: u32,
    manual_mod_only: bool,
    manual_synced_hotkey: Option<HotkeySpec>,
    logo_texture: Option<egui::TextureHandle>,
}

impl GovorunApp {
    pub fn new(
        cc: &eframe::CreationContext<'_>,
        start_minimized: bool,
    ) -> Self {
        configure_fonts(&cc.egui_ctx);
        configure_visuals(&cc.egui_ctx);

        let raw_hwnd = extract_hwnd(cc);
        clipboard::set_owner_hwnd(raw_hwnd);
        let hwnd_raw = Arc::new(AtomicIsize::new(raw_hwnd));
        let should_quit = Arc::new(AtomicBool::new(false));
        let window_visible = Arc::new(AtomicBool::new(!start_minimized));
        let store = SettingsStore::load();
        let initial_settings = store.settings.clone();
        let initial_history = store.history.clone();
        let model_manager = ModelManager::new();
        let input_devices = AudioRecorder::list_input_devices();
        let launch_at_login = autostart::is_enabled();

        let shared = Arc::new(Mutex::new(SharedUiState {
            phase: DictationPhase::LoadingModel,
            status_message: "Загрузка модели tinyasr…".into(),
            settings: initial_settings.clone(),
            history: initial_history,
            input_devices,
            available_languages: vec!["ru".into(), "en".into(), "uk".into()],
            launch_at_login,
            launch_at_login_error: None,
            is_capturing_hotkey: false,
            hotkey_feedback: None,
            model_manager,
            is_checking_updates: false,
            downloading_model_id: None,
            download_progress: 0.0,
            model_error: None,
            model_banner: None,
            last_tray_status: "загрузка…".into(),
            last_tray_recording: false,
            mic_test_active: false,
            mic_test_level: 0.0,
            mic_test_error: None,
            self_dictation_buffer: Vec::new(),
            local_ai_testing: false,
            local_ai_status: None,
            file_transcribing: false,
            file_progress: 0.0,
            file_name: String::new(),
            file_last_path: None,
            file_result_text: String::new(),
            file_status: None,
        }));

        let (cmd_tx, cmd_rx) = mpsc::channel::<CoreCommand>();
        let egui_ctx = cc.egui_ctx.clone();

        // Create system tray on the UI thread (Win32 message loop pumps tray events)
        let (tray_tx, tray_rx) = mpsc::channel::<TrayAction>();
        let hwnd_for_tray = hwnd_raw.clone();
        let ctx_for_tray = egui_ctx.clone();
        let cmd_for_tray = cmd_tx.clone();
        let quit_for_tray = should_quit.clone();
        let visible_for_tray = window_visible.clone();

        // Forward tray events to CoreCommand + immediate Win32 wake for ShowSettings/Quit
        thread::Builder::new()
            .name("govorun-tray-bridge".into())
            .spawn(move || {
                while let Ok(action) = tray_rx.recv() {
                    match action {
                        TrayAction::ShowSettings => {
                            visible_for_tray.store(true, Ordering::SeqCst);
                            ctx_for_tray.send_viewport_cmd(egui::ViewportCommand::Visible(true));
                            ctx_for_tray.send_viewport_cmd(egui::ViewportCommand::Focus);
                            win_util::show_window(hwnd_for_tray.load(Ordering::SeqCst));
                            ctx_for_tray.request_repaint();
                        }
                        TrayAction::Quit => {
                            quit_for_tray.store(true, Ordering::SeqCst);
                            visible_for_tray.store(true, Ordering::SeqCst);
                            let _ = cmd_for_tray.send(CoreCommand::Tray(TrayAction::Quit));
                            win_util::post_close(hwnd_for_tray.load(Ordering::SeqCst));
                            ctx_for_tray.request_repaint();
                        }
                        other => {
                            let _ = cmd_for_tray.send(CoreCommand::Tray(other));
                            ctx_for_tray.request_repaint();
                        }
                    }
                }
            })
            .ok();

        let ctx_wake = egui_ctx.clone();
        let tray = TrayController::new(tray_tx, move || {
            ctx_wake.request_repaint();
        })
        .ok();

        // Spawn dedicated Core Worker thread so dictation works 24/7 even when Settings is hidden!
        spawn_core_worker(
            store,
            shared.clone(),
            cmd_tx.clone(),
            cmd_rx,
            egui_ctx.clone(),
            window_visible.clone(),
        );

        let logo_texture = load_logo_texture(&cc.egui_ctx);

        Self {
            shared,
            cmd_tx,
            should_quit,
            window_visible,
            hwnd_raw,
            _tray: tray,
            synced_tray_status: String::new(),
            synced_tray_recording: false,
            synced_tray_floating: false,
            synced_tray_lang: String::new(),
            synced_tray_has_history: false,
            active_tab: SettingsTab::General,
            new_rule_from: String::new(),
            new_rule_to: String::new(),
            new_snippet_trigger: String::new(),
            new_snippet_expansion: String::new(),
            dict_feedback: None,
            history_search: String::new(),
            cleared_history_backup: None,
            editing_history_id: None,
            editing_history_old: String::new(),
            editing_history_draft: String::new(),
            learning_suggestion: None,
            self_check_results: None,
            manual_file_path: String::new(),
            file_save_feedback: None,
            test_dictation_text: String::new(),
            start_minimized,
            minimized_applied: false,
            frame_count: 0,
            capture_was_active: false,
            capture_prev_poll: PolledKeyState::default(),
            capture_pending_poll_mod: None,
            manual_ctrl: initial_settings.hotkey.ctrl,
            manual_alt: initial_settings.hotkey.alt,
            manual_shift: initial_settings.hotkey.shift,
            manual_win: initial_settings.hotkey.win,
            manual_vk: initial_settings.hotkey.vk_code,
            manual_mod_only: initial_settings.hotkey.is_modifier_only,
            manual_synced_hotkey: Some(initial_settings.hotkey),
            logo_texture,
        }
    }

}

impl eframe::App for GovorunApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        self.frame_count = self.frame_count.saturating_add(1);

        // Hide on frame >= 2 for `--minimized` so eframe 0.31's own first-frame set_visible(true)
        // does not override our hide request.
        if self.start_minimized && !self.minimized_applied && self.frame_count >= 2 {
            self.minimized_applied = true;
            self.window_visible.store(false, Ordering::SeqCst);
            ctx.send_viewport_cmd(egui::ViewportCommand::Visible(false));
            win_util::hide_window(self.hwnd_raw.load(Ordering::SeqCst));
            return;
        }

        // Intercept window close (X button): minimize to system tray unless explicit Quit.
        if ctx.input(|i| i.viewport().close_requested()) {
            if !self.should_quit.load(Ordering::SeqCst) {
                let _ = self
                    .cmd_tx
                    .send(CoreCommand::CancelCaptureHotkey("WindowHidden"));
                let _ = self.cmd_tx.send(CoreCommand::StopMicTest);
                ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
                ctx.send_viewport_cmd(egui::ViewportCommand::Visible(false));
                self.window_visible.store(false, Ordering::SeqCst);
                win_util::hide_window(self.hwnd_raw.load(Ordering::SeqCst));
                return;
            }
        }

        // Keep tray status synced even while the Settings window is hidden
        let tray_sync = self.shared.lock().ok().map(|guard| {
            let lang_label = LanguageChoice::choices(&guard.available_languages)
                .into_iter()
                .find(|c| c.code == guard.settings.language_code)
                .map(|c| c.short_title)
                .unwrap_or_else(|| "Авто".into());
            (
                guard.last_tray_status.clone(),
                guard.last_tray_recording,
                guard.settings.floating_button_enabled,
                lang_label,
                !guard.history.is_empty(),
            )
        });
        if let Some((tray_status, tray_rec, tray_float, tray_lang, tray_hist)) = tray_sync {
            if self.synced_tray_status != tray_status
                || self.synced_tray_recording != tray_rec
                || self.synced_tray_floating != tray_float
                || self.synced_tray_lang != tray_lang
                || self.synced_tray_has_history != tray_hist
            {
                if let Some(tray) = &self._tray {
                    tray.set_status(&tray_status, tray_rec, tray_float, &tray_lang, tray_hist);
                }
                self.synced_tray_status = tray_status;
                self.synced_tray_recording = tray_rec;
                self.synced_tray_floating = tray_float;
                self.synced_tray_lang = tray_lang;
                self.synced_tray_has_history = tray_hist;
            }
        }

        let visible = win_util::is_window_visible(self.hwnd_raw.load(Ordering::SeqCst));
        self.window_visible.store(visible, Ordering::SeqCst);
        if !visible && !self.should_quit.load(Ordering::SeqCst) {
            return;
        }

        let snap = {
            let Ok(mut guard) = self.shared.lock() else {
                return;
            };
            if !guard.self_dictation_buffer.is_empty() {
                for chunk in guard.self_dictation_buffer.drain(..) {
                    if !self.test_dictation_text.is_empty()
                        && !self.test_dictation_text.ends_with([' ', '\n'])
                    {
                        self.test_dictation_text.push(' ');
                    }
                    self.test_dictation_text.push_str(chunk.trim());
                }
            }
            UiSnapshot::from(&*guard)
        };

        if snap.mic_test_active || snap.file_transcribing {
            ctx.request_repaint_after(Duration::from_millis(45));
        }

        // Support drag-and-drop audio files directly onto the Govorun window!
        let dropped_path = ctx.input(|i| {
            i.raw
                .dropped_files
                .iter()
                .find_map(|f| f.path.clone())
        });
        if let Some(path) = dropped_path {
            self.manual_file_path = path.display().to_string();
            self.active_tab = SettingsTab::AudioFiles;
            self.file_save_feedback = None;
            let _ = self.cmd_tx.send(CoreCommand::TranscribeFile(path));
        }

        // Sync manual hotkey builder fields whenever stored hotkey changes externally
        if self.manual_synced_hotkey.as_ref() != Some(&snap.settings.hotkey) {
            self.manual_ctrl = snap.settings.hotkey.ctrl;
            self.manual_alt = snap.settings.hotkey.alt;
            self.manual_shift = snap.settings.hotkey.shift;
            self.manual_win = snap.settings.hotkey.win;
            self.manual_vk = snap.settings.hotkey.vk_code;
            self.manual_mod_only = snap.settings.hotkey.is_modifier_only;
            self.manual_synced_hotkey = Some(snap.settings.hotkey.clone());
        }

        // Independent local capture channels (Channel A: egui window events, Channel B: GetAsyncKeyState poll)
        // in addition to Channel C (global WH_KEYBOARD_LL hook) so hotkey capture NEVER fails!
        if snap.is_capturing_hotkey {
            ctx.request_repaint_after(Duration::from_millis(20));
            let curr_poll = hotkey::poll_capture_snapshot();
            if !self.capture_was_active {
                self.capture_was_active = true;
                self.capture_prev_poll = curr_poll;
                self.capture_pending_poll_mod = None;
            } else {
                let mut captured_local: Option<(HotkeySpec, &'static str)> = None;
                let mut cancelled_local: Option<&'static str> = None;

                // Channel A: native egui window key events
                ctx.input(|i| {
                    for ev in &i.events {
                        if let egui::Event::Key {
                            key,
                            pressed: true,
                            repeat: false,
                            modifiers,
                            ..
                        } = ev
                        {
                            if *key == egui::Key::Escape {
                                cancelled_local = Some("WindowEgui");
                                break;
                            }
                            if let Some(vk) = egui_key_to_vk(*key) {
                                captured_local = Some((
                                    HotkeySpec {
                                        vk_code: vk,
                                        ctrl: modifiers.ctrl || curr_poll.ctrl(),
                                        alt: modifiers.alt || curr_poll.alt(),
                                        shift: modifiers.shift || curr_poll.shift(),
                                        win: curr_poll.win(),
                                        is_modifier_only: false,
                                    },
                                    "WindowEgui",
                                ));
                                break;
                            }
                        }
                    }
                });

                // Channel B: direct OS GetAsyncKeyState polling (bypasses any conflicting WH_KEYBOARD_LL)
                if captured_local.is_none() && cancelled_local.is_none() {
                    if curr_poll.esc && !self.capture_prev_poll.esc {
                        cancelled_local = Some("Poll");
                    } else if let Some(vk) = curr_poll.main_vk {
                        if self.capture_prev_poll.main_vk != Some(vk) {
                            captured_local = Some((
                                HotkeySpec {
                                    vk_code: vk,
                                    ctrl: curr_poll.ctrl(),
                                    alt: curr_poll.alt(),
                                    shift: curr_poll.shift(),
                                    win: curr_poll.win(),
                                    is_modifier_only: false,
                                },
                                "Poll",
                            ));
                        }
                    } else {
                        let prev_mods = self.capture_prev_poll.active_modifier_vks();
                        let curr_mods = curr_poll.active_modifier_vks();
                        if curr_mods.len() == 1 && !prev_mods.contains(&curr_mods[0]) {
                            self.capture_pending_poll_mod = Some(curr_mods[0]);
                        } else if let Some(pending_vk) = self.capture_pending_poll_mod {
                            if !curr_mods.contains(&pending_vk) && curr_mods.is_empty() {
                                captured_local = Some((
                                    HotkeySpec {
                                        vk_code: pending_vk,
                                        ctrl: false,
                                        alt: false,
                                        shift: false,
                                        win: false,
                                        is_modifier_only: true,
                                    },
                                    "Poll",
                                ));
                                self.capture_pending_poll_mod = None;
                            }
                        }
                    }
                }

                self.capture_prev_poll = curr_poll;

                if let Some(src) = cancelled_local {
                    let _ = self.cmd_tx.send(CoreCommand::CancelCaptureHotkey(src));
                } else if let Some((spec, src)) = captured_local {
                    let _ = self
                        .cmd_tx
                        .send(CoreCommand::CaptureHotkeyResult { spec, source: src });
                }
            }
        } else {
            self.capture_was_active = false;
            self.capture_pending_poll_mod = None;
        }

        // Top header bar
        egui::TopBottomPanel::top("header_bar")
            .frame(
                egui::Frame::NONE
                    .fill(egui::Color32::from_rgb(20, 23, 31))
                    .inner_margin(egui::Margin::symmetric(16, 12)),
            )
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    if let Some(tex) = &self.logo_texture {
                        ui.add(egui::Image::new(tex).fit_to_exact_size(egui::vec2(34.0, 34.0)));
                    }
                    ui.vertical(|ui| {
                        ui.horizontal(|ui| {
                            ui.label(
                                egui::RichText::new("Говорун")
                                    .size(18.0)
                                    .strong()
                                    .color(egui::Color32::WHITE),
                            );
                            ui.label(
                                egui::RichText::new(format!(
                                    "v{} • {}",
                                    env!("CARGO_PKG_VERSION"),
                                    autostart::arch_label()
                                ))
                                .size(11.5)
                                .color(egui::Color32::from_rgb(145, 155, 175)),
                            );
                        });
                        let (dot_col, text_col) = match snap.phase {
                            DictationPhase::Idle => (
                                egui::Color32::from_rgb(56, 211, 159),
                                egui::Color32::from_rgb(175, 190, 210),
                            ),
                            DictationPhase::Recording => (
                                egui::Color32::from_rgb(244, 63, 94),
                                egui::Color32::from_rgb(255, 170, 185),
                            ),
                            DictationPhase::Transcribing | DictationPhase::LoadingModel => (
                                egui::Color32::from_rgb(56, 189, 248),
                                egui::Color32::from_rgb(170, 225, 255),
                            ),
                            DictationPhase::ModelError(_) => (
                                egui::Color32::from_rgb(248, 113, 113),
                                egui::Color32::from_rgb(255, 175, 175),
                            ),
                        };
                        ui.horizontal(|ui| {
                            ui.label(egui::RichText::new("●").color(dot_col).size(11.0));
                            ui.label(
                                egui::RichText::new(&snap.status_message)
                                    .size(12.0)
                                    .color(text_col),
                            );
                        });
                    });

                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        let is_rec = snap.phase == DictationPhase::Recording;
                        let btn_text = if is_rec {
                            "Остановить"
                        } else {
                            "Диктовать"
                        };
                        let btn_fill = if is_rec {
                            egui::Color32::from_rgb(220, 38, 38)
                        } else {
                            egui::Color32::from_rgb(37, 99, 235)
                        };
                        let enabled =
                            matches!(snap.phase, DictationPhase::Idle | DictationPhase::Recording);
                        if ui
                            .add_enabled(
                                enabled,
                                egui::Button::new(
                                    egui::RichText::new(btn_text)
                                        .color(egui::Color32::WHITE)
                                        .strong(),
                                )
                                .fill(btn_fill)
                                .min_size(egui::vec2(104.0, 30.0)),
                            )
                            .clicked()
                        {
                            let _ = self.cmd_tx.send(CoreCommand::ToggleRecordingManual);
                        }
                    });
                });

                if let Some(rel) = snap
                    .latest_app_release
                    .as_ref()
                    .filter(|r| r.is_update_available())
                {
                    ui.add_space(6.0);
                    egui::Frame::NONE
                        .fill(egui::Color32::from_rgb(23, 46, 78))
                        .corner_radius(egui::CornerRadius::same(6))
                        .inner_margin(egui::Margin::symmetric(10, 6))
                        .show(ui, |ui| {
                            ui.horizontal(|ui| {
                                ui.label(
                                    egui::RichText::new(format!(
                                        "Доступна новая версия Говоруна v{}!",
                                        rel.version
                                    ))
                                    .strong()
                                    .color(egui::Color32::from_rgb(147, 197, 253)),
                                );
                                ui.with_layout(
                                    egui::Layout::right_to_left(egui::Align::Center),
                                    |ui| {
                                        let target_url = rel
                                            .setup_url
                                            .as_deref()
                                            .unwrap_or(&rel.html_url);
                                        if ui.button("Скачать обновление").clicked() {
                                            open_external_url(target_url);
                                        }
                                    },
                                );
                            });
                        });
                }
            });

        // Left navigation sidebar
        egui::SidePanel::left("nav_panel")
            .resizable(false)
            .exact_width(156.0)
            .frame(
                egui::Frame::NONE
                    .fill(egui::Color32::from_rgb(24, 28, 37))
                    .inner_margin(egui::Margin::symmetric(10, 12)),
            )
            .show(ctx, |ui| {
                let tabs = [
                    (SettingsTab::General, "Диктовка"),
                    (SettingsTab::AudioInput, "Звук и текст"),
                    (SettingsTab::AudioFiles, "Аудиофайлы"),
                    (SettingsTab::Hud, "Внешний вид"),
                    (SettingsTab::Models, "Языки"),
                    (SettingsTab::Dictionary, "Словарь"),
                    (SettingsTab::History, "История"),
                ];
                for (tab, label) in tabs {
                    let selected = self.active_tab == tab;
                    let mut text = label.to_string();
                    if tab == SettingsTab::Models && snap.has_any_update {
                        text.push_str(" •");
                    }
                    let btn = egui::Button::new(
                        egui::RichText::new(text).size(13.5).color(if selected {
                            egui::Color32::WHITE
                        } else {
                            egui::Color32::from_rgb(185, 195, 215)
                        }),
                    )
                    .fill(if selected {
                        egui::Color32::from_rgb(45, 76, 138)
                    } else {
                        egui::Color32::TRANSPARENT
                    })
                    .min_size(egui::vec2(136.0, 32.0));

                    if ui.add(btn).clicked() {
                        self.active_tab = tab;
                    }
                    ui.add_space(3.0);
                }

                ui.with_layout(egui::Layout::bottom_up(egui::Align::LEFT), |ui| {
                    if ui
                        .add(
                            egui::Button::new(
                                egui::RichText::new("Выход из Говоруна")
                                    .size(12.0)
                                    .color(egui::Color32::from_rgb(248, 150, 150)),
                            )
                            .fill(egui::Color32::TRANSPARENT)
                            .min_size(egui::vec2(136.0, 28.0)),
                        )
                        .clicked()
                    {
                        self.should_quit.store(true, Ordering::SeqCst);
                        ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                    }
                    ui.add_space(4.0);
                    ui.label(
                        egui::RichText::new("Закрытие окна сворачивает приложение в трей")
                            .size(10.5)
                            .color(egui::Color32::from_rgb(120, 130, 150)),
                    );
                });
            });

        // Main content area
        egui::CentralPanel::default()
            .frame(
                egui::Frame::NONE
                    .fill(egui::Color32::from_rgb(16, 19, 26))
                    .inner_margin(egui::Margin::same(18)),
            )
            .show(ctx, |ui| {
                egui::ScrollArea::vertical().show(ui, |ui| match self.active_tab {
                    SettingsTab::General => self.render_general_tab(ui, &snap),
                    SettingsTab::AudioInput => self.render_audio_tab(ui, &snap),
                    SettingsTab::AudioFiles => self.render_audio_files_tab(ui, &snap),
                    SettingsTab::Hud => self.render_hud_tab(ui, &snap),
                    SettingsTab::Models => self.render_models_tab(ui, &snap),
                    SettingsTab::Dictionary => self.render_dictionary_tab(ui, &snap),
                    SettingsTab::History => self.render_history_tab(ui, &snap),
                });
            });
    }
}

impl GovorunApp {
    fn render_general_tab(&mut self, ui: &mut egui::Ui, snap: &UiSnapshot) {
        let mut settings = snap.settings.clone();
        let mut changed = false;

        section_title(ui, "Горячая клавиша");
        card_frame(ui, |ui| {
            ui.horizontal(|ui| {
                ui.label("Текущая клавиша:");
                ui.label(
                    egui::RichText::new(settings.hotkey.display_name())
                        .strong()
                        .color(egui::Color32::from_rgb(125, 211, 252)),
                );
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if snap.is_capturing_hotkey {
                        if ui.button("Отмена (Esc)").clicked() {
                            let _ = self
                                .cmd_tx
                                .send(CoreCommand::CancelCaptureHotkey("UserButton"));
                        }
                        let held = self.capture_prev_poll.held_modifiers_label();
                        let hint = if held.is_empty() {
                            "Нажмите клавишу или сочетание…".to_string()
                        } else {
                            format!("Зажато: {held} + …")
                        };
                        ui.label(
                            egui::RichText::new(hint)
                                .color(egui::Color32::from_rgb(251, 191, 36)),
                        );
                    } else if ui.button("Записать клавишу").clicked() {
                        let _ = self.cmd_tx.send(CoreCommand::SetCaptureHotkey(true));
                    }
                });
            });

            ui.add_space(6.0);
            ui.horizontal_wrapped(|ui| {
                ui.label(
                    egui::RichText::new("Быстрый выбор:")
                        .size(12.0)
                        .color(egui::Color32::from_rgb(150, 160, 180)),
                );
                for (name, preset) in HotkeySpec::presets() {
                    let active = settings.hotkey == preset;
                    if ui.selectable_label(active, name).clicked() {
                        let _ = self.cmd_tx.send(CoreCommand::SetHotkeyDirect {
                            spec: preset,
                            source: "Preset",
                        });
                    }
                }
            });

            ui.add_space(6.0);
            ui.horizontal_wrapped(|ui| {
                ui.label(
                    egui::RichText::new("Выбрать вручную:")
                        .size(12.0)
                        .color(egui::Color32::from_rgb(150, 160, 180)),
                );
                ui.add_enabled(!self.manual_mod_only, egui::Checkbox::new(&mut self.manual_ctrl, "Ctrl"));
                ui.add_enabled(!self.manual_mod_only, egui::Checkbox::new(&mut self.manual_alt, "Alt"));
                ui.add_enabled(!self.manual_mod_only, egui::Checkbox::new(&mut self.manual_shift, "Shift"));
                ui.add_enabled(!self.manual_mod_only, egui::Checkbox::new(&mut self.manual_win, "Win"));

                let choices = HotkeySpec::manual_key_choices();
                let current_label = choices
                    .iter()
                    .find(|(_, vk, mo)| *vk == self.manual_vk && *mo == self.manual_mod_only)
                    .map(|(lbl, _, _)| lbl.clone())
                    .unwrap_or_else(|| crate::settings::vk_display_name(self.manual_vk));

                egui::ComboBox::from_id_salt("manual_hotkey_vk_combo")
                    .width(175.0)
                    .selected_text(current_label)
                    .show_ui(ui, |ui| {
                        for (lbl, vk, mod_only) in &choices {
                            let sel = self.manual_vk == *vk && self.manual_mod_only == *mod_only;
                            if ui.selectable_label(sel, lbl).clicked() {
                                self.manual_vk = *vk;
                                self.manual_mod_only = *mod_only;
                                if *mod_only {
                                    self.manual_ctrl = false;
                                    self.manual_alt = false;
                                    self.manual_shift = false;
                                    self.manual_win = false;
                                }
                            }
                        }
                    });

                if ui
                    .add(
                        egui::Button::new(
                            egui::RichText::new("Применить")
                                .color(egui::Color32::WHITE)
                                .strong(),
                        )
                        .fill(egui::Color32::from_rgb(37, 99, 235)),
                    )
                    .clicked()
                {
                    let spec = HotkeySpec {
                        vk_code: self.manual_vk,
                        ctrl: if self.manual_mod_only { false } else { self.manual_ctrl },
                        alt: if self.manual_mod_only { false } else { self.manual_alt },
                        shift: if self.manual_mod_only { false } else { self.manual_shift },
                        win: if self.manual_mod_only { false } else { self.manual_win },
                        is_modifier_only: self.manual_mod_only,
                    };
                    let _ = self.cmd_tx.send(CoreCommand::SetHotkeyDirect {
                        spec,
                        source: "Manual",
                    });
                }
            });

            if let Some((msg, is_err)) = &snap.hotkey_feedback {
                ui.add_space(4.0);
                ui.label(
                    egui::RichText::new(msg)
                        .size(12.0)
                        .color(if *is_err {
                            egui::Color32::from_rgb(248, 113, 113)
                        } else {
                            egui::Color32::from_rgb(56, 211, 159)
                        }),
                );
            }

            ui.add_space(8.0);
            ui.separator();
            ui.add_space(6.0);

            ui.label("Режим срабатывания:");
            ui.horizontal(|ui| {
                for mode in [TriggerMode::Hold, TriggerMode::Toggle] {
                    if ui
                        .radio_value(&mut settings.trigger_mode, mode, mode.title())
                        .changed()
                    {
                        changed = true;
                    }
                }
            });
            ui.label(
                egui::RichText::new(format!(
                    "{} Отмена записи — Esc.",
                    settings.trigger_mode.description()
                ))
                .size(12.0)
                .color(egui::Color32::from_rgb(145, 155, 175)),
            );
        });

        ui.add_space(12.0);
        section_title(ui, "Язык распознавания");
        card_frame(ui, |ui| {
            let choices = LanguageChoice::choices(&snap.available_languages);
            let current_title = choices
                .iter()
                .find(|c| c.code == settings.language_code)
                .map(|c| c.title.as_str())
                .unwrap_or("Выберите язык");

            egui::ComboBox::from_label("Язык речи")
                .width(280.0)
                .selected_text(current_title)
                .show_ui(ui, |ui| {
                    for choice in &choices {
                        if ui
                            .selectable_value(
                                &mut settings.language_code,
                                choice.code.clone(),
                                &choice.title,
                            )
                            .changed()
                        {
                            changed = true;
                        }
                    }
                });

            ui.add_space(8.0);
            egui::ComboBox::from_label("Стиль диктовки")
                .width(280.0)
                .selected_text(settings.active_profile.title())
                .show_ui(ui, |ui| {
                    for &prof in DictationProfile::all() {
                        if ui
                            .selectable_value(&mut settings.active_profile, prof, prof.title())
                            .changed()
                        {
                            changed = true;
                        }
                    }
                });
            ui.label(
                egui::RichText::new(settings.active_profile.description())
                    .size(11.5)
                    .color(egui::Color32::from_rgb(145, 155, 175)),
            );
        });

        ui.add_space(12.0);
        section_title(ui, "Проверка диктовки и диагностика");
        card_frame(ui, |ui| {
            ui.horizontal(|ui| {
                if ui.button("Проверить, всё ли работает").clicked() {
                    let model_ok = matches!(snap.phase, DictationPhase::Idle | DictationPhase::Recording | DictationPhase::Transcribing);
                    let mic_ok = !snap.input_devices.is_empty();
                    let hk_ok = snap.settings.hotkey.vk_code != 0;
                    let mut checks = vec![
                        (
                            model_ok,
                            if model_ok {
                                format!("Языковая модель загружена ({})", snap.settings.active_model_id)
                            } else {
                                "Модель ещё загружается или не найдена — проверьте вкладку «Языки»".into()
                            },
                        ),
                        (
                            mic_ok,
                            if mic_ok {
                                format!("Микрофон найден (доступно устройств: {})", snap.input_devices.len())
                            } else {
                                "Микрофон не обнаружен — проверьте подключение и доступ в Windows".into()
                            },
                        ),
                        (
                            hk_ok,
                            format!("Горячая клавиша настроена: {}", snap.settings.hotkey.display_name()),
                        ),
                        (
                            true,
                            format!(
                                "Плавающая кнопка: {} • Живая расшифровка: {}",
                                if snap.settings.floating_button_enabled { "Вкл" } else { "Выкл" },
                                if snap.settings.streaming_live_preview { "Вкл" } else { "Выкл" },
                            ),
                        ),
                    ];
                    if snap.settings.local_ai.enabled {
                        let ok = crate::replacements::is_localhost_url(&snap.settings.local_ai.endpoint_url);
                        checks.push((
                            ok,
                            if ok {
                                format!("Локальный ИИ-редактор включён ({})", snap.settings.local_ai.model_name)
                            } else {
                                "Адрес локального ИИ должен указывать на 127.0.0.1 / localhost".into()
                            },
                        ));
                    }
                    self.self_check_results = Some(checks);
                }
                if self.self_check_results.is_some() && ui.button("Скрыть проверку").clicked() {
                    self.self_check_results = None;
                }
            });

            if let Some(checks) = &self.self_check_results {
                ui.add_space(6.0);
                for (ok, line) in checks {
                    let (icon, col) = if *ok {
                        ("✓", egui::Color32::from_rgb(56, 211, 159))
                    } else {
                        ("!", egui::Color32::from_rgb(251, 191, 36))
                    };
                    ui.horizontal(|ui| {
                        ui.label(egui::RichText::new(icon).strong().color(col));
                        ui.label(egui::RichText::new(line).size(12.0).color(col));
                    });
                }
                ui.add_space(6.0);
                ui.separator();
            }

            ui.add_space(4.0);
            ui.label(
                egui::RichText::new(format!(
                    "Нажмите {} (или плавающую кнопку / «Диктовать» сверху) и скажите фразу — текст появится ниже:",
                    settings.hotkey.display_name()
                ))
                .size(12.0)
                .color(egui::Color32::from_rgb(145, 155, 175)),
            );
            ui.add_space(4.0);
            ui.add(
                egui::TextEdit::multiline(&mut self.test_dictation_text)
                    .hint_text("Здесь появится проверочный текст диктовки…")
                    .desired_rows(3)
                    .desired_width(f32::INFINITY),
            );
            if !self.test_dictation_text.is_empty() {
                ui.add_space(4.0);
                ui.horizontal(|ui| {
                    if ui.button("Копировать").clicked() {
                        clipboard::copy_to_clipboard(&self.test_dictation_text);
                    }
                    if ui.button("Очистить").clicked() {
                        self.test_dictation_text.clear();
                    }
                });
            }
        });

        ui.add_space(12.0);
        section_title(ui, "Система и приватность");
        card_frame(ui, |ui| {
            let mut autostart_val = snap.launch_at_login;
            if ui
                .checkbox(
                    &mut autostart_val,
                    "Запускать Говорун при входе в Windows (свёрнуто в трей)",
                )
                .changed()
            {
                let _ = self.cmd_tx.send(CoreCommand::SetLaunchAtLogin(autostart_val));
            }
            if let Some(err) = &snap.launch_at_login_error {
                ui.label(
                    egui::RichText::new(err)
                        .size(12.0)
                        .color(egui::Color32::from_rgb(248, 113, 113)),
                );
            }

            if ui
                .checkbox(
                    &mut settings.offline_mode,
                    "Режим «Полностью офлайн» (отключить любые сетевые проверки обновлений)",
                )
                .changed()
            {
                changed = true;
            }

            ui.add_enabled_ui(!settings.offline_mode, |ui| {
                if ui
                    .checkbox(
                        &mut settings.auto_check_updates,
                        "Автоматически проверять обновления программы и языков (раз в сутки)",
                    )
                    .changed()
                {
                    changed = true;
                }
            });
        });

        ui.add_space(10.0);
        card_frame(ui, |ui| {
            egui::CollapsingHeader::new("Для специалистов (диагностика и лог)")
                .default_open(false)
                .show(ui, |ui| {
                    ui.label(
                        egui::RichText::new(format!(
                            "Движок tinyasr v{} • Сборка: {} • Модель: {} • Данные: {}",
                            TinyAsrEngine::library_version(),
                            autostart::arch_label(),
                            settings.active_model_id,
                            crate::settings::app_data_dir().display()
                        ))
                        .size(11.5)
                        .color(egui::Color32::from_rgb(130, 140, 160)),
                    );
                    ui.add_space(6.0);
                    ui.horizontal(|ui| {
                        if ui.button("Копировать лог").clicked() {
                            let lines = diag::recent_lines().join("\r\n");
                            clipboard::copy_to_clipboard(&lines);
                        }
                        #[cfg(windows)]
                        if ui.button("Открыть папку лога").clicked() {
                            let p = diag::log_path();
                            let _ = std::process::Command::new("explorer.exe")
                                .arg(format!("/select,{}", p.display()))
                                .spawn();
                        }
                    });
                    ui.label(
                        egui::RichText::new(
                            "Подсказка: в окнах, запущенных от имени Администратора, Windows блокирует вставку без прав админа — текст остаётся в буфере обмена.",
                        )
                        .size(11.0)
                        .color(egui::Color32::from_rgb(135, 145, 165)),
                    );
                    ui.add_space(6.0);
                    let lines = diag::recent_lines();
                    let tail: String = lines
                        .iter()
                        .rev()
                        .take(12)
                        .rev()
                        .cloned()
                        .collect::<Vec<_>>()
                        .join("\n");
                    egui::ScrollArea::vertical()
                        .id_salt("diag_log_scroll")
                        .max_height(110.0)
                        .show(ui, |ui| {
                            ui.label(
                                egui::RichText::new(if tail.is_empty() {
                                    "Лог пока пуст"
                                } else {
                                    &tail
                                })
                                .monospace()
                                .size(11.0)
                                .color(egui::Color32::from_rgb(165, 180, 200)),
                            );
                        });
                });
        });

        if changed {
            let _ = self.cmd_tx.send(CoreCommand::ApplySettings(settings));
        }
    }

    fn render_audio_tab(&mut self, ui: &mut egui::Ui, snap: &UiSnapshot) {
        let mut settings = snap.settings.clone();
        let mut changed = false;

        section_title(ui, "Микрофон и проверка громкости");
        card_frame(ui, |ui| {
            ui.horizontal(|ui| {
                let selected_label = if settings.preferred_mic_name.is_empty() {
                    "Системный микрофон по умолчанию".to_string()
                } else {
                    settings.preferred_mic_name.clone()
                };

                egui::ComboBox::from_id_salt("mic_combo")
                    .width(340.0)
                    .selected_text(selected_label)
                    .show_ui(ui, |ui| {
                        if ui
                            .selectable_value(
                                &mut settings.preferred_mic_name,
                                String::new(),
                                "Системный микрофон по умолчанию",
                            )
                            .changed()
                        {
                            changed = true;
                        }
                        for dev in &snap.input_devices {
                            if ui
                                .selectable_value(
                                    &mut settings.preferred_mic_name,
                                    dev.clone(),
                                    dev,
                                )
                                .changed()
                            {
                                changed = true;
                            }
                        }
                    });

                if ui.button("Обновить").clicked() {
                    let _ = self.cmd_tx.send(CoreCommand::RefreshDevices);
                }
            });

            ui.add_space(8.0);
            ui.horizontal(|ui| {
                let can_test = snap.phase == DictationPhase::Idle || snap.mic_test_active;
                let btn_label = if snap.mic_test_active {
                    "Остановить тест микрофона"
                } else {
                    "Проверить микрофон"
                };
                if ui
                    .add_enabled(can_test, egui::Button::new(btn_label))
                    .clicked()
                {
                    let _ = self.cmd_tx.send(CoreCommand::ToggleMicTest);
                }

                if snap.mic_test_active {
                    let lvl = snap.mic_test_level.clamp(0.0, 1.0);
                    let (hint, color) = if lvl < 0.06 {
                        ("Тихо — скажите пару слов", egui::Color32::from_rgb(148, 163, 184))
                    } else if lvl < 0.85 {
                        ("Отличный уровень!", egui::Color32::from_rgb(56, 211, 159))
                    } else {
                        ("Слишком громко", egui::Color32::from_rgb(251, 146, 60))
                    };
                    ui.add(
                        egui::ProgressBar::new(lvl)
                            .desired_width(160.0)
                            .fill(color),
                    );
                    ui.label(egui::RichText::new(hint).size(12.0).color(color));
                }
            });
            if let Some(err) = &snap.mic_test_error {
                ui.label(
                    egui::RichText::new(err)
                        .size(12.0)
                        .color(egui::Color32::from_rgb(248, 113, 113)),
                );
            }

            ui.add_space(6.0);
            if ui
                .checkbox(
                    &mut settings.mute_other_audio,
                    "Приглушать звук компьютера (музыку / видео) на время записи",
                )
                .changed()
            {
                changed = true;
            }
            if ui
                .checkbox(
                    &mut settings.play_sounds,
                    "Звуковые сигналы начала, завершения и отмены",
                )
                .changed()
            {
                changed = true;
            }
            if ui
                .checkbox(
                    &mut settings.streaming_live_preview,
                    "Живая расшифровка прямо во время речи (мгновенный вывод слов)",
                )
                .changed()
            {
                changed = true;
            }
            ui.add_enabled_ui(settings.streaming_live_preview && !settings.copy_only, |ui| {
                if ui
                    .checkbox(
                        &mut settings.live_type_into_field,
                        "Печатать слова сразу в активное поле во время речи (как в Dictator)",
                    )
                    .changed()
                {
                    changed = true;
                }
            });
        });

        ui.add_space(12.0);
        section_title(ui, "Умная обработка текста");
        card_frame(ui, |ui| {
            if ui
                .checkbox(
                    &mut settings.voice_commands_enabled,
                    "Голосовые команды: «новый абзац», «новая строка», «следующий пункт», «отменить последнее»",
                )
                .changed()
            {
                changed = true;
            }
            if ui
                .checkbox(
                    &mut settings.smart_self_correction,
                    "Чистка оговорок и списков («в пятницу, нет, в субботу» → «в субботу», «во-первых… во-вторых…»)",
                )
                .changed()
            {
                changed = true;
            }
            if ui
                .checkbox(
                    &mut settings.format_numbers_and_dates,
                    "Оформлять числа, валюту и даты («двадцать пять тысяч рублей» → 25 000 ₽)",
                )
                .changed()
            {
                changed = true;
            }
            if ui
                .checkbox(
                    &mut settings.remove_filler_words,
                    "Убирать слова-паразиты («эээ», «ммм», лишние «ну,», «типа,», «короче,»)",
                )
                .changed()
            {
                changed = true;
            }
            if ui
                .checkbox(
                    &mut settings.strip_trailing_period,
                    "Не ставить точку в конце фразы (удобно для мессенджеров)",
                )
                .changed()
            {
                changed = true;
            }
            if ui
                .checkbox(
                    &mut settings.append_trailing_space,
                    "Добавлять пробел в конце вставленного текста",
                )
                .changed()
            {
                changed = true;
            }

            ui.add_space(6.0);
            let sample_raw =
                "Эээ, встреча в пятницу, нет, в субботу на двадцать пять тысяч рублей. Новый абзац следующий пункт проверить гитеа.";
            let sample_out = process_dictated_text(sample_raw, &settings);
            egui::Frame::NONE
                .fill(egui::Color32::from_rgb(17, 21, 30))
                .corner_radius(egui::CornerRadius::same(6))
                .inner_margin(egui::Margin::same(8))
                .show(ui, |ui| {
                    ui.label(
                        egui::RichText::new(format!("Пример фразы: «{sample_raw}»"))
                            .size(11.5)
                            .color(egui::Color32::from_rgb(140, 150, 170)),
                    );
                    ui.label(
                        egui::RichText::new(format!("Результат:\n{}", sample_out.trim()))
                            .size(12.0)
                            .color(egui::Color32::from_rgb(186, 230, 253)),
                    );
                });
        });

        ui.add_space(12.0);
        section_title(ui, "Живая интонация (эмоции голоса, 100% локально)");
        card_frame(ui, |ui| {
            if ui
                .checkbox(
                    &mut settings.prosody.enabled,
                    "Анализировать интонацию и громкость голоса (автокалибровка под ваш микрофон)",
                )
                .changed()
            {
                changed = true;
            }
            ui.add_enabled_ui(settings.prosody.enabled, |ui| {
                if ui
                    .checkbox(
                        &mut settings.prosody.questions,
                        "Ставить «?» при повышении тона голоса в конце фразы",
                    )
                    .changed()
                {
                    changed = true;
                }
                if ui
                    .checkbox(
                        &mut settings.prosody.exclamations,
                        "Ставить «!» при эмоциональной или громкой речи",
                    )
                    .changed()
                {
                    changed = true;
                }
                if ui
                    .checkbox(
                        &mut settings.prosody.emphasis_caps,
                        "Выделять КАПСОМ резко акцентированные голосом слова",
                    )
                    .changed()
                {
                    changed = true;
                }
            });
            ui.label(
                egui::RichText::new(
                    "Работает мгновенно (~1 мс) прямо по звуку и таймингам слов без скачивания дополнительных нейросетей.",
                )
                .size(11.5)
                .color(egui::Color32::from_rgb(145, 155, 175)),
            );
        });

        ui.add_space(12.0);
        card_frame(ui, |ui| {
            egui::CollapsingHeader::new("Локальный ИИ-редактор (опционально, 100% на вашем ПК)")
                .default_open(settings.local_ai.enabled)
                .show(ui, |ui| {
                    ui.label(
                        egui::RichText::new(
                            "Базовая умная редактура уже работает мгновенно без скачивания. Если на ПК установлен Ollama или LM Studio (например qwen2.5:3b), можно подключить его здесь — запросы идут строго на 127.0.0.1 и никуда не отправляются.",
                        )
                        .size(11.5)
                        .color(egui::Color32::from_rgb(145, 155, 175)),
                    );
                    ui.add_space(6.0);
                    if ui
                        .checkbox(
                            &mut settings.local_ai.enabled,
                            "Включить дополнительную редактуру через локальный ИИ",
                        )
                        .changed()
                    {
                        changed = true;
                    }
                    ui.horizontal(|ui| {
                        ui.label("Адрес (localhost):");
                        if ui
                            .add(
                                egui::TextEdit::singleline(&mut settings.local_ai.endpoint_url)
                                    .desired_width(280.0),
                            )
                            .changed()
                        {
                            changed = true;
                        }
                    });
                    ui.horizontal(|ui| {
                        ui.label("Модель:");
                        if ui
                            .add(
                                egui::TextEdit::singleline(&mut settings.local_ai.model_name)
                                    .desired_width(180.0),
                            )
                            .changed()
                        {
                            changed = true;
                        }
                        if ui
                            .add_enabled(
                                !snap.local_ai_testing,
                                egui::Button::new(if snap.local_ai_testing {
                                    "Проверка…"
                                } else {
                                    "Проверить локальный ИИ"
                                }),
                            )
                            .clicked()
                        {
                            let _ = self.cmd_tx.send(CoreCommand::ApplySettings(settings.clone()));
                            let _ = self.cmd_tx.send(CoreCommand::TestLocalAi);
                        }
                    });
                    ui.label(
                        egui::RichText::new("Своя инструкция (необязательно — если пусто, подбирается под профиль):")
                            .size(11.5)
                            .color(egui::Color32::from_rgb(145, 155, 175)),
                    );
                    if ui
                        .add(
                            egui::TextEdit::singleline(&mut settings.local_ai.custom_prompt)
                                .hint_text("Например: Пиши максимально кратко и структурируй в список")
                                .desired_width(f32::INFINITY),
                        )
                        .changed()
                    {
                        changed = true;
                    }
                    if let Some((msg, is_err)) = &snap.local_ai_status {
                        ui.add_space(4.0);
                        ui.label(
                            egui::RichText::new(msg).size(12.0).color(if *is_err {
                                egui::Color32::from_rgb(248, 113, 113)
                            } else {
                                egui::Color32::from_rgb(56, 211, 159)
                            }),
                        );
                    }
                });
        });

        ui.add_space(12.0);
        section_title(ui, "Вставка текста и качество распознавания");
        card_frame(ui, |ui| {
            if ui
                .checkbox(
                    &mut settings.copy_only,
                    "Только копировать в буфер обмена (не нажимать Ctrl+V)",
                )
                .changed()
            {
                changed = true;
            }
            ui.add_enabled_ui(!settings.copy_only, |ui| {
                if ui
                    .checkbox(
                        &mut settings.restore_clipboard,
                        "Возвращать прежнее содержимое буфера обмена после вставки",
                    )
                    .changed()
                {
                    changed = true;
                }
            });
            if settings.copy_only {
                ui.label(
                    egui::RichText::new("Возврат буфера отключён, пока включён режим «Только копировать».")
                        .size(11.0)
                        .color(egui::Color32::from_rgb(140, 150, 170)),
                );
            }

            ui.add_space(8.0);
            ui.label("Качество распознавания:");
            ui.horizontal(|ui| {
                for (val, label) in [
                    (1usize, "Максимальная скорость"),
                    (4usize, "Баланс (рекомендуется)"),
                    (8usize, "Повышенная точность"),
                ] {
                    let selected = if val == 1 {
                        settings.beam_width <= 2
                    } else if val == 4 {
                        settings.beam_width > 2 && settings.beam_width <= 6
                    } else {
                        settings.beam_width > 6
                    };
                    if ui.selectable_label(selected, label).clicked() {
                        settings.beam_width = val;
                        changed = true;
                    }
                }
            });
        });

        if changed {
            let _ = self.cmd_tx.send(CoreCommand::ApplySettings(settings));
        }
    }

    fn render_audio_files_tab(&mut self, ui: &mut egui::Ui, snap: &UiSnapshot) {
        section_title(ui, "Расшифровка аудиофайлов (100% локально)");
        card_frame(ui, |ui| {
            ui.label(
                egui::RichText::new(
                    "Перетащите аудиофайл прямо в это окно (.mp3, .wav, .ogg, .m4a, .flac, .aac — записи созвонов, интервью или голосовые из Telegram) либо выберите файл кнопкой ниже.",
                )
                .size(12.5)
                .color(egui::Color32::from_rgb(175, 190, 210)),
            );
            ui.add_space(8.0);

            ui.horizontal(|ui| {
                let busy = snap.file_transcribing || snap.phase != DictationPhase::Idle;
                if ui
                    .add_enabled(!busy, egui::Button::new("Выбрать аудиофайл…"))
                    .clicked()
                {
                    let tx = self.cmd_tx.clone();
                    thread::spawn(move || {
                        if let Some(path) = pick_audio_file_native() {
                            let _ = tx.send(CoreCommand::TranscribeFile(path));
                        }
                    });
                }

                ui.add(
                    egui::TextEdit::singleline(&mut self.manual_file_path)
                        .hint_text("Или вставьте путь к файлу…")
                        .desired_width(240.0),
                );
                if ui
                    .add_enabled(
                        !busy && !self.manual_file_path.trim().is_empty(),
                        egui::Button::new("Расшифровать"),
                    )
                    .clicked()
                {
                    let p = std::path::PathBuf::from(
                        self.manual_file_path.trim().trim_matches('"'),
                    );
                    self.file_save_feedback = None;
                    let _ = self.cmd_tx.send(CoreCommand::TranscribeFile(p));
                }
            });

            if snap.file_transcribing {
                ui.add_space(8.0);
                ui.label(format!("Расшифровка «{}»…", snap.file_name));
                ui.add(egui::ProgressBar::new(snap.file_progress).show_percentage());
            }

            if let Some((msg, is_err)) = &snap.file_status {
                ui.add_space(6.0);
                ui.label(
                    egui::RichText::new(msg).size(12.0).color(if *is_err {
                        egui::Color32::from_rgb(248, 113, 113)
                    } else {
                        egui::Color32::from_rgb(56, 211, 159)
                    }),
                );
            }
        });

        if !snap.file_result_text.is_empty() {
            ui.add_space(10.0);
            section_title(ui, "Результат расшифровки");
            card_frame(ui, |ui| {
                ui.horizontal(|ui| {
                    if ui.button("Копировать текст").clicked() {
                        clipboard::copy_to_clipboard(&snap.file_result_text);
                        self.file_save_feedback = Some("Текст скопирован в буфер обмена.".into());
                    }
                    if let Some(src_path) = &snap.file_last_path {
                        if ui.button("Сохранить .txt рядом с файлом").clicked() {
                            let txt_path = src_path.with_extension("txt");
                            match std::fs::write(&txt_path, &snap.file_result_text) {
                                Ok(()) => {
                                    self.file_save_feedback = Some(format!(
                                        "Сохранено: {}",
                                        txt_path.display()
                                    ));
                                }
                                Err(e) => {
                                    self.file_save_feedback =
                                        Some(format!("Ошибка сохранения: {e}"));
                                }
                            }
                        }
                    }
                });
                if let Some(fb) = &self.file_save_feedback {
                    ui.label(
                        egui::RichText::new(fb)
                            .size(11.5)
                            .color(egui::Color32::from_rgb(56, 211, 159)),
                    );
                }
                ui.add_space(6.0);
                let mut view_text = snap.file_result_text.clone();
                ui.add(
                    egui::TextEdit::multiline(&mut view_text)
                        .desired_rows(12)
                        .desired_width(f32::INFINITY),
                );
            });
        }
    }

    fn render_hud_tab(&mut self, ui: &mut egui::Ui, snap: &UiSnapshot) {
        let mut settings = snap.settings.clone();
        let mut changed = false;

        section_title(ui, "Индикатор записи");
        card_frame(ui, |ui| {
            ui.label("Расположение на экране:");
            ui.horizontal(|ui| {
                for &pos in HudPosition::all() {
                    if ui
                        .radio_value(&mut settings.hud_position, pos, pos.title())
                        .changed()
                    {
                        changed = true;
                    }
                }
            });

            ui.add_space(10.0);
            ui.label("Стиль анимации (60 кадров/с, поверх окон без перехвата фокуса):");
            ui.add_space(4.0);
            for &style in HudAnimationStyle::all() {
                ui.horizontal(|ui| {
                    if ui
                        .radio_value(&mut settings.hud_animation, style, style.title())
                        .changed()
                    {
                        changed = true;
                    }
                    ui.label(
                        egui::RichText::new(format!("— {}", style.subtitle()))
                            .size(12.0)
                            .color(egui::Color32::from_rgb(145, 155, 175)),
                    );
                });
            }

            ui.add_space(10.0);
            if ui
                .add_enabled(
                    settings.hud_position != HudPosition::Off,
                    egui::Button::new("Показать предпросмотр (2.5 сек)"),
                )
                .clicked()
            {
                let _ = self.cmd_tx.send(CoreCommand::PreviewHud);
            }
        });

        ui.add_space(12.0);
        section_title(ui, "Плавающая кнопка диктовки");
        card_frame(ui, |ui| {
            if ui
                .checkbox(
                    &mut settings.floating_button_enabled,
                    "Показывать плавающую кнопку микрофона поверх всех окон",
                )
                .changed()
            {
                changed = true;
            }
            ui.add_space(4.0);
            ui.label(
                egui::RichText::new(
                    "Нажмите и отпустите кнопку, чтобы начать диктовку; нажмите ещё раз — чтобы остановить и вставить текст.\nКнопку можно перетаскивать мышкой в любое место экрана — она не забирает фокус у активного окна.",
                )
                .size(12.0)
                .color(egui::Color32::from_rgb(145, 155, 175)),
            );
            if settings.floating_button_enabled {
                ui.add_space(8.0);
                if ui.button("Сбросить позицию кнопки").clicked() {
                    let _ = self.cmd_tx.send(CoreCommand::ResetFloatingButtonPos);
                }
            }
        });

        if changed {
            let _ = self.cmd_tx.send(CoreCommand::ApplySettings(settings));
        }
    }

    fn render_models_tab(&mut self, ui: &mut egui::Ui, snap: &UiSnapshot) {
        section_title(ui, "Языковые пакеты и обновления");
        card_frame(ui, |ui| {
            ui.horizontal(|ui| {
                if ui
                    .add_enabled(
                        !snap.is_checking_updates
                            && snap.downloading_model_id.is_none()
                            && !snap.settings.offline_mode,
                        egui::Button::new(if snap.is_checking_updates {
                            "Проверка…"
                        } else {
                            "Проверить обновления"
                        }),
                    )
                    .clicked()
                {
                    let _ = self.cmd_tx.send(CoreCommand::CheckUpdates);
                }

                if ui.button("Перезагрузить текущий язык").clicked() {
                    let _ = self.cmd_tx.send(CoreCommand::ReloadEngine);
                }
            });

            if snap.settings.offline_mode {
                ui.add_space(4.0);
                ui.label(
                    egui::RichText::new("Включён режим «Полностью офлайн» — загрузка обновлений отключена.")
                        .size(12.0)
                        .color(egui::Color32::from_rgb(251, 191, 36)),
                );
            }

            if let Some(banner) = &snap.model_banner {
                ui.add_space(6.0);
                ui.label(
                    egui::RichText::new(banner)
                        .color(egui::Color32::from_rgb(56, 211, 159)),
                );
            }
            if let Some(err) = &snap.model_error {
                ui.add_space(6.0);
                ui.label(
                    egui::RichText::new(err)
                        .color(egui::Color32::from_rgb(248, 113, 113)),
                );
            }
            if let Some(dl_id) = &snap.downloading_model_id {
                ui.add_space(6.0);
                ui.label(format!("Загрузка и проверка файла «{dl_id}»…"));
                ui.add(egui::ProgressBar::new(snap.download_progress).show_percentage());
            }

            if let Some(eng) = &snap.engine_status {
                ui.add_space(6.0);
                let short_sha: String = eng.latest_commit.chars().take(7).collect();
                let msg = if eng.has_engine_update() {
                    format!("Доступно обновление распознавания ({short_sha}).")
                } else {
                    format!("Модуль распознавания актуален ({short_sha}).")
                };
                ui.label(
                    egui::RichText::new(msg)
                        .size(12.0)
                        .color(if eng.has_engine_update() {
                            egui::Color32::from_rgb(251, 191, 36)
                        } else {
                            egui::Color32::from_rgb(145, 155, 175)
                        }),
                );
            }
        });

        ui.add_space(10.0);

        // Installed models
        section_title(ui, "Установленные языки");
        card_frame(ui, |ui| {
            for info in &snap.installed_models {
                ui.horizontal(|ui| {
                    let is_active = snap.settings.active_model_id == info.id;
                    ui.label(
                        egui::RichText::new(&info.id)
                            .strong()
                            .color(if is_active {
                                egui::Color32::from_rgb(125, 211, 252)
                            } else {
                                egui::Color32::WHITE
                            }),
                    );
                    if is_active {
                        ui.label(
                            egui::RichText::new("(активен)")
                                .size(12.0)
                                .color(egui::Color32::from_rgb(56, 211, 159)),
                        );
                    }
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if !info.is_bundled_only && !is_active {
                            if ui.button("Удалить").clicked() {
                                let _ = self.cmd_tx.send(CoreCommand::RemoveModel(info.id.clone()));
                            }
                        }
                        if !is_active {
                            if ui.button("Выбрать").clicked() {
                                let _ = self.cmd_tx.send(CoreCommand::SwitchModel(info.id.clone()));
                            }
                        }
                    });
                });
            }

            if let Some(vad) = &snap.remote_vad {
                ui.separator();
                ui.horizontal(|ui| {
                    ui.label("Детектор речи (определение пауз)");
                    ui.label(
                        egui::RichText::new(vad.human_size())
                            .size(12.0)
                            .color(egui::Color32::from_rgb(145, 155, 175)),
                    );
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        let label = if snap.has_vad_update {
                            "Обновить"
                        } else {
                            "Переустановить"
                        };
                        if ui
                            .add_enabled(
                                snap.downloading_model_id.is_none() && !snap.settings.offline_mode,
                                egui::Button::new(label),
                            )
                            .clicked()
                        {
                            let _ = self.cmd_tx.send(CoreCommand::DownloadModel {
                                model: vad.clone(),
                                activate_after: false,
                            });
                        }
                    });
                });
            }
        });

        if !snap.remote_models.is_empty() {
            ui.add_space(10.0);
            section_title(ui, "Доступные языки");
            card_frame(ui, |ui| {
                for remote in &snap.remote_models {
                    let installed = snap.installed_models.iter().any(|m| m.id == remote.id);
                    let has_upd = snap.updatable_model_ids.contains(&remote.id);

                    ui.horizontal(|ui| {
                        ui.vertical(|ui| {
                            ui.label(egui::RichText::new(remote.human_description()).strong());
                            ui.label(
                                egui::RichText::new(format!(
                                    "{} • {}",
                                    remote.human_size(),
                                    remote.id
                                ))
                                .size(11.5)
                                .color(egui::Color32::from_rgb(145, 155, 175)),
                            );
                        });
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            let busy =
                                snap.downloading_model_id.is_some() || snap.settings.offline_mode;
                            if has_upd {
                                if ui.add_enabled(!busy, egui::Button::new("Обновить")).clicked() {
                                    let _ = self.cmd_tx.send(CoreCommand::DownloadModel {
                                        model: remote.clone(),
                                        activate_after: false,
                                    });
                                }
                            } else if !installed {
                                if ui.add_enabled(!busy, egui::Button::new("Скачать")).clicked() {
                                    let _ = self.cmd_tx.send(CoreCommand::DownloadModel {
                                        model: remote.clone(),
                                        activate_after: true,
                                    });
                                }
                            } else {
                                ui.label(
                                    egui::RichText::new("Установлен")
                                        .size(12.0)
                                        .color(egui::Color32::from_rgb(56, 211, 159)),
                                );
                            }
                        });
                    });
                    ui.separator();
                }
            });
        }
    }

    fn render_dictionary_tab(&mut self, ui: &mut egui::Ui, snap: &UiSnapshot) {
        let mut settings = snap.settings.clone();
        let mut changed = false;

        ui.horizontal(|ui| {
            section_title(ui, "Словарь автозамен");
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if ui.button("Импорт из буфера").clicked() {
                    match clipboard::read_clipboard_text() {
                        Some(raw) => match settings.merge_dictionary_json(&raw) {
                            Ok((r, s)) => {
                                changed = true;
                                self.dict_feedback = Some((
                                    format!("Импортировано: +{r} слов, +{s} шаблонов."),
                                    false,
                                ));
                            }
                            Err(e) => self.dict_feedback = Some((e, true)),
                        },
                        None => {
                            self.dict_feedback =
                                Some(("В буфере обмена нет текста словаря (JSON).".into(), true));
                        }
                    }
                }
                if ui.button("Экспорт в буфер").clicked() {
                    match settings.export_dictionary_json() {
                        Ok(json) => {
                            clipboard::copy_to_clipboard(&json);
                            self.dict_feedback = Some((
                                "Словарь и шаблоны скопированы в буфер (можно вставить на Mac или Android).".into(),
                                false,
                            ));
                        }
                        Err(e) => self.dict_feedback = Some((e, true)),
                    }
                }
            });
        });

        if let Some((msg, is_err)) = &self.dict_feedback {
            ui.label(
                egui::RichText::new(msg)
                    .size(12.0)
                    .color(if *is_err {
                        egui::Color32::from_rgb(248, 113, 113)
                    } else {
                        egui::Color32::from_rgb(56, 211, 159)
                    }),
            );
            ui.add_space(4.0);
        }

        card_frame(ui, |ui| {
            ui.horizontal(|ui| {
                ui.add(
                    egui::TextEdit::singleline(&mut self.new_rule_from)
                        .hint_text("Услышано (напр. гитеа)")
                        .desired_width(175.0),
                );
                ui.label("→");
                ui.add(
                    egui::TextEdit::singleline(&mut self.new_rule_to)
                        .hint_text("Заменить на (напр. Gitea)")
                        .desired_width(175.0),
                );
                if ui.button("Добавить").clicked() {
                    let from = self.new_rule_from.trim();
                    let to = self.new_rule_to.trim();
                    if !from.is_empty() && !to.is_empty() {
                        settings.replacements.push(ReplacementRule::new(from, to));
                        self.new_rule_from.clear();
                        self.new_rule_to.clear();
                        self.dict_feedback = None;
                        changed = true;
                    }
                }
            });

            ui.add_space(8.0);
            ui.separator();

            let mut delete_idx: Option<usize> = None;
            for (idx, rule) in settings.replacements.iter_mut().enumerate() {
                ui.push_id(rule.id, |ui| {
                    ui.horizontal(|ui| {
                        if ui.checkbox(&mut rule.enabled, "").changed() {
                            changed = true;
                        }
                        if ui
                            .add(egui::TextEdit::singleline(&mut rule.from).desired_width(135.0))
                            .changed()
                        {
                            changed = true;
                        }
                        ui.label("→");
                        if ui
                            .add(egui::TextEdit::singleline(&mut rule.to).desired_width(135.0))
                            .changed()
                        {
                            changed = true;
                        }
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            if ui.button("Удалить").clicked() {
                                delete_idx = Some(idx);
                            }
                            if ui
                                .checkbox(&mut rule.case_insensitive, "без регистра")
                                .changed()
                            {
                                changed = true;
                            }
                        });
                    });
                });
            }
            if let Some(i) = delete_idx {
                settings.replacements.remove(i);
                changed = true;
            }
        });

        ui.add_space(12.0);
        section_title(ui, "Голосовые шаблоны (сниппеты)");
        card_frame(ui, |ui| {
            ui.label(
                egui::RichText::new(
                    "Произнесите короткую кодовую фразу (например «моя почта» или «реквизиты») — Говорун вставит готовый текст целиком.",
                )
                .size(12.0)
                .color(egui::Color32::from_rgb(145, 155, 175)),
            );
            ui.add_space(6.0);
            ui.add(
                egui::TextEdit::singleline(&mut self.new_snippet_trigger)
                    .hint_text("Кодовая фраза (напр. моя почта)")
                    .desired_width(240.0),
            );
            ui.add_space(4.0);
            ui.add(
                egui::TextEdit::multiline(&mut self.new_snippet_expansion)
                    .hint_text("Текст, который нужно вставить (поддерживаются переносы строк)…")
                    .desired_rows(2)
                    .desired_width(f32::INFINITY),
            );
            ui.add_space(4.0);
            if ui.button("Добавить шаблон").clicked() {
                let trig = self.new_snippet_trigger.trim();
                let exp = self.new_snippet_expansion.trim();
                if !trig.is_empty() && !exp.is_empty() {
                    settings.voice_snippets.push(VoiceSnippet::new(trig, exp));
                    self.new_snippet_trigger.clear();
                    self.new_snippet_expansion.clear();
                    changed = true;
                }
            }

            if !settings.voice_snippets.is_empty() {
                ui.add_space(8.0);
                ui.separator();
                let mut del_sn: Option<usize> = None;
                for (idx, sn) in settings.voice_snippets.iter_mut().enumerate() {
                    ui.push_id(sn.id, |ui| {
                        ui.horizontal(|ui| {
                            if ui.checkbox(&mut sn.enabled, "").changed() {
                                changed = true;
                            }
                            if ui
                                .add(
                                    egui::TextEdit::singleline(&mut sn.trigger)
                                        .desired_width(180.0),
                                )
                                .changed()
                            {
                                changed = true;
                            }
                            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                if ui.button("Удалить").clicked() {
                                    del_sn = Some(idx);
                                }
                                if ui
                                    .checkbox(&mut sn.case_insensitive, "без регистра")
                                    .changed()
                                {
                                    changed = true;
                                }
                            });
                        });
                        if ui
                            .add(
                                egui::TextEdit::multiline(&mut sn.expansion)
                                    .desired_rows(2)
                                    .desired_width(f32::INFINITY),
                            )
                            .changed()
                        {
                            changed = true;
                        }
                        ui.add_space(6.0);
                    });
                }
                if let Some(i) = del_sn {
                    settings.voice_snippets.remove(i);
                    changed = true;
                }
            }
        });

        if changed {
            let _ = self.cmd_tx.send(CoreCommand::ApplySettings(settings));
        }
    }

    fn render_history_tab(&mut self, ui: &mut egui::Ui, snap: &UiSnapshot) {
        let mut settings = snap.settings.clone();
        let mut settings_changed = false;

        ui.horizontal(|ui| {
            section_title(ui, &format!("История диктовок ({})", snap.history.len()));
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if ui
                    .add_enabled(!snap.history.is_empty(), egui::Button::new("Очистить"))
                    .clicked()
                {
                    self.cleared_history_backup = Some(snap.history.clone());
                    let _ = self.cmd_tx.send(CoreCommand::ClearHistory);
                }
                if !snap.history.is_empty() && ui.button("Вставить последнюю").clicked() {
                    let _ = self.cmd_tx.send(CoreCommand::PasteLastDictation);
                }
            });
        });

        card_frame(ui, |ui| {
            ui.horizontal(|ui| {
                ui.add(
                    egui::TextEdit::singleline(&mut self.history_search)
                        .hint_text("Поиск по истории…")
                        .desired_width(220.0),
                );
                if !self.history_search.is_empty() && ui.button("✕").clicked() {
                    self.history_search.clear();
                }

                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    let ret_label = match settings.history_retention_days {
                        0 => "Не сохранять",
                        1 => "1 день",
                        7 => "7 дней",
                        30 => "30 дней",
                        _ => "Бессрочно",
                    };
                    egui::ComboBox::from_id_salt("history_retention_combo")
                        .width(120.0)
                        .selected_text(ret_label)
                        .show_ui(ui, |ui| {
                            for (days, lbl) in [
                                (0u32, "Не сохранять"),
                                (1, "1 день"),
                                (7, "7 дней"),
                                (30, "30 дней"),
                                (HISTORY_RETENTION_FOREVER, "Бессрочно"),
                            ] {
                                if ui
                                    .selectable_value(
                                        &mut settings.history_retention_days,
                                        days,
                                        lbl,
                                    )
                                    .changed()
                                {
                                    settings_changed = true;
                                }
                            }
                        });
                    ui.label(
                        egui::RichText::new("Хранить:")
                            .size(12.0)
                            .color(egui::Color32::from_rgb(145, 155, 175)),
                    );
                });
            });
        });

        if settings_changed {
            let _ = self.cmd_tx.send(CoreCommand::ApplySettings(settings));
        }

        if let Some(backup) = self.cleared_history_backup.clone() {
            ui.add_space(6.0);
            card_frame(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.label("История очищена.");
                    if ui.button("Отменить очистку").clicked() {
                        let _ = self.cmd_tx.send(CoreCommand::RestoreHistory(backup));
                        self.cleared_history_backup = None;
                    }
                    if ui.button("Скрыть").clicked() {
                        self.cleared_history_backup = None;
                    }
                });
            });
        }

        if let Some((from, to)) = self.learning_suggestion.clone() {
            ui.add_space(6.0);
            egui::Frame::NONE
                .fill(egui::Color32::from_rgb(20, 48, 42))
                .corner_radius(egui::CornerRadius::same(8))
                .inner_margin(egui::Margin::same(10))
                .show(ui, |ui| {
                    ui.horizontal(|ui| {
                        ui.label(
                            egui::RichText::new(format!(
                                "Запомнить замену «{from} → {to}» в словаре на будущее?"
                            ))
                            .strong()
                            .color(egui::Color32::from_rgb(110, 231, 183)),
                        );
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            if ui.button("Нет").clicked() {
                                self.learning_suggestion = None;
                            }
                            if ui.button("Запомнить").clicked() {
                                let mut s = snap.settings.clone();
                                if !s
                                    .replacements
                                    .iter()
                                    .any(|r| r.from.trim().eq_ignore_ascii_case(&from))
                                {
                                    s.replacements.push(ReplacementRule::new(from, to));
                                    let _ = self.cmd_tx.send(CoreCommand::ApplySettings(s));
                                }
                                self.learning_suggestion = None;
                            }
                        });
                    });
                });
        }

        ui.add_space(8.0);

        let query = self.history_search.trim().to_lowercase();
        let filtered: Vec<&DictationRecord> = snap
            .history
            .iter()
            .filter(|rec| query.is_empty() || rec.text.to_lowercase().contains(&query))
            .collect();

        if filtered.is_empty() {
            card_frame(ui, |ui| {
                ui.label(
                    egui::RichText::new(if snap.history.is_empty() {
                        "История пока пуста. Нажмите горячую клавишу или плавающую кнопку и продиктуйте фразу."
                    } else {
                        "По вашему запросу ничего не найдено."
                    })
                    .color(egui::Color32::from_rgb(145, 155, 175)),
                );
            });
            return;
        }

        for rec in filtered {
            card_frame(ui, |ui| {
                let is_editing = self.editing_history_id == Some(rec.id);
                ui.horizontal(|ui| {
                    let ts = rec
                        .created_at
                        .with_timezone(&Local)
                        .format("%d.%m %H:%M:%S")
                        .to_string();
                    ui.label(
                        egui::RichText::new(format!(
                            "{ts} • {} • {:.1} с → {} мс",
                            rec.language.to_uppercase(),
                            rec.audio_duration_sec,
                            rec.recognition_time_ms
                        ))
                        .size(11.5)
                        .color(egui::Color32::from_rgb(140, 150, 170)),
                    );
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if ui.button("Удалить").clicked() {
                            let _ = self.cmd_tx.send(CoreCommand::DeleteHistoryItem(rec.id));
                        }
                        if !is_editing && ui.button("Исправить").clicked() {
                            self.editing_history_id = Some(rec.id);
                            self.editing_history_old = rec.text.clone();
                            self.editing_history_draft = rec.text.clone();
                        }
                        if ui.button("Копировать").clicked() {
                            clipboard::copy_to_clipboard(&rec.text);
                        }
                    });
                });
                ui.add_space(3.0);
                if is_editing {
                    ui.add(
                        egui::TextEdit::multiline(&mut self.editing_history_draft)
                            .desired_rows(2)
                            .desired_width(f32::INFINITY),
                    );
                    ui.add_space(4.0);
                    ui.horizontal(|ui| {
                        if ui.button("Сохранить правку").clicked() {
                            let new_txt = self.editing_history_draft.trim().to_string();
                            if !new_txt.is_empty() && new_txt != self.editing_history_old {
                                if let Some(pair) =
                                    suggest_replacement_from_edit(&self.editing_history_old, &new_txt)
                                {
                                    self.learning_suggestion = Some(pair);
                                }
                                let _ = self.cmd_tx.send(CoreCommand::UpdateHistoryItem {
                                    id: rec.id,
                                    new_text: new_txt,
                                });
                            }
                            self.editing_history_id = None;
                        }
                        if ui.button("Отмена").clicked() {
                            self.editing_history_id = None;
                        }
                    });
                } else {
                    ui.label(egui::RichText::new(&rec.text).size(13.5));
                }
            });
            ui.add_space(6.0);
        }
    }
}

struct UiSnapshot {
    phase: DictationPhase,
    status_message: String,
    settings: StoredSettings,
    history: Vec<DictationRecord>,
    input_devices: Vec<String>,
    available_languages: Vec<String>,
    launch_at_login: bool,
    launch_at_login_error: Option<String>,
    is_capturing_hotkey: bool,
    hotkey_feedback: Option<(String, bool)>,
    is_checking_updates: bool,
    downloading_model_id: Option<String>,
    download_progress: f32,
    model_error: Option<String>,
    model_banner: Option<String>,
    installed_models: Vec<crate::model_manager::InstalledModelInfo>,
    remote_models: Vec<RemoteTinyAsrModel>,
    remote_vad: Option<RemoteTinyAsrModel>,
    engine_status: Option<crate::model_manager::RemoteEngineStatus>,
    latest_app_release: Option<RemoteAppRelease>,
    has_vad_update: bool,
    has_any_update: bool,
    updatable_model_ids: Vec<String>,
    mic_test_active: bool,
    mic_test_level: f32,
    mic_test_error: Option<String>,
    local_ai_testing: bool,
    local_ai_status: Option<(String, bool)>,
    file_transcribing: bool,
    file_progress: f32,
    file_name: String,
    file_last_path: Option<std::path::PathBuf>,
    file_result_text: String,
    file_status: Option<(String, bool)>,
}

impl From<&SharedUiState> for UiSnapshot {
    fn from(s: &SharedUiState) -> Self {
        let updatable_model_ids = s
            .model_manager
            .installed_models
            .keys()
            .filter(|id| s.model_manager.has_update_for(id))
            .cloned()
            .collect();
        let has_app_upd = s
            .model_manager
            .latest_app_release
            .as_ref()
            .is_some_and(|r| r.is_update_available());
        Self {
            phase: s.phase.clone(),
            status_message: s.status_message.clone(),
            settings: s.settings.clone(),
            history: s.history.clone(),
            input_devices: s.input_devices.clone(),
            available_languages: s.available_languages.clone(),
            launch_at_login: s.launch_at_login,
            launch_at_login_error: s.launch_at_login_error.clone(),
            is_capturing_hotkey: s.is_capturing_hotkey,
            hotkey_feedback: s.hotkey_feedback.clone(),
            is_checking_updates: s.is_checking_updates,
            downloading_model_id: s.downloading_model_id.clone(),
            download_progress: s.download_progress,
            model_error: s.model_error.clone(),
            model_banner: s.model_banner.clone(),
            installed_models: s.model_manager.installed_models.values().cloned().collect(),
            remote_models: s.model_manager.remote_models.clone(),
            remote_vad: s.model_manager.remote_vad.clone(),
            engine_status: s.model_manager.engine_status.clone(),
            latest_app_release: s.model_manager.latest_app_release.clone(),
            has_vad_update: s.model_manager.has_vad_update(),
            has_any_update: s.model_manager.has_any_update() || has_app_upd,
            updatable_model_ids,
            mic_test_active: s.mic_test_active,
            mic_test_level: s.mic_test_level,
            mic_test_error: s.mic_test_error.clone(),
            local_ai_testing: s.local_ai_testing,
            local_ai_status: s.local_ai_status.clone(),
            file_transcribing: s.file_transcribing,
            file_progress: s.file_progress,
            file_name: s.file_name.clone(),
            file_last_path: s.file_last_path.clone(),
            file_result_text: s.file_result_text.clone(),
            file_status: s.file_status.clone(),
        }
    }
}

fn spawn_core_worker(
    mut store: SettingsStore,
    shared: Arc<Mutex<SharedUiState>>,
    cmd_tx: Sender<CoreCommand>,
    cmd_rx: mpsc::Receiver<CoreCommand>,
    egui_ctx: egui::Context,
    window_visible: Arc<AtomicBool>,
) {
    thread::Builder::new()
        .name("govorun-core".into())
        .spawn(move || {
            let engine = TinyAsrEngine::new();
            let mut recorder = AudioRecorder::new();
            let hud = HudController::new(store.settings.hud_position, store.settings.hud_animation);

            let init_btn_pos = match (
                store.settings.floating_button_x,
                store.settings.floating_button_y,
            ) {
                (Some(x), Some(y)) => Some((x, y)),
                _ => None,
            };
            let tx_btn = cmd_tx.clone();
            let floating_btn = FloatingButtonController::new(
                store.settings.floating_button_enabled,
                init_btn_pos,
                move |ev| match ev {
                    FloatingButtonEvent::ToggleRecording => {
                        diag::log("Floating button clicked -> ToggleRecording");
                        let _ = tx_btn.send(CoreCommand::ToggleRecordingManual);
                    }
                    FloatingButtonEvent::Moved(x, y) => {
                        diag::log(format!("Floating button moved -> ({x}, {y})"));
                        let _ = tx_btn.send(CoreCommand::FloatingButtonMoved(x, y));
                    }
                },
            );

            let tx_hk = cmd_tx.clone();
            let hotkey = HotkeyMonitor::start(
                store.settings.hotkey.clone(),
                store.settings.trigger_mode,
                move |ev| {
                    let _ = tx_hk.send(CoreCommand::Hotkey(ev));
                },
            );

            // Trigger initial model load + optional update check (skipped in offline mode)
            let _ = cmd_tx.send(CoreCommand::ReloadEngine);
            let should_auto = shared
                .lock()
                .map(|s| {
                    !s.settings.offline_mode
                        && s.settings.auto_check_updates
                        && s.model_manager.should_auto_check()
                })
                .unwrap_or(false);
            if should_auto {
                let _ = cmd_tx.send(CoreCommand::CheckUpdates);
            }

            let mut phase = DictationPhase::LoadingModel;
            let mut is_capturing = false;
            #[derive(Default)]
            struct LiveTypeState {
                target_hwnd: isize,
                active: bool,
                typed_chars: Vec<char>,
            }
            type StreamTuple = (
                Arc<AtomicBool>,
                Arc<Mutex<Option<LiveStreamingSession>>>,
                Arc<Mutex<LiveTypeState>>,
                thread::JoinHandle<()>,
            );
            let mut active_stream: Option<StreamTuple> = None;
            let mut active_recording_profile = DictationProfile::Business;
            let speaker_baseline = Arc::new(Mutex::new(SpeakerBaseline::default()));

            let commit_hotkey = |store: &mut SettingsStore,
                                 hotkey: &HotkeyMonitor,
                                 shared: &Arc<Mutex<SharedUiState>>,
                                 egui_ctx: &egui::Context,
                                 spec: HotkeySpec,
                                 source: &str,
                                 external_capture: bool| {
                let diag_snap = hotkey::take_capture_diag();
                if external_capture {
                    let main_vk = if spec.is_modifier_only {
                        None
                    } else {
                        Some(spec.vk_code)
                    };
                    hotkey.finish_external_capture(main_vk);
                } else if source == "Preset" || source == "Manual" {
                    hotkey.set_capture_mode(false);
                }
                store.settings.hotkey = spec.clone();
                let save_res = store.save_settings();
                hotkey.configure(spec.clone(), store.settings.trigger_mode);
                let label = spec.display_name();
                let feedback = match &save_res {
                    Ok(()) => {
                        diag::log(format!(
                            "Hotkey saved (source={source}, hook_events={}, lock_misses={}): '{label}'",
                            diag_snap.hook_events, diag_snap.lock_misses
                        ));
                        (format!("Сохранено: {label}"), false)
                    }
                    Err(err) => {
                        diag::log(format!("ERROR: {err}"));
                        (err.clone(), true)
                    }
                };
                if let Ok(mut st) = shared.lock() {
                    st.settings = store.settings.clone();
                    st.is_capturing_hotkey = false;
                    st.hotkey_feedback = Some(feedback);
                }
                egui_ctx.request_repaint();
            };

            let update_ui = |shared: &Arc<Mutex<SharedUiState>>,
                             phase: &DictationPhase,
                             msg: String,
                             tray_status: String,
                             ctx: &egui::Context,
                             win_vis: &Arc<AtomicBool>| {
                let mut tray_changed = false;
                if let Ok(mut st) = shared.lock() {
                    let rec = *phase == DictationPhase::Recording;
                    tray_changed =
                        st.last_tray_status != tray_status || st.last_tray_recording != rec;
                    st.phase = phase.clone();
                    st.status_message = msg;
                    st.last_tray_status = tray_status;
                    st.last_tray_recording = rec;
                }
                if tray_changed || win_vis.load(Ordering::Relaxed) {
                    ctx.request_repaint();
                }
            };

            let start_recording = |phase: &mut DictationPhase,
                                   recorder: &mut AudioRecorder,
                                   hud: &HudController,
                                   floating_btn: &FloatingButtonController,
                                   hotkey: &HotkeyMonitor,
                                   engine: &TinyAsrEngine,
                                   active_stream: &mut Option<StreamTuple>,
                                   active_recording_profile: &mut DictationProfile,
                                   cfg: &StoredSettings,
                                   shared: &Arc<Mutex<SharedUiState>>,
                                   ctx: &egui::Context,
                                   win_vis: &Arc<AtomicBool>| {
                if *phase != DictationPhase::Idle {
                    return;
                }
                if let Ok(mut st) = shared.lock() {
                    if st.mic_test_active {
                        recorder.stop_and_discard();
                        st.mic_test_active = false;
                        st.mic_test_level = 0.0;
                    }
                }
                let fg_proc = clipboard::active_process_name();
                *active_recording_profile = cfg.active_profile.resolve_for_app(fg_proc.as_deref());
                diag::log(format!(
                    "Start recording (app={:?}, profile={:?}, live={})",
                    fg_proc, *active_recording_profile, cfg.streaming_live_preview
                ));

                if cfg.play_sounds {
                    sound::play(SoundCue::Start);
                }
                if cfg.mute_other_audio {
                    sound::mute_output_if_needed();
                }
                let hud_cb = hud.clone();
                let btn_cb = floating_btn.clone();
                match recorder.start(
                    &cfg.preferred_mic_name,
                    Arc::new(move |level| {
                        hud_cb.show_recording(level);
                        btn_cb.set_recording_level(level);
                    }),
                ) {
                    Ok(()) => {
                        *phase = DictationPhase::Recording;
                        hotkey.set_recording(true);
                        hud.set_live_text("");
                        hud.show_recording(0.15);
                        floating_btn.set_mode(FloatingButtonMode::Recording { level: 0.15 });

                        if cfg.streaming_live_preview {
                            if let Ok(sess) =
                                engine.start_live_session(&cfg.language_code, cfg.beam_width)
                            {
                                let stop_flag = Arc::new(AtomicBool::new(false));
                                let sess_box = Arc::new(Mutex::new(Some(sess)));
                                let target_hwnd = if cfg.live_type_into_field && !cfg.copy_only {
                                    clipboard::foreground_target_for_live_typing().unwrap_or(0)
                                } else {
                                    0
                                };
                                let live_state = Arc::new(Mutex::new(LiveTypeState {
                                    target_hwnd,
                                    active: target_hwnd != 0,
                                    typed_chars: Vec::new(),
                                }));
                                let mut reader = recorder.sample_reader();
                                let stop_bg = stop_flag.clone();
                                let sess_bg = sess_box.clone();
                                let live_bg = live_state.clone();
                                let hud_bg = hud.clone();
                                let handle = thread::spawn(move || {
                                    while !stop_bg.load(Ordering::Relaxed) {
                                        let chunk = reader.take_new_samples();
                                        if !chunk.is_empty() {
                                            if let Ok(mut guard) = sess_bg.lock() {
                                                if let Some(s) = guard.as_mut() {
                                                    let live = s.push(&chunk);
                                                    if !live.is_empty() {
                                                        let mut showed_in_field = false;
                                                        if let Ok(mut ls) = live_bg.lock() {
                                                            if ls.active {
                                                                let hwnd = ls.target_hwnd;
                                                                if clipboard::send_live_diff(
                                                                    hwnd,
                                                                    &mut ls.typed_chars,
                                                                    &live,
                                                                ) {
                                                                    showed_in_field = true;
                                                                } else {
                                                                    ls.active = false;
                                                                }
                                                            }
                                                        }
                                                        if showed_in_field {
                                                            hud_bg.set_live_text("");
                                                        } else {
                                                            hud_bg.set_live_text(&live);
                                                        }
                                                    }
                                                }
                                            }
                                        }
                                        thread::sleep(Duration::from_millis(110));
                                    }
                                    // Final drain of remaining buffered samples before finish()
                                    let tail = reader.take_new_samples();
                                    if !tail.is_empty() {
                                        if let Ok(mut guard) = sess_bg.lock() {
                                            if let Some(s) = guard.as_mut() {
                                                let _ = s.push(&tail);
                                            }
                                        }
                                    }
                                });
                                *active_stream = Some((stop_flag, sess_box, live_state, handle));
                            }
                        }

                        update_ui(
                            shared,
                            phase,
                            format!("Запись речи ({})…", active_recording_profile.short_title()),
                            "запись речи…".into(),
                            ctx,
                            win_vis,
                        );
                    }
                    Err(err) => {
                        sound::restore_output_mute_if_needed();
                        if cfg.play_sounds {
                            sound::play(SoundCue::Error);
                        }
                        hud.show_error();
                        floating_btn.set_mode(FloatingButtonMode::Idle);
                        update_ui(
                            shared,
                            phase,
                            format!("Ошибка микрофона: {err}"),
                            "ошибка микрофона".into(),
                            ctx,
                            win_vis,
                        );
                    }
                }
            };

            let finish_recording = |phase: &mut DictationPhase,
                                    recorder: &mut AudioRecorder,
                                    hud: &HudController,
                                    floating_btn: &FloatingButtonController,
                                    hotkey: &HotkeyMonitor,
                                    active_stream: &mut Option<StreamTuple>,
                                    resolved_profile: DictationProfile,
                                    cfg: &StoredSettings,
                                    engine: &TinyAsrEngine,
                                    cmd_tx: &Sender<CoreCommand>,
                                    shared: &Arc<Mutex<SharedUiState>>,
                                    ctx: &egui::Context,
                                    win_vis: &Arc<AtomicBool>| {
                if *phase != DictationPhase::Recording {
                    return;
                }
                hotkey.set_recording(false);
                let (samples, peak_level) = recorder.stop_and_collect();
                sound::restore_output_mute_if_needed();
                let stream_opt = active_stream.take();
                let duration_sec = samples.len() as f64 / 16_000.0;

                if duration_sec < 0.15 {
                    if let Some((stop_flag, _, live_state, join)) = stream_opt {
                        stop_flag.store(true, Ordering::SeqCst);
                        let _ = join.join();
                        if let Ok(ls) = live_state.lock() {
                            if !ls.typed_chars.is_empty() {
                                let _ = clipboard::erase_live_chars(
                                    ls.target_hwnd,
                                    ls.typed_chars.len(),
                                );
                            }
                        }
                    }
                    *phase = DictationPhase::Idle;
                    hud.hide();
                    floating_btn.set_mode(FloatingButtonMode::Idle);
                    diag::log(format!("Recording too short ({duration_sec:.2}s), ignored"));
                    update_ui(
                        shared,
                        phase,
                        format!("Слишком короткая запись ({duration_sec:.2} с) — удерживайте клавишу во время речи"),
                        "готов".into(),
                        ctx,
                        win_vis,
                    );
                    return;
                }

                if peak_level < 0.004 {
                    diag::log(format!(
                        "WARN: captured audio is nearly silent (peak_level={peak_level:.4}) — check selected mic / Windows privacy"
                    ));
                }

                if cfg.play_sounds {
                    sound::play(SoundCue::Stop);
                }
                *phase = DictationPhase::Transcribing;
                hud.show_transcribing();
                floating_btn.set_mode(FloatingButtonMode::Transcribing);
                update_ui(
                    shared,
                    phase,
                    "Распознавание…".into(),
                    "распознавание…".into(),
                    ctx,
                    win_vis,
                );

                let eng = engine.clone();
                let langs = cfg.language_code.clone();
                let beam = cfg.beam_width;
                let cfg_clone = cfg.clone();
                let baseline_bg = speaker_baseline.clone();
                let tx = cmd_tx.clone();
                let ctx_bg = ctx.clone();
                let vis_bg = win_vis.clone();
                thread::spawn(move || {
                    let mut live_typed_hwnd = 0isize;
                    let mut live_typed_chars: Vec<char> = Vec::new();
                    let mut result = if let Some((stop_flag, sess_box, live_state, join)) = stream_opt {
                        stop_flag.store(true, Ordering::SeqCst);
                        let _ = join.join();
                        if let Ok(ls) = live_state.lock() {
                            live_typed_hwnd = ls.target_hwnd;
                            live_typed_chars = ls.typed_chars.clone();
                        }
                        let taken = sess_box.lock().ok().and_then(|mut g| g.take());
                        if let Some(sess) = taken {
                            Ok(sess.finish())
                        } else {
                            eng.transcribe(&samples, &langs, beam)
                        }
                    } else {
                        eng.transcribe(&samples, &langs, beam)
                    };

                    // Acoustic prosody analysis (rising `?`, loud `!`, emphatic CAPS)
                    if let Ok(ref mut tr) = result {
                        if cfg_clone.prosody.enabled
                            && resolved_profile != DictationProfile::Verbatim
                            && !tr.words.is_empty()
                            && !is_standalone_undo_command(&tr.text)
                        {
                            if let Ok(mut bl) = baseline_bg.lock() {
                                let (enhanced, hint) = prosody::apply_prosody(
                                    &tr.words,
                                    &samples,
                                    &cfg_clone.prosody,
                                    &mut bl,
                                );
                                if !enhanced.is_empty() {
                                    tr.text = enhanced;
                                }
                                if let Some(h) = hint {
                                    diag::log(format!("Prosody applied: {h}"));
                                }
                            }
                        }
                    }

                    // Optional localhost AI refinement on background thread (strictly 127.0.0.1)
                    if let Ok(ref mut tr) = result {
                        if cfg_clone.local_ai.enabled
                            && resolved_profile != DictationProfile::Verbatim
                            && !tr.text.trim().is_empty()
                            && !is_standalone_undo_command(&tr.text)
                        {
                            let pre = process_dictated_text_for_profile(
                                &tr.text,
                                &cfg_clone,
                                resolved_profile,
                            );
                            if let Ok(refined) =
                                refine_with_local_ai(&pre, &cfg_clone.local_ai, resolved_profile)
                            {
                                tr.text = refined;
                            }
                        }
                    }

                    let _ = tx.send(CoreCommand::TranscriptionDone {
                        result,
                        duration_sec,
                        resolved_profile,
                        live_typed_hwnd,
                        live_typed_chars,
                    });
                    if vis_bg.load(Ordering::Relaxed) {
                        ctx_bg.request_repaint();
                    }
                });
            };

            while let Ok(cmd) = cmd_rx.recv() {
                match cmd {
                    CoreCommand::Tray(TrayAction::Quit) => {
                        if let Some((stop_flag, _, _, join)) = active_stream.take() {
                            stop_flag.store(true, Ordering::SeqCst);
                            let _ = join.join();
                        }
                        recorder.stop_and_discard();
                        sound::restore_output_mute_if_needed();
                        hud.hide();
                        floating_btn.set_enabled(false);
                        break;
                    }
                    CoreCommand::Tray(TrayAction::ShowSettings) => {}
                    CoreCommand::Tray(TrayAction::PasteLastDictation)
                    | CoreCommand::PasteLastDictation => {
                        if let Some(last) = store.history.first() {
                            let mut text = last.text.clone();
                            if store.settings.append_trailing_space && !text.ends_with('\n') {
                                text.push(' ');
                            }
                            let outcome = clipboard::insert_text(
                                &text,
                                store.settings.copy_only,
                                store.settings.restore_clipboard,
                            );
                            let msg = match outcome {
                                InsertOutcome::Pasted => "Последняя диктовка вставлена повторно".into(),
                                _ => "Последняя диктовка скопирована в буфер обмена".into(),
                            };
                            update_ui(
                                &shared,
                                &phase,
                                msg,
                                "готов".into(),
                                &egui_ctx,
                                &window_visible,
                            );
                        }
                    }
                    CoreCommand::Tray(TrayAction::ToggleFloatingButton)
                    | CoreCommand::ToggleFloatingButton => {
                        store.settings.floating_button_enabled =
                            !store.settings.floating_button_enabled;
                        if let Err(err) = store.save_settings() {
                            diag::log(format!("ERROR: {err}"));
                        }
                        floating_btn.set_enabled(store.settings.floating_button_enabled);
                        if let Ok(mut st) = shared.lock() {
                            st.settings = store.settings.clone();
                        }
                        egui_ctx.request_repaint();
                    }
                    CoreCommand::Tray(TrayAction::CycleLanguage)
                    | CoreCommand::CycleLanguage => {
                        let choices = shared
                            .lock()
                            .map(|s| LanguageChoice::choices(&s.available_languages))
                            .unwrap_or_default();
                        if choices.len() > 1 {
                            let cur_idx = choices
                                .iter()
                                .position(|c| c.code == store.settings.language_code)
                                .unwrap_or(0);
                            let next = &choices[(cur_idx + 1) % choices.len()];
                            store.settings.language_code = next.code.clone();
                            if let Err(err) = store.save_settings() {
                                diag::log(format!("ERROR: {err}"));
                            }
                            if let Ok(mut st) = shared.lock() {
                                st.settings = store.settings.clone();
                            }
                            egui_ctx.request_repaint();
                        }
                    }
                    CoreCommand::ToggleMicTest => {
                        let currently_active = shared
                            .lock()
                            .map(|s| s.mic_test_active)
                            .unwrap_or(false);
                        if currently_active {
                            recorder.stop_and_discard();
                            if let Ok(mut st) = shared.lock() {
                                st.mic_test_active = false;
                                st.mic_test_level = 0.0;
                                st.mic_test_error = None;
                            }
                        } else if phase == DictationPhase::Idle {
                            let shared_lvl = shared.clone();
                            let ctx_lvl = egui_ctx.clone();
                            match recorder.start(
                                &store.settings.preferred_mic_name,
                                Arc::new(move |level| {
                                    if let Ok(mut st) = shared_lvl.lock() {
                                        st.mic_test_level = level;
                                    }
                                    ctx_lvl.request_repaint();
                                }),
                            ) {
                                Ok(()) => {
                                    if let Ok(mut st) = shared.lock() {
                                        st.mic_test_active = true;
                                        st.mic_test_error = None;
                                    }
                                }
                                Err(err) => {
                                    if let Ok(mut st) = shared.lock() {
                                        st.mic_test_active = false;
                                        st.mic_test_error = Some(err);
                                    }
                                }
                            }
                        }
                        egui_ctx.request_repaint();
                    }
                    CoreCommand::StopMicTest => {
                        let currently_active = shared
                            .lock()
                            .map(|s| s.mic_test_active)
                            .unwrap_or(false);
                        if currently_active {
                            recorder.stop_and_discard();
                            if let Ok(mut st) = shared.lock() {
                                st.mic_test_active = false;
                                st.mic_test_level = 0.0;
                            }
                        }
                    }
                    CoreCommand::Tray(TrayAction::ToggleRecording)
                    | CoreCommand::ToggleRecordingManual => {
                        diag::log(format!("ToggleRecordingManual received (phase={phase:?})"));
                        if phase == DictationPhase::Recording {
                            finish_recording(
                                &mut phase,
                                &mut recorder,
                                &hud,
                                &floating_btn,
                                &hotkey,
                                &mut active_stream,
                                active_recording_profile,
                                &store.settings,
                                &engine,
                                &cmd_tx,
                                &shared,
                                &egui_ctx,
                                &window_visible,
                            );
                        } else if phase == DictationPhase::Idle {
                            start_recording(
                                &mut phase,
                                &mut recorder,
                                &hud,
                                &floating_btn,
                                &hotkey,
                                &engine,
                                &mut active_stream,
                                &mut active_recording_profile,
                                &store.settings,
                                &shared,
                                &egui_ctx,
                                &window_visible,
                            );
                        }
                    }
                    CoreCommand::Hotkey(HotkeyEvent::HookVerified { injected }) => {
                        diag::log(format!(
                            "Hotkey hook active: first key received (injected={injected})"
                        ));
                    }
                    CoreCommand::Hotkey(ev) => {
                        diag::log(format!("Hotkey event: {ev:?} (phase={phase:?})"));
                        match ev {
                        HotkeyEvent::HookVerified { .. } => {}
                        HotkeyEvent::TriggerDown => match store.settings.trigger_mode {
                            TriggerMode::Hold => {
                                if phase == DictationPhase::Idle {
                                    start_recording(
                                        &mut phase,
                                        &mut recorder,
                                        &hud,
                                        &floating_btn,
                                        &hotkey,
                                        &engine,
                                        &mut active_stream,
                                        &mut active_recording_profile,
                                        &store.settings,
                                        &shared,
                                        &egui_ctx,
                                        &window_visible,
                                    );
                                }
                            }
                            TriggerMode::Toggle => {
                                if phase == DictationPhase::Idle {
                                    start_recording(
                                        &mut phase,
                                        &mut recorder,
                                        &hud,
                                        &floating_btn,
                                        &hotkey,
                                        &engine,
                                        &mut active_stream,
                                        &mut active_recording_profile,
                                        &store.settings,
                                        &shared,
                                        &egui_ctx,
                                        &window_visible,
                                    );
                                } else if phase == DictationPhase::Recording {
                                    finish_recording(
                                        &mut phase,
                                        &mut recorder,
                                        &hud,
                                        &floating_btn,
                                        &hotkey,
                                        &mut active_stream,
                                        active_recording_profile,
                                        &store.settings,
                                        &engine,
                                        &cmd_tx,
                                        &shared,
                                        &egui_ctx,
                                        &window_visible,
                                    );
                                }
                            }
                        },
                        HotkeyEvent::TriggerUp => {
                            if store.settings.trigger_mode == TriggerMode::Hold
                                && phase == DictationPhase::Recording
                            {
                                finish_recording(
                                    &mut phase,
                                    &mut recorder,
                                    &hud,
                                    &floating_btn,
                                    &hotkey,
                                    &mut active_stream,
                                    active_recording_profile,
                                    &store.settings,
                                    &engine,
                                    &cmd_tx,
                                    &shared,
                                    &egui_ctx,
                                    &window_visible,
                                );
                            }
                        }
                        HotkeyEvent::Cancel => {
                            if phase == DictationPhase::Recording {
                                if let Some((stop_flag, _, live_state, join)) = active_stream.take() {
                                    stop_flag.store(true, Ordering::SeqCst);
                                    let _ = join.join();
                                    if let Ok(ls) = live_state.lock() {
                                        if !ls.typed_chars.is_empty() {
                                            let _ = clipboard::erase_live_chars(
                                                ls.target_hwnd,
                                                ls.typed_chars.len(),
                                            );
                                        }
                                    }
                                }
                                hotkey.set_recording(false);
                                recorder.stop_and_discard();
                                sound::restore_output_mute_if_needed();
                                hud.hide();
                                floating_btn.set_mode(FloatingButtonMode::Idle);
                                if store.settings.play_sounds {
                                    sound::play(SoundCue::Cancel);
                                }
                                phase = DictationPhase::Idle;
                                update_ui(
                                    &shared,
                                    &phase,
                                    "Запись отменена".into(),
                                    "готов".into(),
                                    &egui_ctx,
                                    &window_visible,
                                );
                            }
                        }
                        HotkeyEvent::Captured(spec) => {
                            if is_capturing {
                                is_capturing = false;
                                commit_hotkey(
                                    &mut store,
                                    &hotkey,
                                    &shared,
                                    &egui_ctx,
                                    spec,
                                    "Hook",
                                    false,
                                );
                            }
                        }
                        HotkeyEvent::CaptureCancelled => {
                            if is_capturing {
                                is_capturing = false;
                                let d = hotkey::take_capture_diag();
                                diag::log(format!(
                                    "Hotkey capture cancelled (source=HookEsc, hook_events={}, lock_misses={})",
                                    d.hook_events, d.lock_misses
                                ));
                                if let Ok(mut st) = shared.lock() {
                                    st.is_capturing_hotkey = false;
                                }
                                egui_ctx.request_repaint();
                            }
                        }
                    }
                    }
                    CoreCommand::SetHotkeyDirect { spec, source } => {
                        is_capturing = false;
                        commit_hotkey(
                            &mut store,
                            &hotkey,
                            &shared,
                            &egui_ctx,
                            spec,
                            source,
                            false,
                        );
                    }
                    CoreCommand::CaptureHotkeyResult { spec, source } => {
                        if is_capturing {
                            is_capturing = false;
                            commit_hotkey(
                                &mut store,
                                &hotkey,
                                &shared,
                                &egui_ctx,
                                spec,
                                source,
                                true,
                            );
                        }
                    }
                    CoreCommand::CancelCaptureHotkey(reason) => {
                        if is_capturing {
                            is_capturing = false;
                            let d = hotkey::take_capture_diag();
                            hotkey.set_capture_mode(false);
                            diag::log(format!(
                                "Hotkey capture cancelled (reason={reason}, hook_events={}, lock_misses={})",
                                d.hook_events, d.lock_misses
                            ));
                            if let Ok(mut st) = shared.lock() {
                                st.is_capturing_hotkey = false;
                            }
                            egui_ctx.request_repaint();
                        }
                    }
                    CoreCommand::ApplySettings(new_settings) => {
                        let model_changed =
                            new_settings.active_model_id != store.settings.active_model_id;
                        let hotkey_changed = new_settings.hotkey != store.settings.hotkey
                            || new_settings.trigger_mode != store.settings.trigger_mode;
                        store.settings = new_settings;
                        store.prune_expired_history();
                        if let Err(err) = store.save_settings() {
                            diag::log(format!("ERROR: {err}"));
                        }
                        if hotkey_changed {
                            hotkey.configure(
                                store.settings.hotkey.clone(),
                                store.settings.trigger_mode,
                            );
                        }
                        hud.configure(store.settings.hud_position, store.settings.hud_animation);
                        floating_btn.set_enabled(store.settings.floating_button_enabled);
                        if let Ok(mut st) = shared.lock() {
                            st.settings = store.settings.clone();
                            st.history = store.history.clone();
                        }
                        if model_changed {
                            let _ = cmd_tx.send(CoreCommand::ReloadEngine);
                        }
                        egui_ctx.request_repaint();
                    }
                    CoreCommand::SwitchModel(id) => {
                        store.settings.active_model_id = id;
                        if let Err(err) = store.save_settings() {
                            diag::log(format!("ERROR: {err}"));
                        }
                        if let Ok(mut st) = shared.lock() {
                            st.settings = store.settings.clone();
                        }
                        let _ = cmd_tx.send(CoreCommand::ReloadEngine);
                    }
                    CoreCommand::ReloadEngine => {
                        phase = DictationPhase::LoadingModel;
                        floating_btn.set_mode(FloatingButtonMode::Busy);
                        let model_id = store.settings.active_model_id.clone();
                        update_ui(
                            &shared,
                            &phase,
                            format!("Загрузка модели {model_id}…"),
                            "загрузка модели…".into(),
                            &egui_ctx,
                            &window_visible,
                        );
                        let (asr_path, vad_path) = {
                            let guard = shared.lock().ok();
                            (
                                guard
                                    .as_ref()
                                    .and_then(|s| s.model_manager.resolve_model_file(&model_id)),
                                guard
                                    .as_ref()
                                    .and_then(|s| s.model_manager.resolve_vad_file()),
                            )
                        };
                        let eng = engine.clone();
                        let tx = cmd_tx.clone();
                        let ctx_bg = egui_ctx.clone();
                        let vis_bg = window_visible.clone();
                        thread::spawn(move || {
                            let res = match (asr_path, vad_path) {
                                (Some(asr), Some(vad)) => eng.load_models(&model_id, &asr, &vad),
                                _ => Err(format!(
                                    "Не найдены файлы модели ({model_id}.tzf и silero_vad.onnx). Проверьте вкладку «Модели»."
                                )),
                            };
                            let _ = tx.send(CoreCommand::EngineLoaded(res));
                            if vis_bg.load(Ordering::Relaxed) {
                                ctx_bg.request_repaint();
                            }
                        });
                    }
                    CoreCommand::EngineLoaded(res) => match res {
                        Ok(meta) => {
                            phase = DictationPhase::Idle;
                            floating_btn.set_mode(FloatingButtonMode::Idle);
                            let choices = LanguageChoice::choices(&meta.available_languages);
                            if !choices
                                .iter()
                                .any(|c| c.code == store.settings.language_code)
                            {
                                store.settings.language_code =
                                    choices.first().map(|c| c.code.clone()).unwrap_or_default();
                                if let Err(err) = store.save_settings() {
                                    diag::log(format!("ERROR: {err}"));
                                }
                            }
                            let langs = meta.available_languages.join(", ");
                            diag::log(format!(
                                "Engine ready: model={}, langs=[{}], threads={}",
                                meta.model_id, langs, meta.threads
                            ));
                            if let Ok(mut st) = shared.lock() {
                                st.available_languages = meta.available_languages;
                                st.settings = store.settings.clone();
                            }
                            update_ui(
                                &shared,
                                &phase,
                                format!(
                                    "Готов ({}: {}, {} потоков)",
                                    meta.model_id, langs, meta.threads
                                ),
                                "готов".into(),
                                &egui_ctx,
                                &window_visible,
                            );
                        }
                        Err(err) => {
                            phase = DictationPhase::ModelError(err.clone());
                            floating_btn.set_mode(FloatingButtonMode::Busy);
                            update_ui(
                                &shared,
                                &phase,
                                format!("Ошибка модели: {err}"),
                                "ошибка модели".into(),
                                &egui_ctx,
                                &window_visible,
                            );
                        }
                    },
                    CoreCommand::TranscriptionDone {
                        result,
                        duration_sec,
                        resolved_profile,
                        live_typed_hwnd,
                        mut live_typed_chars,
                    } => {
                        phase = DictationPhase::Idle;
                        floating_btn.set_mode(FloatingButtonMode::Idle);
                        match result {
                            Ok(tr) => {
                                if store.settings.voice_commands_enabled
                                    && is_standalone_undo_command(&tr.text)
                                {
                                    if !live_typed_chars.is_empty() {
                                        let _ = clipboard::erase_live_chars(
                                            live_typed_hwnd,
                                            live_typed_chars.len(),
                                        );
                                    }
                                    hud.hide();
                                    let undone = clipboard::send_ctrl_z();
                                    update_ui(
                                        &shared,
                                        &phase,
                                        if undone {
                                            "Отменено последнее действие (Ctrl+Z)".into()
                                        } else {
                                            "Команда «отменить последнее» распознана".into()
                                        },
                                        "готов".into(),
                                        &egui_ctx,
                                        &window_visible,
                                    );
                                    continue;
                                }
                                let text = process_dictated_text_for_profile(
                                    &tr.text,
                                    &store.settings,
                                    resolved_profile,
                                );
                                if text.trim().is_empty() {
                                    if !live_typed_chars.is_empty() {
                                        let _ = clipboard::erase_live_chars(
                                            live_typed_hwnd,
                                            live_typed_chars.len(),
                                        );
                                    }
                                    hud.hide();
                                    update_ui(
                                        &shared,
                                        &phase,
                                        "Речь не распознана".into(),
                                        "готов".into(),
                                        &egui_ctx,
                                        &window_visible,
                                    );
                                } else {
                                    let rec = DictationRecord {
                                        id: uuid::Uuid::new_v4(),
                                        created_at: chrono::Utc::now(),
                                        text: text.trim().to_string(),
                                        language: tr.detected_language.clone(),
                                        audio_duration_sec: duration_sec,
                                        recognition_time_ms: tr.elapsed_ms,
                                    };
                                    store.add_record(rec);
                                    if let Ok(mut st) = shared.lock() {
                                        st.history = store.history.clone();
                                    }

                                    diag::log(format!(
                                        "Transcribed ({}ms, {}, live_chars={}): {} chars",
                                        tr.elapsed_ms,
                                        tr.detected_language,
                                        live_typed_chars.len(),
                                        text.chars().count()
                                    ));

                                    let outcome = if !live_typed_chars.is_empty()
                                        && clipboard::is_foreground_hwnd(live_typed_hwnd)
                                    {
                                        if !text.contains('\n')
                                            && clipboard::send_live_diff(
                                                live_typed_hwnd,
                                                &mut live_typed_chars,
                                                &text,
                                            )
                                        {
                                            InsertOutcome::Pasted
                                        } else {
                                            let _ = clipboard::erase_live_chars(
                                                live_typed_hwnd,
                                                live_typed_chars.len(),
                                            );
                                            clipboard::insert_text(
                                                &text,
                                                store.settings.copy_only,
                                                store.settings.restore_clipboard,
                                            )
                                        }
                                    } else {
                                        clipboard::insert_text(
                                            &text,
                                            store.settings.copy_only,
                                            store.settings.restore_clipboard,
                                        )
                                    };
                                    if outcome == InsertOutcome::KeptInClipboardSelfWindow {
                                        if let Ok(mut st) = shared.lock() {
                                            st.self_dictation_buffer.push(text.trim().to_string());
                                        }
                                    }
                                    hud.hide();
                                    let status = match outcome {
                                        InsertOutcome::Pasted => format!(
                                            "Готово за {} мс ({})",
                                            tr.elapsed_ms, tr.detected_language
                                        ),
                                        InsertOutcome::CopiedOnly => format!(
                                            "Скопировано в буфер за {} мс ({})",
                                            tr.elapsed_ms, tr.detected_language
                                        ),
                                        InsertOutcome::KeptInClipboardSelfWindow => format!(
                                            "Распознано ({} мс) — текст в поле проверки и в буфере",
                                            tr.elapsed_ms
                                        ),
                                        InsertOutcome::KeptInClipboardElevatedTarget => {
                                            "Окно от Администратора — текст оставлен в буфере (вставьте Ctrl+V)".into()
                                        }
                                        InsertOutcome::ClipboardFailed => format!(
                                            "Распознано ({} мс), но буфер обмена занят",
                                            tr.elapsed_ms
                                        ),
                                    };
                                    update_ui(
                                        &shared,
                                        &phase,
                                        status,
                                        "готов".into(),
                                        &egui_ctx,
                                        &window_visible,
                                    );
                                }
                            }
                            Err(err) => {
                                if store.settings.play_sounds {
                                    sound::play(SoundCue::Error);
                                }
                                hud.show_error();
                                update_ui(
                                    &shared,
                                    &phase,
                                    format!("Ошибка распознавания: {err}"),
                                    "ошибка".into(),
                                    &egui_ctx,
                                    &window_visible,
                                );
                            }
                        }
                    }
                    CoreCommand::RefreshDevices => {
                        let devs = AudioRecorder::list_input_devices();
                        if let Ok(mut st) = shared.lock() {
                            st.input_devices = devs;
                        }
                        egui_ctx.request_repaint();
                    }
                    CoreCommand::SetLaunchAtLogin(enable) => {
                        let res = autostart::set_enabled(enable);
                        if let Ok(mut st) = shared.lock() {
                            st.launch_at_login = autostart::is_enabled();
                            st.launch_at_login_error = res.err();
                        }
                        egui_ctx.request_repaint();
                    }
                    CoreCommand::SetCaptureHotkey(capture) => {
                        is_capturing = capture;
                        diag::log(format!("Hotkey capture mode: {capture}"));
                        hotkey.set_capture_mode(capture);
                        if let Ok(mut st) = shared.lock() {
                            st.is_capturing_hotkey = capture;
                            if capture {
                                st.hotkey_feedback = None;
                            }
                        }
                        egui_ctx.request_repaint();
                    }
                    CoreCommand::PreviewHud => {
                        if phase == DictationPhase::Idle
                            && store.settings.hud_position != HudPosition::Off
                        {
                            let hud_bg = hud.clone();
                            thread::spawn(move || {
                                let start = Instant::now();
                                while start.elapsed() < Duration::from_millis(2500) {
                                    let t = start.elapsed().as_secs_f32();
                                    let sim =
                                        0.28 + 0.58 * (t * 4.4).sin().abs() * (0.65 + 0.35 * (t * 9.1).sin());
                                    hud_bg.show_recording(sim);
                                    thread::sleep(Duration::from_millis(32));
                                }
                                hud_bg.hide();
                            });
                        }
                    }
                    CoreCommand::FloatingButtonMoved(x, y) => {
                        store.settings.floating_button_x = Some(x);
                        store.settings.floating_button_y = Some(y);
                        if let Err(err) = store.save_settings() {
                            diag::log(format!("ERROR: {err}"));
                        }
                        if let Ok(mut st) = shared.lock() {
                            st.settings = store.settings.clone();
                        }
                    }
                    CoreCommand::ResetFloatingButtonPos => {
                        store.settings.floating_button_x = None;
                        store.settings.floating_button_y = None;
                        if let Err(err) = store.save_settings() {
                            diag::log(format!("ERROR: {err}"));
                        }
                        floating_btn.set_position(None);
                        if let Ok(mut st) = shared.lock() {
                            st.settings = store.settings.clone();
                        }
                        egui_ctx.request_repaint();
                    }
                    CoreCommand::CheckUpdates => {
                        if store.settings.offline_mode {
                            if let Ok(mut st) = shared.lock() {
                                st.model_error = Some(
                                    "Включён режим «Полностью офлайн» — отключите его в «Диктовка», чтобы проверить обновления."
                                        .into(),
                                );
                            }
                            egui_ctx.request_repaint();
                            continue;
                        }
                        let built_commit = {
                            let Ok(mut st) = shared.lock() else { continue };
                            if st.is_checking_updates {
                                continue;
                            }
                            st.is_checking_updates = true;
                            st.model_error = None;
                            st.model_banner = None;
                            st.model_manager
                                .build_info
                                .as_ref()
                                .map(|b| b.tinyasr_commit.clone())
                        };
                        egui_ctx.request_repaint();
                        let tx = cmd_tx.clone();
                        let ctx_bg = egui_ctx.clone();
                        thread::spawn(move || {
                            let res = ModelManager::fetch_updates_blocking(built_commit);
                            let _ = tx.send(CoreCommand::UpdatesChecked(res));
                            ctx_bg.request_repaint();
                        });
                    }
                    CoreCommand::UpdatesChecked(res) => {
                        if let Ok(mut st) = shared.lock() {
                            st.is_checking_updates = false;
                            match res {
                                Ok(outcome) => {
                                    let count = outcome.remote_models.len();
                                    st.model_manager.apply_check_outcome(outcome);
                                    if st.model_manager.has_model_or_vad_update() {
                                        st.model_banner = Some(
                                            "Найдены обновления моделей в dkaraush/tinyasr!".into(),
                                        );
                                    } else if let Some(eng) = st
                                        .model_manager
                                        .engine_status
                                        .as_ref()
                                        .filter(|e| e.has_engine_update())
                                    {
                                        let short: String =
                                            eng.latest_commit.chars().take(7).collect();
                                        st.model_banner = Some(format!(
                                            "Вышел новый коммит движка dkaraush/tinyasr ({short}). Скачайте обновление в GitHub Releases."
                                        ));
                                    } else {
                                        st.model_banner = Some(format!(
                                            "Установлены актуальные движок и модели ({count} в каталоге)."
                                        ));
                                    }
                                }
                                Err(err) => {
                                    st.model_error = Some(err);
                                }
                            }
                        }
                        egui_ctx.request_repaint();
                    }
                    CoreCommand::DownloadModel {
                        model,
                        activate_after,
                    } => {
                        let (models_dir, val_asr, val_vad) = {
                            let Ok(mut st) = shared.lock() else { continue };
                            if st.downloading_model_id.is_some() {
                                continue;
                            }
                            st.downloading_model_id = Some(model.id.clone());
                            st.download_progress = 0.03;
                            st.model_error = None;
                            st.model_banner = None;
                            let dir = st.model_manager.models_dir.clone();
                            let asr = st
                                .model_manager
                                .resolve_model_file(&st.settings.active_model_id)
                                .or_else(|| st.model_manager.resolve_model_file("en-ru-uk"));
                            let vad = st.model_manager.resolve_vad_file();
                            (dir, asr, vad)
                        };
                        egui_ctx.request_repaint();

                        let tx = cmd_tx.clone();
                        let ctx_bg = egui_ctx.clone();
                        thread::spawn(move || {
                            let tx_p = tx.clone();
                            let ctx_p = ctx_bg.clone();
                            let res = ModelManager::download_and_install_blocking(
                                &model,
                                &models_dir,
                                val_asr,
                                val_vad,
                                move |p| {
                                    let _ = tx_p.send(CoreCommand::DownloadProgress(p));
                                    ctx_p.request_repaint();
                                },
                            );
                            let _ = tx.send(CoreCommand::DownloadFinished {
                                model,
                                activate_after,
                                result: res,
                            });
                            ctx_bg.request_repaint();
                        });
                    }
                    CoreCommand::DownloadProgress(p) => {
                        if let Ok(mut st) = shared.lock() {
                            st.download_progress = p;
                        }
                    }
                    CoreCommand::DownloadFinished {
                        model,
                        activate_after,
                        result,
                    } => {
                        let mut reload = false;
                        if let Ok(mut st) = shared.lock() {
                            st.downloading_model_id = None;
                            st.download_progress = 0.0;
                            match result {
                                Ok(()) => {
                                    st.model_manager.mark_installed(&model);
                                    st.model_banner = Some(format!(
                                        "Модель «{}» проверена (SHA-1 OK) и установлена.",
                                        model.id
                                    ));
                                    if model.id == "silero_vad"
                                        || activate_after
                                        || store.settings.active_model_id == model.id
                                    {
                                        if model.id != "silero_vad" {
                                            store.settings.active_model_id = model.id.clone();
                                            if let Err(err) = store.save_settings() {
                                                diag::log(format!("ERROR: {err}"));
                                            }
                                            st.settings = store.settings.clone();
                                        }
                                        reload = true;
                                    }
                                }
                                Err(err) => {
                                    st.model_error = Some(err);
                                }
                            }
                        }
                        if reload {
                            let _ = cmd_tx.send(CoreCommand::ReloadEngine);
                        }
                        egui_ctx.request_repaint();
                    }
                    CoreCommand::RemoveModel(id) => {
                        if let Ok(mut st) = shared.lock() {
                            st.model_manager.remove_downloaded_model(&id);
                        }
                        egui_ctx.request_repaint();
                    }
                    CoreCommand::ClearHistory => {
                        store.clear_history();
                        if let Ok(mut st) = shared.lock() {
                            st.history.clear();
                        }
                        egui_ctx.request_repaint();
                    }
                    CoreCommand::DeleteHistoryItem(id) => {
                        store.delete_record(id);
                        if let Ok(mut st) = shared.lock() {
                            st.history = store.history.clone();
                        }
                        egui_ctx.request_repaint();
                    }
                    CoreCommand::UpdateHistoryItem { id, new_text } => {
                        store.update_record_text(id, new_text);
                        if let Ok(mut st) = shared.lock() {
                            st.history = store.history.clone();
                        }
                        egui_ctx.request_repaint();
                    }
                    CoreCommand::RestoreHistory(records) => {
                        store.restore_history(records);
                        if let Ok(mut st) = shared.lock() {
                            st.history = store.history.clone();
                        }
                        egui_ctx.request_repaint();
                    }
                    CoreCommand::TestLocalAi => {
                        if let Ok(mut st) = shared.lock() {
                            st.local_ai_testing = true;
                            st.local_ai_status = None;
                        }
                        let cfg = store.settings.local_ai.clone();
                        let tx = cmd_tx.clone();
                        let ctx_bg = egui_ctx.clone();
                        thread::spawn(move || {
                            let res = test_local_ai_connection(&cfg);
                            let _ = tx.send(CoreCommand::LocalAiTestDone(res));
                            ctx_bg.request_repaint();
                        });
                    }
                    CoreCommand::LocalAiTestDone(res) => {
                        if let Ok(mut st) = shared.lock() {
                            st.local_ai_testing = false;
                            st.local_ai_status = Some(match res {
                                Ok(msg) => (msg, false),
                                Err(err) => (err, true),
                            });
                        }
                        egui_ctx.request_repaint();
                    }
                    CoreCommand::TranscribeFile(path) => {
                        let file_name = path
                            .file_name()
                            .and_then(|n| n.to_str())
                            .unwrap_or("audio")
                            .to_string();
                        if let Ok(mut st) = shared.lock() {
                            if st.file_transcribing {
                                continue;
                            }
                            st.file_transcribing = true;
                            st.file_progress = 0.05;
                            st.file_name = file_name.clone();
                            st.file_status = None;
                        }
                        egui_ctx.request_repaint();

                        let eng = engine.clone();
                        let cfg = store.settings.clone();
                        let tx = cmd_tx.clone();
                        let ctx_bg = egui_ctx.clone();
                        thread::spawn(move || {
                            let res = (|| -> Result<(String, f64, u64), String> {
                                let (pcm, duration_sec) =
                                    audio_file::decode_audio_file_to_16k_mono(&path)?;
                                let tx_p = tx.clone();
                                let ctx_p = ctx_bg.clone();
                                let tr = eng.transcribe_with_progress(
                                    &pcm,
                                    &cfg.language_code,
                                    cfg.beam_width,
                                    move |p| {
                                        let _ = tx_p.send(CoreCommand::FileTranscribeProgress(
                                            0.15 + p * 0.85,
                                        ));
                                        ctx_p.request_repaint();
                                    },
                                )?;
                                let formatted = process_dictated_text_for_profile(
                                    &tr.text,
                                    &cfg,
                                    DictationProfile::Business,
                                )
                                .trim()
                                .to_string();
                                Ok((formatted, duration_sec, tr.elapsed_ms))
                            })();
                            let _ = tx.send(CoreCommand::FileTranscribeDone {
                                file_name,
                                path,
                                result: res,
                            });
                            ctx_bg.request_repaint();
                        });
                    }
                    CoreCommand::FileTranscribeProgress(p) => {
                        if let Ok(mut st) = shared.lock() {
                            st.file_progress = p.clamp(0.0, 1.0);
                        }
                    }
                    CoreCommand::FileTranscribeDone {
                        file_name,
                        path,
                        result,
                    } => {
                        if let Ok(mut st) = shared.lock() {
                            st.file_transcribing = false;
                            st.file_progress = 0.0;
                            match result {
                                Ok((text, dur, ms)) => {
                                    st.file_result_text = text.clone();
                                    st.file_last_path = Some(path);
                                    st.file_status = Some((
                                        format!(
                                            "Готово! «{file_name}» ({dur:.1} с) расшифрован за {ms} мс."
                                        ),
                                        false,
                                    ));
                                    if !text.is_empty() {
                                        store.add_record(DictationRecord {
                                            id: uuid::Uuid::new_v4(),
                                            created_at: chrono::Utc::now(),
                                            text,
                                            language: store.settings.language_code.clone(),
                                            audio_duration_sec: dur,
                                            recognition_time_ms: ms,
                                        });
                                        st.history = store.history.clone();
                                    }
                                }
                                Err(err) => {
                                    st.file_status = Some((err, true));
                                }
                            }
                        }
                        egui_ctx.request_repaint();
                    }
                }
            }
        })
        .ok();
}

#[cfg(windows)]
fn pick_audio_file_native() -> Option<std::path::PathBuf> {
    use std::os::windows::process::CommandExt;
    const CREATE_NO_WINDOW: u32 = 0x0800_0000;
    let script = concat!(
        "Add-Type -AssemblyName System.Windows.Forms; ",
        "$d = New-Object System.Windows.Forms.OpenFileDialog; ",
        "$d.Title = 'Выберите аудиофайл для расшифровки'; ",
        "$d.Filter = 'Аудиофайлы (*.mp3;*.wav;*.ogg;*.m4a;*.flac;*.aac;*.mp4)|*.mp3;*.wav;*.ogg;*.m4a;*.flac;*.aac;*.mp4|Все файлы (*.*)|*.*'; ",
        "if ($d.ShowDialog() -eq [System.Windows.Forms.DialogResult]::OK) { [Console]::OutputEncoding = [System.Text.Encoding]::UTF8; Write-Output $d.FileName }"
    );
    let out = std::process::Command::new("powershell.exe")
        .args(["-NoProfile", "-STA", "-Command", script])
        .creation_flags(CREATE_NO_WINDOW)
        .output()
        .ok()?;
    if !out.status.success() {
        return None;
    }
    let s = String::from_utf8_lossy(&out.stdout).trim().to_string();
    if s.is_empty() {
        None
    } else {
        Some(std::path::PathBuf::from(s))
    }
}

#[cfg(not(windows))]
fn pick_audio_file_native() -> Option<std::path::PathBuf> {
    None
}

fn open_external_url(url: &str) {
    if !ModelManager::is_allowed_download_url(url) {
        return;
    }
    #[cfg(windows)]
    {
        let _ = std::process::Command::new("cmd")
            .args(["/C", "start", "", url])
            .spawn();
    }
    #[cfg(not(windows))]
    let _ = url;
}

fn section_title(ui: &mut egui::Ui, title: &str) {
    ui.label(
        egui::RichText::new(title)
            .size(14.5)
            .strong()
            .color(egui::Color32::from_rgb(225, 232, 245)),
    );
    ui.add_space(5.0);
}

fn card_frame(ui: &mut egui::Ui, add_contents: impl FnOnce(&mut egui::Ui)) {
    egui::Frame::NONE
        .fill(egui::Color32::from_rgb(24, 28, 38))
        .stroke(egui::Stroke::new(1.0_f32, egui::Color32::from_rgb(40, 47, 64)))
        .corner_radius(egui::CornerRadius::same(8))
        .inner_margin(egui::Margin::same(12))
        .show(ui, |ui| {
            ui.set_min_width(ui.available_width());
            add_contents(ui);
        });
}

fn configure_visuals(ctx: &egui::Context) {
    let mut visuals = egui::Visuals::dark();
    visuals.window_corner_radius = egui::CornerRadius::same(8);
    visuals.selection.bg_fill = egui::Color32::from_rgb(37, 99, 235);
    ctx.set_visuals(visuals);
}

fn configure_fonts(ctx: &egui::Context) {
    // Load native Windows Segoe UI if available for crisp Cyrillic rendering
    #[cfg(windows)]
    {
        if let Ok(bytes) = std::fs::read("C:\\Windows\\Fonts\\segoeui.ttf") {
            let mut fonts = egui::FontDefinitions::default();
            fonts.font_data.insert(
                "segoe_ui".into(),
                egui::FontData::from_owned(bytes).into(),
            );
            fonts
                .families
                .entry(egui::FontFamily::Proportional)
                .or_default()
                .insert(0, "segoe_ui".into());
            ctx.set_fonts(fonts);
        }
    }
    #[cfg(not(windows))]
    let _ = ctx;
}

fn load_logo_texture(ctx: &egui::Context) -> Option<egui::TextureHandle> {
    let img = image::load_from_memory(APP_ICON_PNG).ok()?.into_rgba8();
    let (w, h) = img.dimensions();
    let color_img = egui::ColorImage::from_rgba_unmultiplied([w as usize, h as usize], &img);
    Some(ctx.load_texture("govorun_logo", color_img, egui::TextureOptions::LINEAR))
}

#[cfg(windows)]
fn extract_hwnd(cc: &eframe::CreationContext<'_>) -> isize {
    use raw_window_handle::{HasWindowHandle, RawWindowHandle};
    if let Ok(handle) = cc.window_handle() {
        if let RawWindowHandle::Win32(win32) = handle.as_raw() {
            return win32.hwnd.get();
        }
    }
    0
}

#[cfg(not(windows))]
fn extract_hwnd(_cc: &eframe::CreationContext<'_>) -> isize {
    0
}

fn egui_key_to_vk(key: egui::Key) -> Option<u32> {
    use egui::Key;
    let vk = match key {
        Key::A => 0x41,
        Key::B => 0x42,
        Key::C => 0x43,
        Key::D => 0x44,
        Key::E => 0x45,
        Key::F => 0x46,
        Key::G => 0x47,
        Key::H => 0x48,
        Key::I => 0x49,
        Key::J => 0x4A,
        Key::K => 0x4B,
        Key::L => 0x4C,
        Key::M => 0x4D,
        Key::N => 0x4E,
        Key::O => 0x4F,
        Key::P => 0x50,
        Key::Q => 0x51,
        Key::R => 0x52,
        Key::S => 0x53,
        Key::T => 0x54,
        Key::U => 0x55,
        Key::V => 0x56,
        Key::W => 0x57,
        Key::X => 0x58,
        Key::Y => 0x59,
        Key::Z => 0x5A,
        Key::Num0 => 0x30,
        Key::Num1 => 0x31,
        Key::Num2 => 0x32,
        Key::Num3 => 0x33,
        Key::Num4 => 0x34,
        Key::Num5 => 0x35,
        Key::Num6 => 0x36,
        Key::Num7 => 0x37,
        Key::Num8 => 0x38,
        Key::Num9 => 0x39,
        Key::F1 => 0x70,
        Key::F2 => 0x71,
        Key::F3 => 0x72,
        Key::F4 => 0x73,
        Key::F5 => 0x74,
        Key::F6 => 0x75,
        Key::F7 => 0x76,
        Key::F8 => 0x77,
        Key::F9 => 0x78,
        Key::F10 => 0x79,
        Key::F11 => 0x7A,
        Key::F12 => 0x7B,
        Key::Space => 0x20,
        Key::Tab => 0x09,
        Key::Insert => 0x2D,
        Key::Delete => 0x2E,
        Key::Home => 0x24,
        Key::End => 0x23,
        Key::PageUp => 0x21,
        Key::PageDown => 0x22,
        Key::Backtick => 0xC0,
        _ => return None,
    };
    Some(vk)
}
