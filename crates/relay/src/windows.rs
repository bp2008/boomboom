//! The window and the service on Windows. The only part of the server with unsafe code, as it talks
//! to Windows directly. Nothing from the network gets here except the numbers in [`Stats`].

use crate::{data_folder, usual_settings};
use boomboom_net::relay::Stats;
use boomboom_relay::{Server, Settings, ask_stats, describe};
use std::{
    cell::RefCell,
    ffi::OsStr,
    io::Write,
    os::windows::ffi::OsStrExt,
    path::{Path, PathBuf},
    process::Command,
    ptr::{null, null_mut},
    sync::{
        Arc, OnceLock,
        atomic::{AtomicBool, Ordering},
    },
    thread::JoinHandle,
    time::{Duration, Instant},
};
use windows_sys::Win32::{
    Foundation::*,
    Graphics::Gdi::*,
    System::{Console::*, LibraryLoader::GetModuleHandleW, Services::*},
    UI::{HiDpi::GetDpiForSystem, Shell::ShellExecuteW, WindowsAndMessaging::*},
};

const SERVICE: &str = "BoomBoomRelay";
const TITLE: &str = "BoomBoom Relay";

fn wide(text: impl AsRef<OsStr>) -> Vec<u16> {
    text.as_ref().encode_wide().chain([0]).collect()
}

fn last_error() -> String {
    std::io::Error::last_os_error().to_string()
}

/// Programs with a window have no console of their own, but may have been started from one.
pub fn use_console() {
    unsafe { AttachConsole(ATTACH_PARENT_PROCESS) };
}

fn say(text: &str, kind: MESSAGEBOX_STYLE) -> MESSAGEBOX_RESULT {
    let window = UI.with_borrow(|ui| ui.as_ref().map_or(null_mut(), |ui| ui.window));
    unsafe { MessageBoxW(window, wide(text).as_ptr(), wide(TITLE).as_ptr(), kind) }
}

// --- The service -----------------------------------------------------------------------------------

/// Closes itself.
struct Handle(SC_HANDLE);

impl Drop for Handle {
    fn drop(&mut self) {
        unsafe { CloseServiceHandle(self.0) };
    }
}

impl Handle {
    fn new(handle: SC_HANDLE) -> Result<Self, String> {
        if handle.is_null() { Err(last_error()) } else { Ok(Handle(handle)) }
    }
}

fn open(access: u32) -> Result<Handle, String> {
    let manager = Handle::new(unsafe { OpenSCManagerW(null(), null(), SC_MANAGER_CONNECT) })?;
    Handle::new(unsafe { OpenServiceW(manager.0, wide(SERVICE).as_ptr(), access) })
}

/// `None` if there is no such service.
fn service_state() -> Option<SERVICE_STATUS_CURRENT_STATE> {
    let service = open(SERVICE_QUERY_STATUS).ok()?;
    let mut status = SERVICE_STATUS::default();
    (unsafe { QueryServiceStatus(service.0, &mut status) } != 0).then_some(status.dwCurrentState)
}

fn wait_for(state: SERVICE_STATUS_CURRENT_STATE) -> bool {
    let start = Instant::now();
    while start.elapsed() < Duration::from_secs(10) {
        if service_state().is_none_or(|s| s == state) {
            return service_state().is_some();
        }
        std::thread::sleep(Duration::from_millis(100));
    }
    false
}

/// Where the service runs from. Its account may not read the folders of people, and people without
/// rights should not be able to swap the program.
fn installed_program() -> PathBuf {
    PathBuf::from(std::env::var_os("ProgramFiles").unwrap_or("C:\\Program Files".into())).join("BoomBoom Relay\\boomboom-relay.exe")
}

fn firewall(args: &[&str]) -> bool {
    let mut command = Command::new("netsh");
    command.args(["advfirewall", "firewall"]).args(args);
    std::os::windows::process::CommandExt::creation_flags(&mut command, 0x0800_0000); // no console window
    command.output().is_ok_and(|o| o.status.success())
}

