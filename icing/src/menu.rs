//! The menu bar. A Mac app's menus are the system's own, and iced has no way to
//! make them, so they are built with the `muda` crate. The items are those that
//! every Mac app has, and "Settings…" with Command and the comma.
//!
//! Call [`install_once`] from the app's `update`: the bar can only be filled once
//! the app is running, because menus made before that are replaced by the window
//! layer's own. Then listen to [`events`].

use iced::futures::Stream;

/// What the menus and the About window say of an app.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct App {
    pub name: &'static str,
    pub version: &'static str,
    /// Such as "Copyright © 2026 Somebody".
    pub copyright: Option<&'static str>,
}

/// The id of the item "Settings…".
pub const SETTINGS: &str = "settings";

/// Fills the menu bar, the first time it is called. It has to be called on the
/// main thread. Elsewhere than on a Mac it does nothing.
pub fn install_once(app: App) {
    #[cfg(target_os = "macos")]
    {
        static INSTALLED: std::sync::Once = std::sync::Once::new();
        INSTALLED.call_once(|| {
            // Without its menus the app still works.
            let _ = system::install(app);
        });
    }
    #[cfg(not(target_os = "macos"))]
    let _ = app;
}

/// What is chosen in the menus, as messages. `message_of` says what the item
/// with an id asks for. The system does by itself what its own items say. Menus
/// that open under the pointer, made with `muda` as well, are heard here too.
pub fn events<Message: Send + 'static>(
    message_of: fn(&str) -> Option<Message>,
) -> impl Stream<Item = Message> {
    #[cfg(target_os = "macos")]
    {
        system::events(message_of)
    }
    #[cfg(not(target_os = "macos"))]
    {
        let _ = message_of;
        iced::futures::stream::pending()
    }
}

#[cfg(target_os = "macos")]
mod system {
    use super::{App, SETTINGS};
    use iced::futures::channel::mpsc;
    use iced::futures::{SinkExt, Stream, StreamExt};
    use muda::accelerator::{Accelerator, CMD_OR_CTRL, Code};
    use muda::{AboutMetadata, Menu, MenuEvent, MenuItem, PredefinedMenuItem, Submenu};
    use std::sync::Arc;

    pub fn install(app: App) -> Result<(), muda::Error> {
        let about = AboutMetadata {
            name: Some(app.name.to_string()),
            version: Some(app.version.to_string()),
            copyright: app.copyright.map(str::to_string),
            ..AboutMetadata::default()
        };
        let own = Submenu::with_items(
            app.name,
            true,
            &[
                &PredefinedMenuItem::about(None, Some(about)),
                &PredefinedMenuItem::separator(),
                &MenuItem::with_id(
                    SETTINGS,
                    "Settings\u{2026}",
                    true,
                    Some(Accelerator::new(CMD_OR_CTRL, Code::Comma)),
                ),
                &PredefinedMenuItem::separator(),
                &PredefinedMenuItem::services(None),
                &PredefinedMenuItem::separator(),
                &PredefinedMenuItem::hide(None),
                &PredefinedMenuItem::hide_others(None),
                &PredefinedMenuItem::show_all(None),
                &PredefinedMenuItem::separator(),
                &PredefinedMenuItem::quit(None),
            ],
        )?;
        let window = Submenu::with_items(
            "Window",
            true,
            &[
                &PredefinedMenuItem::minimize(None),
                &PredefinedMenuItem::zoom(None),
                &PredefinedMenuItem::separator(),
                &PredefinedMenuItem::close_window(None),
            ],
        )?;
        let menu = Menu::new();
        menu.append(&own)?;
        menu.append(&window)?;
        menu.init_for_nsapp();
        window.set_as_windows_menu_for_nsapp();
        // The menu bar points at these for as long as the app runs.
        std::mem::forget((menu, own, window));
        Ok(())
    }

    pub fn events<Message: Send + 'static>(
        message_of: fn(&str) -> Option<Message>,
    ) -> impl Stream<Item = Message> {
        iced::stream::channel(8, async move |mut output: mpsc::Sender<Message>| {
            let (sender, mut chosen) = mpsc::unbounded();
            MenuEvent::set_event_handler(Some(Arc::new(move |event: MenuEvent| {
                let _ = sender.unbounded_send(event);
            })));
            while let Some(event) = chosen.next().await {
                if let Some(message) = message_of(event.id().as_ref()) {
                    let _ = output.send(message).await;
                }
            }
        })
    }
}
