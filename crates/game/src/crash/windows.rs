//! The parts of [`super`] that only Windows can do: hard errors, the calls that led to one, and a
//! window that needs nothing of the game.

use super::{Frame, describe, is_first, report};
use std::{
    cell::RefCell,
    ffi::OsStr,
    os::windows::ffi::OsStrExt,
    path::{Path, PathBuf},
    process::Command,
    ptr::{null, null_mut},
    time::Duration,
};
use windows_sys::Win32::{
    Foundation::*,
    Graphics::Gdi::*,
    System::{
        DataExchange::*,
        Diagnostics::Debug::*,
        LibraryLoader::{GetModuleFileNameW, GetModuleHandleW},
        Memory::{GMEM_MOVEABLE, GlobalAlloc, GlobalLock, GlobalUnlock},
        Threading::{GetCurrentProcess, SetThreadStackGuarantee, TerminateProcess},
    },
    UI::{
        HiDpi::{DPI_AWARENESS_CONTEXT_SYSTEM_AWARE, GetDpiForSystem, SetProcessDpiAwarenessContext},
        WindowsAndMessaging::*,
    },
};

fn wide(text: impl AsRef<OsStr>) -> Vec<u16> {
    text.as_ref().encode_wide().chain([0]).collect()
}

pub fn version() -> String {
    // The usual functions give old programs an old number. The registry has the real one.
    let key = "HKLM\\SOFTWARE\\Microsoft\\Windows NT\\CurrentVersion";
    let mut command = Command::new("reg");
    command.args(["query", key]);
    std::os::windows::process::CommandExt::creation_flags(&mut command, 0x0800_0000); // no console window
    let text = command.output().map(|o| String::from_utf8_lossy(&o.stdout).into_owned()).unwrap_or_default();
    let value = |name: &str| text.lines().find_map(|l| l.trim().strip_prefix(name)?.split_once("REG_SZ").map(|v| v.1.trim().to_string()));
    format!("Windows build {}, {}", value("CurrentBuild ").unwrap_or_else(|| "?".into()), std::env::consts::ARCH)
}

/// Ends the game at once, without the clean-up that may hang after a crash.
pub fn end() -> ! {
    unsafe { TerminateProcess(GetCurrentProcess(), 101) };
    std::process::abort()
}

// --- Where it happened -------------------------------------------------------------------------------

const DEEPEST: usize = 62;

fn capture(into: &mut [*mut core::ffi::c_void; DEEPEST]) -> usize {
    unsafe { RtlCaptureStackBackTrace(0, DEEPEST as u32, into.as_mut_ptr(), null_mut()) as usize }
}

fn frame(address: usize) -> Frame {
    let mut base = null_mut();
    let module = unsafe { RtlPcToFileHeader(address as *const _, &mut base) };
    if module.is_null() {
        return Frame { module: "?".into(), offset: address, is_own: false };
    }
    let mut name = [0u16; 1024];
    let length = unsafe { GetModuleFileNameW(module, name.as_mut_ptr(), name.len() as u32) } as usize;
    let name = String::from_utf16_lossy(&name[..length]);
    Frame {
        module: name.rsplit('\\').next().unwrap_or("?").into(),
        offset: address - module as usize,
        is_own: module as usize == unsafe { GetModuleHandleW(null()) } as usize,
    }
}

/// The calls that led here.
pub fn frames() -> Vec<Frame> {
    let mut found = [null_mut(); DEEPEST];
    let count = capture(&mut found);
    found[..count].iter().map(|a| frame(*a as usize)).collect()
}

pub fn catch_hard_errors() {
    let mut room = 64 * 1024;
    unsafe {
        // So that something is left to work with when the stack is used up.
        SetThreadStackGuarantee(&mut room);
        SetUnhandledExceptionFilter(Some(on_hard_error));
    }
}

fn name_of(code: NTSTATUS) -> &'static str {
    match code {
        EXCEPTION_ACCESS_VIOLATION => "access violation",
        EXCEPTION_STACK_OVERFLOW => "out of stack",
        EXCEPTION_ILLEGAL_INSTRUCTION => "illegal instruction",
        EXCEPTION_INT_DIVIDE_BY_ZERO => "division by zero",
        EXCEPTION_IN_PAGE_ERROR => "file could not be read",
        STATUS_HEAP_CORRUPTION => "memory is damaged",
        _ => "hard error",
    }
}