/// For administrators. The window starts this program once more with their rights.
pub fn change_service(change: &str, is_from_window: bool) -> Result<(), String> {
    let result = match change {
        "install" => install(),
        "uninstall" => uninstall(),
        "start" => start(),
        _ => stop(),
    };
    let result = result.map_err(|e| format!("Could not {change} the service: {e}"));
    match &result {
        Err(e) if is_from_window => _ = say(e, MB_OK | MB_ICONERROR),
        Ok(()) => println!("Done."),
        _ => {}
    }
    result
}

fn install() -> Result<(), String> {
    let manager = Handle::new(unsafe { OpenSCManagerW(null(), null(), SC_MANAGER_CREATE_SERVICE) })?;
    if service_state().is_some_and(|s| s != SERVICE_STOPPED) {
        stop()?;
    }
    let (own, program) = (std::env::current_exe().map_err(|e| e.to_string())?, installed_program());
    if own != program {
        std::fs::create_dir_all(program.parent().expect("it is in a folder")).map_err(|e| e.to_string())?;
        std::fs::copy(&own, &program).map_err(|e| format!("{}: {e}", program.display()))?;
    }
    let settings = usual_settings();
    if !settings.exists() {
        Settings::default().save(&settings).map_err(|e| e.to_string())?;
    }
    if service_state().is_none() {
        let start = wide(format!("\"{}\" service", program.display()));
        // An account that may do very little.
        let account = wide("NT AUTHORITY\\LocalService");
        let service = Handle::new(unsafe {
            CreateServiceW(
                manager.0,
                wide(SERVICE).as_ptr(),
                wide(TITLE).as_ptr(),
                SERVICE_ALL_ACCESS,
                SERVICE_WIN32_OWN_PROCESS,
                SERVICE_AUTO_START,
                SERVICE_ERROR_NORMAL,
                start.as_ptr(),
                null(),
                null_mut(),
                null(),
                account.as_ptr(),
                null(),
            )
        })?;
        let mut text = wide("Lists games of BoomBoom, and connects players who cannot reach each other.");
        let description = SERVICE_DESCRIPTIONW { lpDescription: text.as_mut_ptr() };
        unsafe { ChangeServiceConfig2W(service.0, SERVICE_CONFIG_DESCRIPTION, (&raw const description).cast()) };
        let mut restart = [SC_ACTION { Type: SC_ACTION_RESTART, Delay: 10_000 }; 3];
        let failure = SERVICE_FAILURE_ACTIONSW { dwResetPeriod: 86_400, cActions: 3, lpsaActions: restart.as_mut_ptr(), ..Default::default() };
        unsafe { ChangeServiceConfig2W(service.0, SERVICE_CONFIG_FAILURE_ACTIONS, (&raw const failure).cast()) };
    }
    let name = format!("name={TITLE}");
    firewall(&["delete", "rule", &name]);
    let program = format!("program={}", program.display());
    let is_open = firewall(&["add", "rule", &name, "dir=in", "action=allow", "protocol=UDP", &program]);
    start()?;
    if is_open { Ok(()) } else { Err("it runs, but the firewall could not be opened for it".into()) }
}

fn uninstall() -> Result<(), String> {
    if service_state().is_some_and(|s| s != SERVICE_STOPPED) {
        stop()?;
    }
    const DELETE: u32 = 0x0001_0000;
    let service = open(DELETE)?;
    if unsafe { DeleteService(service.0) } == 0 {
        return Err(last_error());
    }
    firewall(&["delete", "rule", &format!("name={TITLE}")]);
    // Fails if this is that program, or it is being looked at. That does no harm.
    let program = installed_program();
    _ = std::fs::remove_file(&program);
    _ = std::fs::remove_dir(program.parent().expect("it is in a folder"));
    Ok(())
}

fn start() -> Result<(), String> {
    let service = open(SERVICE_START)?;
    if unsafe { StartServiceW(service.0, 0, null()) } == 0 && unsafe { GetLastError() } != ERROR_SERVICE_ALREADY_RUNNING {
        return Err(last_error());
    }
    let has_started = wait_for(SERVICE_RUNNING);
    // It may stop again at once, if the port is in use for example.
    std::thread::sleep(Duration::from_millis(500));
    if has_started && service_state() == Some(SERVICE_RUNNING) {
        Ok(())
    } else {
        Err(format!("it stopped again. The reason is in {}", log_file().display()))
    }
}

