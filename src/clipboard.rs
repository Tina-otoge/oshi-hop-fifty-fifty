//! Text clipboard for save codes. Desktop: arboard; Android: miniquad (the activity's
//! clipboard service); web: the `web/oshi_clipboard.js` plugin, whose read is async, so
//! reading is a request followed by a poll on every platform.

/// Put `text` on the system clipboard.
pub fn set_text(text: &str) -> Result<(), String> {
    platform::set_text(text)
}

/// Start reading the clipboard; [`take_text`] delivers the result.
pub fn request_text() {
    platform::request_text();
}

/// `None` while no read is finished; then, once, the clipboard text (`Some(None)` when it
/// is empty, not text, or the browser refused).
pub fn take_text() -> Option<Option<String>> {
    platform::take_text()
}

#[cfg(all(not(target_arch = "wasm32"), not(target_os = "android")))]
mod platform {
    use std::cell::{Cell, RefCell};

    thread_local! {
        /// Kept alive for the whole session: on X11 the copied text is served by this
        /// handle, so dropping it right after `set_text` could empty the clipboard.
        static CLIPBOARD: RefCell<Option<arboard::Clipboard>> = const { RefCell::new(None) };
        static REQUESTED: Cell<bool> = const { Cell::new(false) };
    }

    fn with<R>(
        f: impl FnOnce(&mut arboard::Clipboard) -> Result<R, arboard::Error>,
    ) -> Result<R, String> {
        CLIPBOARD.with(|cell| {
            let mut slot = cell.borrow_mut();
            if slot.is_none() {
                *slot = Some(arboard::Clipboard::new().map_err(|e| format!("clipboard: {e}"))?);
            }
            f(slot.as_mut().expect("just set")).map_err(|e| format!("clipboard: {e}"))
        })
    }

    pub fn set_text(text: &str) -> Result<(), String> {
        with(|c| c.set_text(text))
    }

    pub fn request_text() {
        REQUESTED.set(true);
    }

    pub fn take_text() -> Option<Option<String>> {
        REQUESTED
            .replace(false)
            .then(|| with(|c| c.get_text()).ok())
    }
}

#[cfg(target_os = "android")]
mod platform {
    use std::cell::Cell;

    use macroquad::miniquad::window;

    thread_local! {
        static REQUESTED: Cell<bool> = const { Cell::new(false) };
    }

    pub fn set_text(text: &str) -> Result<(), String> {
        window::clipboard_set(text);
        Ok(())
    }

    pub fn request_text() {
        REQUESTED.set(true);
    }

    pub fn take_text() -> Option<Option<String>> {
        REQUESTED.replace(false).then(window::clipboard_get)
    }
}

#[cfg(target_arch = "wasm32")]
mod platform {
    use crate::web::{self, ReadPoll};

    pub fn set_text(text: &str) -> Result<(), String> {
        if web::clipboard_write_text(text) {
            Ok(())
        } else {
            Err("clipboard unavailable (needs a secure context)".to_string())
        }
    }

    pub fn request_text() {
        web::clipboard_read_start();
    }

    pub fn take_text() -> Option<Option<String>> {
        match web::clipboard_read_poll() {
            ReadPoll::Pending | ReadPoll::Idle => None,
            ReadPoll::Failed => Some(None),
            ReadPoll::Text(t) => Some(Some(t)),
        }
    }
}
