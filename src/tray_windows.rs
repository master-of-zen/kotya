//! Hidden top-level window serviced by GTK's Win32 message loop. The title
//! doubles as a read-only snapshot for other processes running --status.
use crate::motion::Settings;
use anyhow::{Result, bail};
use std::{
    cell::RefCell,
    io::{self, Write},
    os::windows::io::{FromRawHandle, OwnedHandle},
    ptr::{null, null_mut, without_provenance},
    sync::{OnceLock, mpsc::Sender},
    thread,
    time::Duration,
};
use windows_sys::{
    Win32::{
        Foundation::*,
        System::{Console::*, LibraryLoader::GetModuleHandleW, Threading::CreateMutexW},
        UI::{Shell::*, WindowsAndMessaging::*},
    },
    core::{PCWSTR, w},
};

const DESKTOP: PCWSTR = w!("org.kotya.Cursor.Host");
const PREVIEW: PCWSTR = w!("org.kotya.Preview.Host");
const TRAY: u32 = WM_APP + 1;
const COMMAND: u32 = WM_APP + 2;
static TASKBAR_CREATED: OnceLock<u32> = OnceLock::new();

#[derive(Debug, Clone, Copy)]
#[repr(usize)]
pub enum Command {
    Show = 1,
    Toggle,
    Sound,
    Quit,
    Pause,
    Resume,
    Menu,
}

pub struct Menu {
    pub settings: Settings,
    pub tx: Sender<Command>,
}

thread_local! {
    static MENU: RefCell<Option<Menu>> = const { RefCell::new(None) };
}

pub struct Handle {
    window: HWND,
    preview: bool,
    pub has_icon: bool,
    status: RefCell<String>,
}

pub fn attach_console() {
    // A GUI executable can inherit a redirected stdout or have no console.
    unsafe {
        let output = GetStdHandle(STD_OUTPUT_HANDLE);
        if output.is_null() || output == INVALID_HANDLE_VALUE {
            AttachConsole(ATTACH_PARENT_PROCESS);
        }
    }
}

fn print_status(text: &str) -> Result<()> {
    writeln!(io::stdout(), "{}", text.trim_end())?;
    Ok(())
}

/// Returns true if no new application should be started.
pub fn forward(args: &[String]) -> Result<bool> {
    static INSTANCE: OnceLock<OwnedHandle> = OnceLock::new();
    let has = |flag: &str| args.iter().any(|arg| arg == flag);
    let class = if has("--preview") { PREVIEW } else { DESKTOP };
    // A second launch can race GTK initialization. Keep the first process's
    // mutex handle alive and wait for its window before forwarding a command.
    for _ in 0..100 {
        let window = unsafe { FindWindowW(class, null()) };
        if !window.is_null() {
            let cmd = if has("--quit") {
                Command::Quit
            } else if has("--status") {
                let mut text = [0; 1024];
                let len = unsafe { GetWindowTextW(window, text.as_mut_ptr(), text.len() as i32) };
                if len == 0 {
                    return Err(io::Error::last_os_error().into());
                }
                print_status(&String::from_utf16_lossy(&text[..len as usize]))?;
                return Ok(true);
            } else if has("--pause") {
                Command::Pause
            } else if has("--resume") {
                Command::Resume
            } else if has("--toggle") {
                Command::Toggle
            } else if has("--tray") {
                return Ok(true);
            } else {
                Command::Show
            };
            if unsafe { PostMessageW(window, COMMAND, cmd as usize, 0) } == 0 {
                return Err(io::Error::last_os_error().into());
            }
            return Ok(true);
        }
        let mutex = unsafe { CreateMutexW(null(), 0, class) };
        if mutex.is_null() {
            return Err(io::Error::last_os_error().into());
        }
        let existing = unsafe { GetLastError() } == ERROR_ALREADY_EXISTS;
        let guard = unsafe { OwnedHandle::from_raw_handle(mutex) };
        if !existing {
            if has("--quit") {
                return Ok(true);
            }
            if has("--status") {
                print_status("Kotya is stopped.")?;
                return Ok(true);
            }
            let _ = INSTANCE.set(guard);
            return Ok(false);
        }
        drop(guard);
        thread::sleep(Duration::from_millis(50));
    }
    bail!("Kotya is running but its command window is unavailable")
}

impl Menu {
    pub fn spawn(self, preview: bool) -> Result<Handle> {
        let window = unsafe {
            let class = WNDCLASSW {
                lpfnWndProc: Some(window_proc),
                hInstance: GetModuleHandleW(null()),
                lpszClassName: if preview { PREVIEW } else { DESKTOP },
                ..Default::default()
            };
            if RegisterClassW(&class) == 0 {
                return Err(io::Error::last_os_error().into());
            }
            if !preview {
                TASKBAR_CREATED.get_or_init(|| RegisterWindowMessageW(w!("TaskbarCreated")));
            }
            CreateWindowExW(
                WS_EX_TOOLWINDOW,
                class.lpszClassName,
                w!("Kotya is starting."),
                WS_POPUP,
                0,
                0,
                0,
                0,
                null_mut(),
                null_mut(),
                class.hInstance,
                null(),
            )
        };
        if window.is_null() {
            return Err(io::Error::last_os_error().into());
        }
        MENU.set(Some(self));
        let has_icon = !preview && notify(window, NIM_ADD);
        Ok(Handle {
            window,
            preview,
            has_icon,
            status: RefCell::default(),
        })
    }
}