fn stop() -> Result<(), String> {
    let service = open(SERVICE_STOP)?;
    let mut status = SERVICE_STATUS::default();
    if unsafe { ControlService(service.0, SERVICE_CONTROL_STOP, &mut status) } == 0 && unsafe { GetLastError() } != ERROR_SERVICE_NOT_ACTIVE {
        return Err(last_error());
    }
    if wait_for(SERVICE_STOPPED) { Ok(()) } else { Err("it does not stop".into()) }
}

fn log_file() -> PathBuf {
    data_folder().join("log.txt")
}

/// For the service, which has nobody to tell.
fn log(text: &str) {
    let path = log_file();
    if std::fs::metadata(&path).is_ok_and(|m| m.len() > 1_000_000) {
        _ = std::fs::rename(&path, path.with_extension("old.txt"));
    }
    let mut time = SYSTEMTIME::default();
    unsafe { windows_sys::Win32::System::SystemInformation::GetLocalTime(&mut time) };
    let stamp = format!("{}-{:02}-{:02} {:02}:{:02}:{:02}", time.wYear, time.wMonth, time.wDay, time.wHour, time.wMinute, time.wSecond);
    if let Ok(mut file) = std::fs::OpenOptions::new().create(true).append(true).open(path) {
        _ = writeln!(file, "{stamp}  {text}\r");
    }
}

static STOP: OnceLock<Arc<AtomicBool>> = OnceLock::new();

pub fn run_service() -> Result<(), String> {
    let mut name = wide(SERVICE);
    let table = [SERVICE_TABLE_ENTRYW { lpServiceName: name.as_mut_ptr(), lpServiceProc: Some(service_main) }, SERVICE_TABLE_ENTRYW::default()];
    // Comes back when the service has stopped.
    if unsafe { StartServiceCtrlDispatcherW(table.as_ptr()) } == 0 { Err(last_error()) } else { Ok(()) }
}

unsafe extern "system" fn on_control(control: u32, _: u32, _: *mut core::ffi::c_void, _: *mut core::ffi::c_void) -> u32 {
    match control {
        SERVICE_CONTROL_STOP | SERVICE_CONTROL_SHUTDOWN => {
            if let Some(stop) = STOP.get() {
                stop.store(true, Ordering::Relaxed);
            }
            NO_ERROR
        }
        SERVICE_CONTROL_INTERROGATE => NO_ERROR,
        _ => ERROR_CALL_NOT_IMPLEMENTED,
    }
}

unsafe extern "system" fn service_main(_: u32, _: *mut windows_sys::core::PWSTR) {
    let handle = unsafe { RegisterServiceCtrlHandlerExW(wide(SERVICE).as_ptr(), Some(on_control), null()) };
    if handle.is_null() {
        return;
    }
    let report = |state, code| {
        let accepts = if state == SERVICE_RUNNING { SERVICE_ACCEPT_STOP | SERVICE_ACCEPT_SHUTDOWN } else { 0 };
        let status = SERVICE_STATUS {
            dwServiceType: SERVICE_WIN32_OWN_PROCESS,
            dwCurrentState: state,
            dwControlsAccepted: accepts,
            dwWin32ExitCode: code,
            ..Default::default()
        };
        unsafe { SetServiceStatus(handle, &status) };
    };
    report(SERVICE_START_PENDING, NO_ERROR);
    let result = Settings::load(&usual_settings()).and_then(|settings| {
        let server = Server::bind(&settings).map_err(|e| e.to_string())?;
        _ = STOP.set(server.stop_flag());
        log(&format!("Started on UDP port {}", settings.port));
        report(SERVICE_RUNNING, NO_ERROR);
        server.run().map_err(|e| e.to_string())
    });
    match result {
        Ok(()) => log("Stopped"),
        Err(e) => log(&format!("Failed: {e}")),
    }
    report(SERVICE_STOPPED, if STOP.get().is_some_and(|s| s.load(Ordering::Relaxed)) { NO_ERROR } else { ERROR_GEN_FAILURE });
}

