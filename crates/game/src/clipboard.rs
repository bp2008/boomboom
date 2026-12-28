//! Text that other programs have copied, and the other way round.

/// Tests have one of their own, so that nobody loses what they have copied.
#[cfg(any(test, feature = "capture", not(any(windows, target_os = "linux"))))]
mod place {
    #[cfg(target_os = "linux")]
    use arboard as _;
    use std::sync::{Mutex, MutexGuard};

    static TEXT: Mutex<Option<String>> = Mutex::new(None);

    fn text() -> MutexGuard<'static, Option<String>> {
        TEXT.lock().unwrap_or_else(|e| e.into_inner())
    }
    pub fn copy(new: &str) -> bool {
        *text() = Some(new.into());
        true
    }
    pub fn paste() -> Option<String> {
        text().clone()
    }
}

#[cfg(all(target_os = "linux", not(test), not(feature = "capture")))]
mod place {
    use arboard::Clipboard;
    use std::sync::Mutex;

    /// What was copied is only there for as long as this is.
    static CLIPBOARD: Mutex<Option<Clipboard>> = Mutex::new(None);

    fn with<T>(work: impl FnOnce(&mut Clipboard) -> Result<T, arboard::Error>) -> Option<T> {
        let mut clipboard = CLIPBOARD.lock().unwrap_or_else(|e| e.into_inner());
        if clipboard.is_none() {
            *clipboard = Clipboard::new().ok();
        }
        work(clipboard.as_mut()?).ok()
    }
    pub fn copy(text: &str) -> bool {
        with(|c| c.set_text(text)).is_some()
    }
    pub fn paste() -> Option<String> {
        with(|c| c.get_text())
    }
}

#[cfg(all(windows, not(test), not(feature = "capture")))]
mod place {
    use windows_sys::Win32::{
        Foundation::GlobalFree,
        System::{
            DataExchange::{CloseClipboard, EmptyClipboard, GetClipboardData, OpenClipboard, SetClipboardData},
            Memory::{GMEM_MOVEABLE, GlobalAlloc, GlobalLock, GlobalSize, GlobalUnlock},
        },
    };

    const CF_UNICODETEXT: u32 = 13;

    struct Open;
    impl Open {
        /// Only one program at a time can have it, but never for long.
        fn new() -> Option<Self> {
            for _ in 0..10 {
                if unsafe { OpenClipboard(std::ptr::null_mut()) } != 0 {
                    return Some(Open);
                }
                std::thread::sleep(std::time::Duration::from_millis(3));
            }
            None
        }
    }
    impl Drop for Open {
        fn drop(&mut self) {
            unsafe { CloseClipboard() };
        }
    }

    pub fn copy(text: &str) -> bool {
        let text: Vec<u16> = text.encode_utf16().chain([0]).collect();
        let Some(_open) = Open::new() else { return false };
        unsafe {
            EmptyClipboard();
            let memory = GlobalAlloc(GMEM_MOVEABLE, text.len() * 2);
            let place = GlobalLock(memory).cast::<u16>();
            if place.is_null() {
                return false;
            }
            place.copy_from_nonoverlapping(text.as_ptr(), text.len());
            GlobalUnlock(memory);
            // From then on it belongs to the system.
            let is_done = !SetClipboardData(CF_UNICODETEXT, memory).is_null();
            if !is_done {
                GlobalFree(memory);
            }
            is_done
        }
    }

    pub fn paste() -> Option<String> {
        let _open = Open::new()?;
        unsafe {
            let memory = GetClipboardData(CF_UNICODETEXT);
            if memory.is_null() {
                return None;
            }
            let place = GlobalLock(memory).cast::<u16>();
            if place.is_null() {
                return None;
            }
            // Nobody has to end it with a zero.
            let all = std::slice::from_raw_parts(place, GlobalSize(memory) / 2);
            let text = String::from_utf16_lossy(all.split(|c| *c == 0).next().unwrap_or_default());
            GlobalUnlock(memory);
            Some(text)
        }
    }
}

pub use place::{copy, paste};

/// For tests that copy something, as they run at the same time.
#[cfg(test)]
pub static IN_USE: std::sync::Mutex<()> = std::sync::Mutex::new(());
