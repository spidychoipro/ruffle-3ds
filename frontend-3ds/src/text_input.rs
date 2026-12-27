//! Text input via the 3DS system software keyboard (swkbd applet).
//!
//! Ruffle core already knows when an editable EditText gains focus: the
//! focus tracker calls `UiBackend::open_virtual_keyboard` on focus change
//! (and again when an already-focused field is clicked), and
//! `close_virtual_keyboard` when focus leaves it. Until now the 3DS
//! frontend used the default `NullUiBackend`, so those calls were no-ops
//! and there was no way to type into a game at all (e.g. the name /
//! crime fields in 감옥탈출).
//!
//! `SwkbdUiBackend` only records the request in a shared flag. The applet
//! itself is launched from the player loop (`launch_keyboard`), because
//! swkbd is a blocking library applet that needs `&Apt`/`&Gfx` and must
//! not run inside a core tick. On confirm, the entered text is fed back
//! as `PlayerEvent::TextInput` per char, exactly like a desktop IME
//! commit; on cancel nothing is sent and the field keeps its old text.
//! Clicking the field again re-opens the keyboard (core behaviour).
//!
//! Language: swkbd follows the console's system language/region, so a
//! Korean system shows the Korean keyboard. There is no per-app language
//! override in libctru's public API.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;

use ctru::applets::swkbd::{Button, ButtonConfig, Kind, SoftwareKeyboard};
use ctru::prelude::*;
use ruffle_core::backend::ui::{
    DialogResultFuture, FileDialogResult, FileFilter, FontDefinition, FullscreenError,
    LanguageIdentifier, MouseCursor, MultiDialogResultFuture, MultiFileDialogResult, UiBackend,
    US_ENGLISH,
};
use ruffle_core::events::{PlayerEvent, TextControlCode};
use ruffle_core::font::FontQuery;
use url::Url;

/// Shared "please open the keyboard" flag between the UI backend (called
/// from inside core ticks) and the player loop (which launches swkbd).
pub type KeyboardRequest = Arc<AtomicBool>;

pub fn new_request() -> KeyboardRequest {
    Arc::new(AtomicBool::new(false))
}

/// UiBackend that is `NullUiBackend` plus the virtual-keyboard hook.
pub struct SwkbdUiBackend {
    request: KeyboardRequest,
}

impl SwkbdUiBackend {
    pub fn new(request: KeyboardRequest) -> Self {
        Self { request }
    }
}

impl UiBackend for SwkbdUiBackend {
    fn mouse_visible(&self) -> bool {
        true
    }

    fn set_mouse_visible(&mut self, _visible: bool) {}

    fn set_mouse_cursor(&mut self, _cursor: MouseCursor) {}

    fn clipboard_content(&mut self) -> String {
        String::new()
    }

    fn set_clipboard_content(&mut self, _content: String) {}

    fn set_fullscreen(&mut self, _is_full: bool) -> Result<(), FullscreenError> {
        Ok(())
    }

    fn display_root_movie_download_failed_message(
        &self,
        _invalid_swf: bool,
        _fetch_error: String,
    ) {
    }

    fn message(&self, _message: &str) {}

    fn open_virtual_keyboard(&self) {
        self.request.store(true, Ordering::Relaxed);
    }

    fn close_virtual_keyboard(&self) {
        // Focus left the editable field before the loop got to launch
        // the applet (e.g. script moved focus in the same tick).
        self.request.store(false, Ordering::Relaxed);
    }

    fn language(&self) -> LanguageIdentifier {
        US_ENGLISH.clone()
    }

    fn display_unsupported_video(&self, _url: Url) {}

    fn load_device_font(&self, _query: &FontQuery, _register: &mut dyn FnMut(FontDefinition)) {}

    fn sort_device_fonts(
        &self,
        _query: &FontQuery,
        _register: &mut dyn FnMut(FontDefinition),
    ) -> Vec<FontQuery> {
        Vec::new()
    }

    fn display_file_open_dialog(
        &mut self,
        _filters: Vec<FileFilter>,
    ) -> Option<DialogResultFuture> {
        Some(Box::pin(async move { Ok(FileDialogResult::Canceled) }))
    }

    fn display_file_open_dialog_multiple(
        &mut self,
        _filters: Vec<FileFilter>,
    ) -> Option<MultiDialogResultFuture> {
        Some(Box::pin(async move { Ok(MultiFileDialogResult::Canceled) }))
    }

    fn display_file_save_dialog(
        &mut self,
        _file_name: String,
        _title: String,
    ) -> Option<DialogResultFuture> {
        None
    }

    fn close_file_dialog(&mut self) {}
}

/// If the core asked for the virtual keyboard, launch swkbd (blocking)
/// and feed the result into the player. Returns true if the applet ran,
/// so the caller can redraw the bottom screen and reseed input state.
///
/// Confirm (right button): each char is sent as `TextInput`, then an
/// Enter text-control so single-line fields that listen for Enter (and
/// AS `onChanged`/key handlers) see a completed entry.
/// Cancel (left button) / applet error: nothing is sent.
pub fn launch_keyboard_if_requested(
    request: &KeyboardRequest,
    apt: &Apt,
    gfx: &Gfx,
    player: &mut ruffle_core::Player,
) -> bool {
    if !request.swap(false, Ordering::Relaxed) {
        return false;
    }

    let mut keyboard = SoftwareKeyboard::new(Kind::Normal, ButtonConfig::LeftRight);
    keyboard.configure_button(Button::Left, "Cancel", false);
    keyboard.configure_button(Button::Right, "OK", true);
    // Name-entry fields are short; cap input so a stray paste-length
    // string cannot flood the field. 64 UTF-16 units is generous.
    keyboard.set_max_text_len(64);

    match keyboard.launch(apt, gfx) {
        Ok((text, Button::Right)) => {
            crate::rlog!("swkbd: confirmed {} char(s)", text.chars().count());
            for codepoint in text.chars() {
                if codepoint == '\n' || codepoint == '\r' {
                    continue;
                }
                player.handle_event(PlayerEvent::TextInput { codepoint });
            }
            player.handle_event(PlayerEvent::TextControl {
                code: TextControlCode::Enter,
            });
        }
        Ok((_, _button)) => {
            crate::rlog!("swkbd: cancelled");
        }
        Err(_error) => {
            crate::rlog!("swkbd: launch failed");
        }
    }
    true
}