// --- The window ------------------------------------------------------------------------------------

const START: usize = 1;
const SERVICE_BUTTON: usize = 2;
const SETTINGS: usize = 3;
const SECOND: usize = 1;

/// The server while it runs in this window, and not as a service.
struct Running {
    stop: Arc<AtomicBool>,
    thread: JoinHandle<std::io::Result<()>>,
}

struct Ui {
    window: HWND,
    status: HWND,
    values: Vec<HWND>,
    buttons: [HWND; 3],
    path: PathBuf,
    /// What the running server was started with.
    settings: Settings,
    running: Option<Running>,
    stats: Option<Stats>,
}

thread_local! {
    static UI: RefCell<Option<Ui>> = const { RefCell::new(None) };
}

fn set_text(control: HWND, text: &str) {
    let mut now = [0u16; 300];
    let length = unsafe { GetWindowTextW(control, now.as_mut_ptr(), now.len() as i32) } as usize;
    // Otherwise it flickers.
    if String::from_utf16_lossy(&now[..length]) != text {
        unsafe { SetWindowTextW(control, wide(text).as_ptr()) };
    }
}

impl Ui {
    fn refresh(&mut self) {
        if self.running.as_ref().is_some_and(|r| r.thread.is_finished()) {
            self.running = None;
        }
        let service = service_state();
        let is_running = self.running.is_some() || service == Some(SERVICE_RUNNING);
        if self.running.is_none() && is_running {
            self.settings = Settings::load(&self.path).unwrap_or_default();
        }
        self.stats = is_running.then(|| ask_stats(&self.settings)).flatten();
        let port = self.settings.port;
        let status = match (&self.running, service) {
            (Some(_), _) => format!("Running until you close this window, on UDP port {port}."),
            (None, Some(SERVICE_RUNNING)) => format!("Running as a service, on UDP port {port}."),
            (None, Some(SERVICE_STOPPED)) => "The service is stopped.".into(),
            (None, Some(_)) => "The service is starting or stopping...".into(),
            (None, None) => "Not running.".into(),
        };
        set_text(self.status, &status);
        let texts = self.stats.as_ref().map(describe).unwrap_or_default();
        for (i, value) in self.values.iter().enumerate() {
            set_text(*value, texts.get(i).map_or("-", |t| &t.1));
        }
        set_text(self.buttons[0], if is_running { "Stop" } else { "Start" });
        set_text(self.buttons[1], if service.is_some() { "Remove Service" } else { "Install Service" });
    }

    fn start_here(&mut self) -> Result<(), String> {
        self.settings = Settings::load(&self.path)?;
        let server = Server::bind(&self.settings).map_err(|e| e.to_string())?;
        self.running = Some(Running { stop: server.stop_flag(), thread: std::thread::spawn(|| server.run()) });
        Ok(())
    }

    fn stop_here(&mut self) {
        if let Some(running) = self.running.take() {
            running.stop.store(true, Ordering::Relaxed);
            _ = running.thread.join();
        }
    }
}

/// Starts something with the rights of an administrator, after Windows has asked.
fn run_as_admin(program: &Path, args: &str) {
    unsafe { ShellExecuteW(null_mut(), wide("runas").as_ptr(), wide(program).as_ptr(), wide(args).as_ptr(), null(), SW_SHOWNORMAL) };
}

/// Whether those who play may be cut off.
fn may_stop() -> bool {
    let players = UI.with_borrow(|ui| ui.as_ref().and_then(|ui| ui.stats).map_or(0, |s| s.players));
    players == 0 || say(&format!("This cuts off the games of {players} players. Stop anyway?"), MB_YESNO | MB_ICONQUESTION) == IDYES
}