unsafe extern "system" fn on_hard_error(info: *const EXCEPTION_POINTERS) -> i32 {
    if !is_first() {
        std::thread::sleep(Duration::from_secs(30));
        end();
    }
    let mut found = [null_mut(); DEEPEST];
    let count = capture(&mut found);
    let (code, address) = unsafe {
        let record = (*info).ExceptionRecord;
        ((*record).ExceptionCode, (*record).ExceptionAddress as usize)
    };
    // Little may be left of this thread's stack, so another one does the work.
    let found: [usize; DEEPEST] = found.map(|a| a as usize);
    let worker = std::thread::Builder::new().spawn(move || {
        let place = describe(&[frame(address)]);
        // The first few are Windows looking for somebody to handle it.
        let start = found[..count].iter().position(|a| *a == address).unwrap_or(0);
        let frames: Vec<_> = found[start..count].iter().map(|a| frame(*a)).collect();
let place = place.trim_start().trim_start_matches('0').trim();
        report(&format!("Hard error {:#010x} ({}) at {place}", code as u32, name_of(code)), &describe(&frames));
    });
    if let Ok(worker) = worker {
        // If memory itself is damaged this may never finish.
        for _ in 0..100 {
            if worker.is_finished() {
                break;
            }
            std::thread::sleep(Duration::from_millis(100));
        }
    }
    end()
}

/// For [`super::test`].
pub fn touch_nothing() {
    unsafe { std::ptr::write_volatile(std::hint::black_box(8 as *mut u32), 1) };
}

// --- The window ---------------------------------------------------------------------------------------

/// Missing in the library.
const EM_SETLIMITTEXT: u32 = 0x00c5;

const COPY: usize = 1;
const OPEN: usize = 2;
const AGAIN: usize = 3;
const CLOSE: usize = 4;
/// What Escape sends.
const CANCEL: usize = 2_000;

struct Ui {
    path: PathBuf,
    text: String,
    intro: HWND,
    edit: HWND,
    buttons: [HWND; 4],
}

thread_local! {
    static UI: RefCell<Option<Ui>> = const { RefCell::new(None) };
}

fn px(n: i32) -> i32 {
    n * unsafe { GetDpiForSystem() } as i32 / 96
}

fn copy(window: HWND, text: &str) -> bool {
    let text = wide(text);
    unsafe {
        if OpenClipboard(window) == 0 {
            return false;
        }
        EmptyClipboard();
        let memory = GlobalAlloc(GMEM_MOVEABLE, text.len() * 2);
        let place = GlobalLock(memory).cast::<u16>();
        let mut is_done = false;
        if !place.is_null() {
            place.copy_from_nonoverlapping(text.as_ptr(), text.len());
            GlobalUnlock(memory);
            const CF_UNICODETEXT: u32 = 13;
            is_done = !SetClipboardData(CF_UNICODETEXT, memory).is_null();
        }
        CloseClipboard();
        is_done
    }
}

fn pressed(window: HWND, button: usize) {
    let Some((path, text, copy_button)) = UI.with_borrow(|ui| ui.as_ref().map(|ui| (ui.path.clone(), ui.text.clone(), ui.buttons[0]))) else { return };
    match button {
        COPY => {
            let said = wide(if copy(window, &text) { "Copied" } else { "Could not copy" });
            unsafe { SetWindowTextW(copy_button, said.as_ptr()) };
        }
        OPEN => {
            let mut command = Command::new("explorer.exe");
            std::os::windows::process::CommandExt::raw_arg(&mut command, format!("/select,\"{}\"", path.display()));
            _ = command.spawn();
        }
        AGAIN | CLOSE | CANCEL => {
            if button == AGAIN {
                _ = std::env::current_exe().and_then(|exe| Command::new(exe).spawn());
            }
            unsafe { DestroyWindow(window) };
        }
        _ => {}
    }
}

fn arrange(window: HWND) {
    let mut area = RECT::default();
    unsafe { GetClientRect(window, &mut area) };
    let (width, height) = (area.right, area.bottom);
    UI.with_borrow(|ui| {
        let Some(ui) = ui else { return };
        let (gap, intro, button) = (px(14), px(58), (px(128), px(32)));
        let foot = height - gap - button.1;
        unsafe {
            MoveWindow(ui.intro, gap, gap, width - 2 * gap, intro, 1);
            MoveWindow(ui.edit, gap, gap + intro, width - 2 * gap, (foot - gap * 2 - intro).max(0), 1);
            for (i, control) in ui.buttons.iter().enumerate() {
                // Two on the left, two on the right.
                let step = button.0 + px(8);
                let x = if i < 2 { gap + i as i32 * step } else { width - gap - button.0 - (3 - i as i32) * step };
                MoveWindow(*control, x, foot, button.0, button.1, 1);
            }
        }
    });
}