impl Handle {
    pub fn popup(&self) {
        popup(self.window);
    }

    pub fn update(&self, f: impl FnOnce(&mut Menu)) {
        MENU.with_borrow_mut(|menu| {
            if let Some(menu) = menu {
                f(menu);
            }
        });
    }

    pub fn set_status(&self, text: &str) {
        let text = text.trim_end();
        if *self.status.borrow() != text {
            let wide: Vec<_> = text.encode_utf16().chain([0]).collect();
            if unsafe { SetWindowTextW(self.window, wide.as_ptr()) } != 0 {
                self.status.replace(text.into());
            }
        }
    }
}

impl Drop for Handle {
    fn drop(&mut self) {
        MENU.set(None);
        if !self.preview {
            notify(self.window, NIM_DELETE);
        }
        unsafe {
            DestroyWindow(self.window);
            UnregisterClassW(
                if self.preview { PREVIEW } else { DESKTOP },
                GetModuleHandleW(null()),
            );
        }
    }
}

fn notify(window: HWND, operation: NOTIFY_ICON_MESSAGE) -> bool {
    unsafe {
        let mut icon = NOTIFYICONDATAW {
            cbSize: size_of::<NOTIFYICONDATAW>() as u32,
            hWnd: window,
            uID: 1,
            uFlags: NIF_ICON | NIF_MESSAGE | NIF_TIP,
            uCallbackMessage: TRAY,
            hIcon: LoadIconW(GetModuleHandleW(null()), without_provenance(1)),
            ..Default::default()
        };
        if icon.hIcon.is_null() {
            icon.hIcon = LoadIconW(null_mut(), IDI_APPLICATION);
        }
        for (ch, unit) in icon.szTip.iter_mut().zip("Kotya".encode_utf16()) {
            *ch = unit;
        }
        Shell_NotifyIconW(operation, &icon) != 0
    }
}

fn dispatch(id: usize) {
    use Command::*;
    if let Some(cmd) = [Show, Toggle, Sound, Quit, Pause, Resume, Menu]
        .into_iter()
        .find(|c| *c as usize == id)
    {
        MENU.with_borrow(|menu| {
            if let Some(menu) = menu {
                let _ = menu.tx.send(cmd);
            }
        });
    }
}

fn popup(window: HWND) {
    // TrackPopupMenu runs a nested message loop. Release the borrow first.
    let Some((enabled, sound)) = MENU.with_borrow(|menu| {
        menu.as_ref()
            .map(|m| (m.settings.enabled, m.settings.sound))
    }) else {
        return;
    };
    unsafe {
        let menu = CreatePopupMenu();
        if menu.is_null() {
            return;
        }
        let item = |cmd: Command, text| AppendMenuW(menu, MF_STRING, cmd as usize, text);
        item(Command::Show, w!("Open Kotya"));
        item(
            Command::Toggle,
            if enabled { w!("Pause") } else { w!("Resume") },
        );
        item(
            Command::Sound,
            if sound {
                w!("Mute cat sounds")
            } else {
                w!("Enable cat sounds")
            },
        );
        AppendMenuW(menu, MF_SEPARATOR, 0, null());
        item(Command::Quit, w!("Quit Kotya"));

        let mut point = POINT::default();
        GetCursorPos(&mut point);
        SetForegroundWindow(window);
        let id = TrackPopupMenu(
            menu,
            TPM_RETURNCMD | TPM_NONOTIFY | TPM_RIGHTBUTTON,
            point.x,
            point.y,
            0,
            window,
            null(),
        );
        DestroyMenu(menu);
        PostMessageW(window, WM_NULL, 0, 0);
        dispatch(id as usize);
    }
}

unsafe extern "system" fn window_proc(window: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    match msg {
        TRAY if TASKBAR_CREATED.get().is_some() => match lp as u32 {
            WM_LBUTTONUP => dispatch(Command::Show as usize),
            WM_RBUTTONUP | WM_CONTEXTMENU => dispatch(Command::Menu as usize),
            _ => {}
        },
        COMMAND | WM_CLOSE => {
            // The GTK timeout that applies commands cannot run until the menu closes.
            unsafe { EndMenu() };
            dispatch(if msg == WM_CLOSE {
                Command::Quit as usize
            } else {
                wp
            });
        }
        _ if msg != 0 && TASKBAR_CREATED.get() == Some(&msg) => {
            notify(window, NIM_ADD);
        }
        _ => return unsafe { DefWindowProcW(window, msg, wp, lp) },
    }
    0
}