fn pressed(button: usize) {
    let own = std::env::current_exe().unwrap_or_default();
    let service = service_state();
    let is_here = UI.with_borrow(|ui| ui.as_ref().is_some_and(|ui| ui.running.is_some()));
    // Messages are shown without holding on to the window's state, as they let it go on meanwhile.
    let with_ui = |f: &mut dyn FnMut(&mut Ui) -> Result<(), String>| UI.with_borrow_mut(|ui| ui.as_mut().map_or(Ok(()), f));
    let result = match button {
        START if is_here => {
            if may_stop() {
                with_ui(&mut |ui| {
                    ui.stop_here();
                    Ok(())
                })
            } else {
                Ok(())
            }
        }
        START if service == Some(SERVICE_RUNNING) => {
            if may_stop() {
                run_as_admin(&own, "stop --window");
            }
            Ok(())
        }
        START if service.is_some() => {
            run_as_admin(&own, "start --window");
            Ok(())
        }
        START => with_ui(&mut |ui| ui.start_here()),
        SERVICE_BUTTON if service.is_some() => {
            if may_stop() {
                run_as_admin(&own, "uninstall --window");
            }
            Ok(())
        }
        SERVICE_BUTTON => {
            let question = "The server then runs all the time, also when nobody is logged in.\n\nThis copies the program to Program Files, \
                            installs a service that starts with Windows, and lets it through the Windows firewall.";
            if say(question, MB_OKCANCEL | MB_ICONINFORMATION) == IDOK && may_stop() {
                _ = with_ui(&mut |ui| {
                    ui.stop_here();
                    Ok(())
                });
                run_as_admin(&own, "install --window");
            }
            Ok(())
        }
        _ => edit_settings(service.is_some()),
    };
    if let Err(e) = result {
        say(&e, MB_OK | MB_ICONERROR);
    }
    UI.with_borrow_mut(|ui| ui.iter_mut().for_each(Ui::refresh));
}

fn edit_settings(is_installed: bool) -> Result<(), String> {
    let path = UI.with_borrow(|ui| ui.as_ref().map(|ui| ui.path.clone())).unwrap_or_default();
    if !path.exists() {
        Settings::default().save(&path).map_err(|e| format!("{} cannot be written: {e}", path.display()))?;
    }
    if is_installed {
        // Those of the service belong to administrators.
        run_as_admin(Path::new("notepad.exe"), &format!("\"{}\"", path.display()));
        Ok(())
    } else {
        Command::new("notepad.exe").arg(path).spawn().map(|_| ()).map_err(|e| e.to_string())
    }
}

unsafe extern "system" fn on_message(window: HWND, message: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    match message {
        WM_COMMAND if l != 0 => pressed(w & 0xffff),
        // Not while a message is shown from inside, which would find it in use.
        WM_TIMER => UI.with(|ui| {
            if let Ok(mut ui) = ui.try_borrow_mut() {
                ui.iter_mut().for_each(Ui::refresh);
            }
        }),
        WM_CTLCOLORSTATIC => return unsafe { GetSysColorBrush(COLOR_WINDOW) } as LRESULT,
        WM_CLOSE => {
            let is_here = UI.with_borrow(|ui| ui.as_ref().is_some_and(|ui| ui.running.is_some()));
            if !is_here || may_stop() {
                unsafe { DestroyWindow(window) };
            }
        }
        WM_DESTROY => {
            if let Some(mut ui) = UI.take() {
                ui.stop_here();
            }
            unsafe { PostQuitMessage(0) };
        }
        _ => return unsafe { DefWindowProcW(window, message, w, l) },
    }
    0
}