unsafe extern "system" fn on_message(window: HWND, message: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    match message {
        WM_COMMAND if l != 0 => pressed(window, w & 0xffff),
        // Escape, by way of IsDialogMessage.
        WM_COMMAND if w & 0xffff == 2 => pressed(window, CANCEL),
        WM_SIZE => arrange(window),
        WM_GETMINMAXINFO => unsafe {
            let info = l as *mut MINMAXINFO;
            (*info).ptMinTrackSize = POINT { x: px(620), y: px(320) };
        },
        WM_CTLCOLORSTATIC => return unsafe { GetSysColorBrush(COLOR_WINDOW) } as LRESULT,
        WM_DESTROY => unsafe { PostQuitMessage(0) },
        _ => return unsafe { DefWindowProcW(window, message, w, l) },
    }
    0
}

/// Shows a report until somebody closes it.
pub fn show(path: &Path) {
    let text = std::fs::read_to_string(path).unwrap_or_else(|e| format!("{}: {e}", path.display()));
    // For tests: BOOMBOOM_WINDOW="x,y,..." says where, and that nobody wants to be disturbed.
    let place = std::env::var("BOOMBOOM_WINDOW").ok().and_then(|p| {
        let mut numbers = p.split(',').map(|n| n.trim().parse::<i32>().ok());
        Some((numbers.next()??, numbers.next()??))
    });
    unsafe {
        SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_SYSTEM_AWARE);
        let instance = GetModuleHandleW(null());
        let class = wide("BoomBoomCrash");
        let description = WNDCLASSW {
            lpfnWndProc: Some(on_message),
            hInstance: instance,
            hIcon: LoadIconW(null_mut(), IDI_ERROR),
            hCursor: LoadCursorW(null_mut(), IDC_ARROW),
            hbrBackground: GetSysColorBrush(COLOR_WINDOW),
            lpszClassName: class.as_ptr(),
            ..Default::default()
        };
        RegisterClassW(&description);
        let (width, height) = (px(860), px(600));
        let (x, y) = place.unwrap_or(((GetSystemMetrics(SM_CXSCREEN) - width) / 2, (GetSystemMetrics(SM_CYSCREEN) - height) / 2));
        let title = wide("BoomBoom has crashed");
        let window = CreateWindowExW(0, class.as_ptr(), title.as_ptr(), WS_OVERLAPPEDWINDOW, x, y, width, height, null_mut(), null_mut(), instance, null());
        if window.is_null() {
            return;
        }
        let font = |name: &str, size: i32| {
            let name = wide(name);
            CreateFontW(-px(size), 0, 0, 0, 400, 0, 0, 0, DEFAULT_CHARSET as u32, 0, 0, CLEARTYPE_QUALITY as u32, 0, name.as_ptr())
        };
        let (normal, code) = (font("Segoe UI", 12), font("Consolas", 12));
        let add = |kind: &str, text: &str, style: u32, edge: u32, id: usize, font: HFONT| {
            let control = CreateWindowExW(edge, wide(kind).as_ptr(), wide(text).as_ptr(), WS_CHILD | WS_VISIBLE | style, 0, 0, 0, 0, window, id as HMENU, instance, null());
            SendMessageW(control, WM_SETFONT, font as WPARAM, 1);
            control
        };
        let intro = "Sorry, the game had to stop. This is everything it knows about why. To get it fixed, send this report to whoever \
                     makes the game: \"Copy Report\" puts it on the clipboard, and \"Show File\" finds the same text as a file.";
        let intro = add("STATIC", intro, 0, 0, 0, normal);
        let style = WS_VSCROLL | WS_HSCROLL | WS_TABSTOP | (ES_MULTILINE | ES_READONLY | ES_AUTOHSCROLL | ES_AUTOVSCROLL) as u32;
        let edit = add("EDIT", "", style, WS_EX_CLIENTEDGE, 0, code);
        SendMessageW(edit, EM_SETLIMITTEXT, 0, 0);
        SetWindowTextW(edit, wide(&text).as_ptr());
        let button = |text, id| add("BUTTON", text, WS_TABSTOP, 0, id, normal);
        let buttons = [button("Copy Report", COPY), button("Show File", OPEN), button("Start Again", AGAIN), button("Close", CLOSE)];
        UI.set(Some(Ui { path: path.into(), text, intro, edit, buttons }));
        arrange(window);
        if place.is_some() {
            ShowWindow(window, SW_SHOWNOACTIVATE);
        } else {
            ShowWindow(window, SW_SHOWNORMAL);
            SetForegroundWindow(window);
        }
        let mut message = MSG::default();
        while GetMessageW(&mut message, null_mut(), 0, 0) > 0 {
            if IsDialogMessageW(window, &message) == 0 {
                TranslateMessage(&message);
                DispatchMessageW(&message);
            }
        }
        DeleteObject(normal);
        DeleteObject(code);
    }
}
