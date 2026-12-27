//! Single-file Windows distribution. This binary must start without GTK.
#![cfg_attr(windows, windows_subsystem = "windows")]

#[cfg(any(windows, test))]
mod runtime;

#[cfg(all(windows, not(test)))]
fn launch() -> anyhow::Result<i32> {
    use anyhow::{Context, ensure};
    use std::{env, path::PathBuf, process::Command};
    use windows_sys::Win32::{Foundation::INVALID_HANDLE_VALUE, System::Console::*};

    let args = env::args_os().skip(1);
    if args.len() > 0 {
        // Preserve pipes for --status, or make the calling console available
        // to the GUI child when invoked interactively from a terminal.
        unsafe {
            let out = GetStdHandle(STD_OUTPUT_HANDLE);
            if out.is_null() || out == INVALID_HANDLE_VALUE {
                AttachConsole(ATTACH_PARENT_PROCESS);
            }
        }
    }
    let local = PathBuf::from(env::var_os("LOCALAPPDATA").context("Missing LOCALAPPDATA")?);
    ensure!(
        local.is_absolute(),
        "Expected an absolute Local AppData path"
    );
    let root = local.join("kotya").join("runtime");
    let dir = runtime::prepare(
        &root,
        include_bytes!(concat!(env!("KOTYA_BUNDLE"), "/manifest.json")),
        include_bytes!(concat!(env!("KOTYA_BUNDLE"), "/runtime.zlib")),
    )
    .with_context(|| format!("Could not prepare Kotya in {}", root.display()))?;
    let result = Command::new(dir.join("kotya.exe"))
        .args(args)
        .current_dir(&dir)
        .status()
        .context("Could not start Kotya")?;
    Ok(result.code().unwrap_or(1))
}

#[cfg(all(windows, not(test)))]
fn main() {
    use windows_sys::{Win32::UI::WindowsAndMessaging::*, core::w};
    let code = launch().unwrap_or_else(|error| {
        let text = format!("{error:#}");
        eprintln!("Kotya: {text}");
        if std::env::args_os().len() == 1 {
            let message: Vec<u16> = text.encode_utf16().chain([0]).collect();
            // Both strings remain valid for this synchronous call.
            unsafe {
                MessageBoxW(
                    std::ptr::null_mut(),
                    message.as_ptr(),
                    w!("Kotya"),
                    MB_ICONERROR,
                );
            }
        }
        1
    });
    std::process::exit(code);
}

#[cfg(not(windows))]
fn main() {
    eprintln!("Build the Windows executable with tools/package-windows.sh");
    std::process::exit(1);
}