pub fn show_window(settings: &Path) -> Result<(), String> {
    unsafe {
        let instance = GetModuleHandleW(null());
        let dpi = GetDpiForSystem() as i32;
        let px = |n: i32| n * dpi / 96;
        let class = wide("BoomBoomRelayWindow");
        let icon = {
            // The second and largest picture in the file.
            let file = include_bytes!("../../../assets/icon.ico");
            let number = |at: usize| u32::from_le_bytes([file[at], file[at + 1], file[at + 2], file[at + 3]]) as usize;
            let entry = 6 + 16;
            let picture = &file[number(entry + 12)..][..number(entry + 8)];
            CreateIconFromResourceEx(picture.as_ptr(), picture.len() as u32, 1, 0x0003_0000, 0, 0, LR_DEFAULTCOLOR)
        };
        let description = WNDCLASSW {
            lpfnWndProc: Some(on_message),
            hInstance: instance,
            hIcon: icon,
            hCursor: LoadCursorW(null_mut(), IDC_ARROW),
            hbrBackground: GetSysColorBrush(COLOR_WINDOW),
            lpszClassName: class.as_ptr(),
            ..Default::default()
        };
        if RegisterClassW(&description) == 0 {
            return Err(last_error());
        }
        let titles: Vec<_> = describe(&Stats::default()).into_iter().map(|t| t.0).collect();
        let (width, height) = (px(440), px(48 + 24 * titles.len() as i32 + 62));
        let style = WS_OVERLAPPED | WS_CAPTION | WS_SYSMENU | WS_MINIMIZEBOX;
        let mut frame = RECT { left: 0, top: 0, right: width, bottom: height };
        AdjustWindowRect(&mut frame, style, 0);
        let (x, y) = test_place().unwrap_or((CW_USEDEFAULT, CW_USEDEFAULT));
        let name = wide(TITLE);
        let window = CreateWindowExW(
            0, class.as_ptr(), name.as_ptr(), style, x, y, frame.right - frame.left, frame.bottom - frame.top, null_mut(), null_mut(), instance, null(),
        );
        if window.is_null() {
            return Err(last_error());
        }
        let font_name = wide("Segoe UI");
        let font = |weight: i32| CreateFontW(-px(12), 0, 0, 0, weight, 0, 0, 0, DEFAULT_CHARSET as u32, 0, 0, CLEARTYPE_QUALITY as u32, 0, font_name.as_ptr());
        let (normal, bold) = (font(400), font(600));
        let add = |kind: &str, text: &str, style: u32, [x, y, w, h]: [i32; 4], id: usize, font: HFONT| {
            let control = CreateWindowExW(
                0, wide(kind).as_ptr(), wide(text).as_ptr(), WS_CHILD | WS_VISIBLE | style, px(x), px(y), px(w), px(h), window, id as HMENU, instance, null(),
            );
            SendMessageW(control, WM_SETFONT, font as WPARAM, 1);
            control
        };
        let status = add("STATIC", "", 0, [16, 16, 408, 20], 0, bold);
        let mut values = vec![];
        for (i, title) in titles.iter().enumerate() {
            let y = 48 + 24 * i as i32;
            add("STATIC", title, 0, [16, y, 140, 20], 0, normal);
            values.push(add("STATIC", "-", 0, [160, y, 264, 20], 0, normal));
        }
        let y = 48 + 24 * titles.len() as i32 + 16;
        let button = |text, x, id| add("BUTTON", text, WS_TABSTOP, [x, y, 128, 30], id, normal);
        let buttons = [button("Start", 16, START), button("", 156, SERVICE_BUTTON), button("Settings", 296, SETTINGS)];
        let mut ui = Ui {
            window,
            status,
            values,
            buttons,
            path: settings.into(),
            settings: Settings::load(settings).unwrap_or_default(),
            running: None,
            stats: None,
        };
        ui.refresh();
        UI.set(Some(ui));
        SetTimer(window, SECOND, 1000, None);
        ShowWindow(window, if test_place().is_some() { SW_SHOWNOACTIVATE } else { SW_SHOWNORMAL });
        let mut message = MSG::default();
        while GetMessageW(&mut message, null_mut(), 0, 0) > 0 {
            if IsDialogMessageW(window, &message) == 0 {
                TranslateMessage(&message);
                DispatchMessageW(&message);
            }
        }
        DeleteObject(normal);
        DeleteObject(bold);
    }
    Ok(())
}

/// Like the game's tests, those of this window stay out of the way: BOOMBOOM_WINDOW="x,y,..."
fn test_place() -> Option<(i32, i32)> {
    let place = std::env::var("BOOMBOOM_WINDOW").ok()?;
    let mut numbers = place.split(',').map(|n| n.trim().parse().ok());
    Some((numbers.next()??, numbers.next()??))
}
