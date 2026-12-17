#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TrayAction {
    ToggleRecording,
    PasteLastDictation,
    ToggleFloatingButton,
    CycleLanguage,
    ShowSettings,
    Quit,
}

#[cfg(windows)]
mod imp {
    use super::TrayAction;
    use std::sync::mpsc::Sender;
    use tray_icon::menu::{Menu, MenuEvent, MenuItem, PredefinedMenuItem};
    use tray_icon::{Icon, MouseButton, MouseButtonState, TrayIcon, TrayIconBuilder, TrayIconEvent};

    pub const ICON_PNG: &[u8] = include_bytes!("../assets/icon-64.png");

    pub struct TrayController {
        _tray: TrayIcon,
        status_item: MenuItem,
        toggle_item: MenuItem,
        paste_last_item: MenuItem,
        floating_item: MenuItem,
        lang_item: MenuItem,
    }

    impl TrayController {
        pub fn new(
            tx: Sender<TrayAction>,
            on_wake: impl Fn() + Send + Sync + 'static,
        ) -> Result<Self, String> {
            let img = image::load_from_memory(ICON_PNG)
                .map_err(|e| format!("Ошибка загрузки иконки: {e}"))?
                .into_rgba8();
            let (w, h) = img.dimensions();
            let icon = Icon::from_rgba(img.into_raw(), w, h)
                .map_err(|e| format!("Ошибка создания иконки трея: {e}"))?;

            let menu = Menu::new();
            let status_item = MenuItem::new("Говорун: загрузка…", false, None);
            let toggle_item = MenuItem::new("Начать диктовку", true, None);
            let paste_last_item = MenuItem::new("Вставить последнюю диктовку ещё раз", false, None);
            let floating_item = MenuItem::new("Плавающая кнопка: Выкл", true, None);
            let lang_item = MenuItem::new("Язык: RU (переключить)", true, None);
            let settings_item = MenuItem::new("Открыть настройки…", true, None);
            let quit_item = MenuItem::new("Выход", true, None);

            let toggle_id = toggle_item.id().clone();
            let paste_last_id = paste_last_item.id().clone();
            let floating_id = floating_item.id().clone();
            let lang_id = lang_item.id().clone();
            let settings_id = settings_item.id().clone();
            let quit_id = quit_item.id().clone();

            let _ = menu.append(&status_item);
            let _ = menu.append(&PredefinedMenuItem::separator());
            let _ = menu.append(&toggle_item);
            let _ = menu.append(&paste_last_item);
            let _ = menu.append(&PredefinedMenuItem::separator());
            let _ = menu.append(&floating_item);
            let _ = menu.append(&lang_item);
            let _ = menu.append(&settings_item);
            let _ = menu.append(&PredefinedMenuItem::separator());
            let _ = menu.append(&quit_item);

            let tray = TrayIconBuilder::new()
                .with_menu(Box::new(menu))
                .with_tooltip("Говорун — локальная диктовка")
                .with_icon(icon)
                .build()
                .map_err(|e| format!("Не удалось создать иконку в трее: {e}"))?;

            let wake = std::sync::Arc::new(on_wake);
            let tx_menu = tx.clone();
            let wake_menu = wake.clone();
            MenuEvent::set_event_handler(Some(move |ev: MenuEvent| {
                if ev.id == toggle_id {
                    let _ = tx_menu.send(TrayAction::ToggleRecording);
                    wake_menu();
                } else if ev.id == paste_last_id {
                    let _ = tx_menu.send(TrayAction::PasteLastDictation);
                    wake_menu();
                } else if ev.id == floating_id {
                    let _ = tx_menu.send(TrayAction::ToggleFloatingButton);
                    wake_menu();
                } else if ev.id == lang_id {
                    let _ = tx_menu.send(TrayAction::CycleLanguage);
                    wake_menu();
                } else if ev.id == settings_id {
                    let _ = tx_menu.send(TrayAction::ShowSettings);
                    wake_menu();
                } else if ev.id == quit_id {
                    let _ = tx_menu.send(TrayAction::Quit);
                    wake_menu();
                }
            }));

            let tx_tray = tx;
            let wake_tray = wake;
            TrayIconEvent::set_event_handler(Some(move |ev: TrayIconEvent| {
                if let TrayIconEvent::Click {
                    button: MouseButton::Left,
                    button_state: MouseButtonState::Up,
                    ..
                }
                | TrayIconEvent::DoubleClick {
                    button: MouseButton::Left,
                    ..
                } = ev
                {
                    let _ = tx_tray.send(TrayAction::ShowSettings);
                    wake_tray();
                }
            }));

            Ok(Self {
                _tray: tray,
                status_item,
                toggle_item,
                paste_last_item,
                floating_item,
                lang_item,
            })
        }

        pub fn set_status(
            &self,
            status: &str,
            is_recording: bool,
            floating_enabled: bool,
            lang_label: &str,
            has_history: bool,
        ) {
            self.status_item.set_text(format!("Говорун: {status}"));
            self.toggle_item.set_text(if is_recording {
                "Остановить диктовку"
            } else {
                "Начать диктовку"
            });
            self.paste_last_item.set_enabled(has_history);
            self.floating_item.set_text(if floating_enabled {
                "Плавающая кнопка: Вкл"
            } else {
                "Плавающая кнопка: Выкл"
            });
            self.lang_item
                .set_text(format!("Язык: {lang_label} (переключить)"));
            let _ = self._tray.set_tooltip(Some(format!("Говорун — {status}")));
        }
    }
}

#[cfg(not(windows))]
mod imp {
    use super::TrayAction;
    use std::sync::mpsc::Sender;

    pub struct TrayController;

    impl TrayController {
        pub fn new(
            _tx: Sender<TrayAction>,
            _on_wake: impl Fn() + Send + Sync + 'static,
        ) -> Result<Self, String> {
            Ok(Self)
        }

        pub fn set_status(
            &self,
            _status: &str,
            _is_recording: bool,
            _floating_enabled: bool,
            _lang_label: &str,
            _has_history: bool,
        ) {
        }
    }
}

pub use imp::TrayController;
