// Native overlays share GTK's UI thread and message pump. Only the mouse
// device is registered, with ordinary input still delivered to other apps.
use super::*;
use anyhow::{Context, ensure};
use std::{
    cell::RefCell,
    collections::VecDeque,
    io,
    ptr::{null, null_mut},
};
use windows_sys::{
    Win32::{
        Foundation::{FreeLibrary, HINSTANCE, HMODULE, HWND, LPARAM, LRESULT, POINT, SIZE, WPARAM},
        Graphics::Gdi::*,
        System::LibraryLoader::{
            GetModuleHandleW, GetProcAddress, LOAD_LIBRARY_SEARCH_SYSTEM32, LoadLibraryExW,
        },
        UI::{
            HiDpi::*,
            Input::{KeyboardAndMouse::*, *},
            WindowsAndMessaging::*,
        },
    },
    core::{BOOL, PCWSTR, s, w},
};

const CLASS: PCWSTR = w!("Kotya.Cursor.Layer");

// These entry points can be missing or unavailable (for example under Wine).
// Keep the normal pointer and run as a companion in that case.
struct Library(HMODULE);
impl Drop for Library {
    fn drop(&mut self) {
        unsafe { FreeLibrary(self.0) };
    }
}

type MagLifecycle = unsafe extern "system" fn() -> BOOL;
type MagShow = unsafe extern "system" fn(BOOL) -> BOOL;

struct SystemCursor {
    _library: Library,
    show: MagShow,
    uninitialize: MagLifecycle,
    hidden: bool,
}
impl SystemCursor {
    fn open() -> Option<Self> {
        // Resolve only the system DLL, using the signatures in magnification.h.
        // Keep its handle until the last call to MagUninitialize.
        unsafe {
            let module = LoadLibraryExW(
                w!("Magnification.dll"),
                null_mut(),
                LOAD_LIBRARY_SEARCH_SYSTEM32,
            );
            if module.is_null() {
                return None;
            }
            let library = Library(module);
            let initialize: MagLifecycle =
                std::mem::transmute(GetProcAddress(module, s!("MagInitialize"))?);
            let show: MagShow =
                std::mem::transmute(GetProcAddress(module, s!("MagShowSystemCursor"))?);
            let uninitialize: MagLifecycle =
                std::mem::transmute(GetProcAddress(module, s!("MagUninitialize"))?);
            if initialize() == 0 {
                return None;
            }
            Some(Self {
                _library: library,
                show,
                uninitialize,
                hidden: false,
            })
        }
    }
    fn set_hidden(&mut self, hidden: bool) -> bool {
        // This API is not reference-counted. Only undo a change we made.
        if self.hidden != hidden {
            if unsafe { (self.show)(i32::from(!hidden)) } == 0 {
                return false;
            }
            self.hidden = hidden;
        }
        true
    }
}
impl Drop for SystemCursor {
    fn drop(&mut self) {
        self.set_hidden(false);
        unsafe { (self.uninitialize)() };
    }
}

// Keep the thread's GTK DPI context intact between Win32 calls. The two
// tiles and the pointer share physical pixels, even across dissimilar DPIs.
struct PhysicalPixels(DPI_AWARENESS_CONTEXT);
impl PhysicalPixels {
    fn enter() -> Self {
        Self(unsafe { SetThreadDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2) })
    }
}
impl Drop for PhysicalPixels {
    fn drop(&mut self) {
        if !self.0.is_null() {
            unsafe { SetThreadDpiAwarenessContext(self.0) };
        }
    }
}

struct MouseEvent {
    point: Pt,
    flags: u32,
    delta: i16,
}

thread_local! {
    // The raw-input sink is unique to this process. Bound the backlog if a
    // drag or a modal dialog delays the next animation frame.
    static EVENTS: RefCell<VecDeque<MouseEvent>> = const { RefCell::new(VecDeque::new()) };
}

unsafe extern "system" fn window_proc(
    hwnd: HWND,
    message: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    match message {
        WM_NCHITTEST => return HTTRANSPARENT as LRESULT,
        WM_MOUSEACTIVATE => return MA_NOACTIVATE as LRESULT,
        WM_INPUT => {
            let mut raw = RAWINPUT::default();
            let mut size = size_of::<RAWINPUT>() as u32;
            // WM_INPUT's handle is valid only during this call. Copy the
            // fixed-size mouse packet before DefWindowProc releases it.
            let read = unsafe {
                GetRawInputData(
                    lparam as HRAWINPUT,
                    RID_INPUT,
                    (&raw mut raw).cast(),
                    &mut size,
                    size_of::<RAWINPUTHEADER>() as u32,
                )
            };
            if read == size_of::<RAWINPUT>() as u32 && raw.header.dwType == RIM_TYPEMOUSE {
                let buttons = unsafe { raw.data.mouse.Anonymous.Anonymous };
                if buttons.usButtonFlags != 0 {
                    // Use the event-time position for a press followed by
                    // motion before the next tick. Desktop origins can be negative.
                    let packed = unsafe { GetMessagePos() };
                    let event = MouseEvent {
                        point: Pt(f64::from(packed as i16), f64::from((packed >> 16) as i16)),
                        flags: u32::from(buttons.usButtonFlags),
                        delta: buttons.usButtonData as i16,
                    };
                    let _ = EVENTS.try_with(|events| {
                        if let Ok(mut queue) = events.try_borrow_mut() {
                            if queue.len() == 128 {
                                queue.pop_front();
                            }
                            queue.push_back(event);
                        }
                    });
                }
            }
        }
        _ => {}
    }
    unsafe { DefWindowProcW(hwnd, message, wparam, lparam) }
}

impl MouseEvent {
    fn feed(&self, track: &mut Track, now: f64, sleep_after: f64, busy: bool) {
        let mut sample = Sample {
            point: self.point,
            buttons: track.input.buttons,
            busy,
            wheel: 0,
        };
        // Replay both edges if a short click occurs entirely between ticks.
        for (bit, down, up) in [
            (1, RI_MOUSE_LEFT_BUTTON_DOWN, RI_MOUSE_LEFT_BUTTON_UP),
            (2, RI_MOUSE_RIGHT_BUTTON_DOWN, RI_MOUSE_RIGHT_BUTTON_UP),
            (4, RI_MOUSE_MIDDLE_BUTTON_DOWN, RI_MOUSE_MIDDLE_BUTTON_UP),
        ] {
            if self.flags & down != 0 {
                sample.buttons |= bit;
                track.feed(sample, now, sleep_after);
            }
            if self.flags & up != 0 {
                sample.buttons &= !bit;
                track.feed(sample, now, sleep_after);
            }
        }
        if self.flags & (RI_MOUSE_WHEEL | RI_MOUSE_HWHEEL) != 0 {
            let direction = if self.flags & RI_MOUSE_WHEEL != 0 {
                1
            } else {
                -1
            };
            sample.wheel = direction * i32::from(self.delta.signum());
            track.feed(sample, now, sleep_after);
        }
    }
}

fn checked(ok: bool, operation: &'static str) -> Result<()> {
    if ok {
        Ok(())
    } else {
        Err(io::Error::last_os_error()).context(operation)
    }
}

// Reuse one top-down, 32-bit DIB per layer until its dimensions change.
struct Bitmap {
    dc: HDC,
    handle: HBITMAP,
    pixels: *mut u8,
    side: i32,
}

impl Bitmap {
    fn new(side: i32) -> Result<Self> {
        let info = BITMAPINFO {
            bmiHeader: BITMAPINFOHEADER {
                biSize: size_of::<BITMAPINFOHEADER>() as u32,
                biWidth: side,
                biHeight: -side,
                biPlanes: 1,
                biBitCount: 32,
                biCompression: BI_RGB,
                ..Default::default()
            },
            ..Default::default()
        };
        let dc = unsafe { CreateCompatibleDC(null_mut()) };
        checked(!dc.is_null(), "CreateCompatibleDC")?;
        let mut bits = null_mut();
        let handle =
            unsafe { CreateDIBSection(dc, &info, DIB_RGB_COLORS, &mut bits, null_mut(), 0) };
        let bitmap = Self {
            dc,
            handle,
            pixels: bits.cast(),
            side,
        };
        checked(!handle.is_null() && !bits.is_null(), "CreateDIBSection")?;
        checked(
            !unsafe { SelectObject(dc, handle) }.is_null(),
            "SelectObject",
        )?;
        Ok(bitmap)
    }

    fn present(&self, hwnd: HWND, dest: POINT, data: &[u8]) -> Result<()> {
        let size = SIZE {
            cx: self.side,
            cy: self.side,
        };
        let alpha = BLENDFUNCTION {
            BlendOp: AC_SRC_OVER as u8,
            BlendFlags: 0,
            SourceConstantAlpha: 255,
            AlphaFormat: AC_SRC_ALPHA as u8,
        };
        // On Windows Cairo ARGB32 and the DIB both store premultiplied
        // BGRA, with each row exactly four bytes per pixel.
        ensure!(
            data.len() == self.side as usize * self.side as usize * 4,
            "Unexpected overlay stride"
        );
        unsafe {
            std::ptr::copy_nonoverlapping(data.as_ptr(), self.pixels, data.len());
            checked(
                UpdateLayeredWindow(
                    hwnd,
                    null_mut(),
                    &dest,
                    &size,
                    self.dc,
                    &POINT::default(),
                    0,
                    &alpha,
                    ULW_ALPHA,
                ) != 0,
                "UpdateLayeredWindow",
            )
        }
    }
}

impl Drop for Bitmap {
    fn drop(&mut self) {
        unsafe {
            // Delete the DC first so the DIB is no longer selected into it.
            DeleteDC(self.dc);
            if !self.handle.is_null() {
                DeleteObject(self.handle);
            }
        }
    }
}

struct Layer {
    hwnd: HWND,
    visible: bool,
    bitmap: Option<Bitmap>,
}

impl Layer {
    fn new(instance: HINSTANCE, name: PCWSTR) -> Result<Self> {
        let style =
            WS_EX_LAYERED | WS_EX_TRANSPARENT | WS_EX_NOACTIVATE | WS_EX_TOOLWINDOW | WS_EX_TOPMOST;
        let hwnd = unsafe {
            CreateWindowExW(
                style,
                CLASS,
                name,
                WS_POPUP,
                0,
                0,
                1,
                1,
                null_mut(),
                null_mut(),
                instance,
                null(),
            )
        };
        checked(!hwnd.is_null(), "CreateWindowExW")?;
        Ok(Self {
            hwnd,
            visible: false,
            bitmap: None,
        })
    }

    fn hide(&mut self) {
        if self.visible {
            unsafe { ShowWindow(self.hwnd, SW_HIDE) };
            self.visible = false;
        }
    }

    fn draw(&mut self, part: Part, track: &Track, pose: Pose, s: &Settings) -> Result<()> {
        let Some(point) = part.anchor(track, s) else {
            self.hide();
            return Ok(());
        };
        let anchor = POINT {
            x: point.0.floor() as i32,
            y: point.1.floor() as i32,
        };
        let monitor = unsafe { MonitorFromPoint(anchor, MONITOR_DEFAULTTONEAREST) };
        let mut info = MONITORINFO {
            cbSize: size_of::<MONITORINFO>() as u32,
            ..Default::default()
        };
        checked(
            unsafe { GetMonitorInfoW(monitor, &mut info) } != 0,
            "GetMonitorInfoW",
        )?;
        let r = info.rcMonitor;
        let origin = Pt(r.left.into(), r.top.into());
        let dimensions = Pt((r.right - r.left).into(), (r.bottom - r.top).into());
        let tile = part.tile(point, origin, dimensions, s, 1);
        let dest = POINT {
            x: r.left + tile.left,
            y: r.top + tile.top,
        };
        if self.bitmap.as_ref().is_none_or(|b| b.side != tile.side) {
            self.bitmap = Some(Bitmap::new(tile.side)?);
        }
        let mut image = tile.render(track, pose, s);
        let data = image.data()?;
        self.bitmap
            .as_ref()
            .unwrap()
            .present(self.hwnd, dest, &data)?;
        if !self.visible {
            checked(
                unsafe {
                    SetWindowPos(
                        self.hwnd,
                        HWND_TOPMOST,
                        0,
                        0,
                        0,
                        0,
                        SWP_SHOWWINDOW | SWP_NOACTIVATE | SWP_NOMOVE | SWP_NOSIZE,
                    )
                } != 0,
                "SetWindowPos",
            )?;
            self.visible = true;
        }
        Ok(())
    }
}

impl Drop for Layer {
    fn drop(&mut self) {
        unsafe { DestroyWindow(self.hwnd) };
    }
}

struct Class(HINSTANCE);
impl Drop for Class {
    fn drop(&mut self) {
        unsafe { UnregisterClassW(CLASS, self.0) };
    }
}

pub(super) struct Windows {
    cursor: Option<SystemCursor>,
    layers: [Layer; 2],
    // Fields drop in declaration order. Destroy both windows before their class.
    _class: Class,
    listening: bool,
    wait: [HCURSOR; 2],
}

impl Windows {
    pub(super) fn new() -> Result<Self> {
        let _dpi = PhysicalPixels::enter();
        let instance = unsafe { GetModuleHandleW(null()) };
        checked(!instance.is_null(), "GetModuleHandleW")?;
        let wc = WNDCLASSW {
            hInstance: instance,
            lpszClassName: CLASS,
            lpfnWndProc: Some(window_proc),
            ..Default::default()
        };
        checked(unsafe { RegisterClassW(&wc) } != 0, "RegisterClassW")?;
        let class = Class(instance);
        let cat = Layer::new(instance, w!("Kotya Overlay"))?;
        let marker = Layer::new(instance, w!("Kotya Marker"))?;
        Ok(Self {
            cursor: SystemCursor::open(),
            layers: [cat, marker],
            _class: class,
            listening: false,
            wait: [IDC_WAIT, IDC_APPSTARTING].map(|id| unsafe { LoadCursorW(null_mut(), id) }),
        })
    }

    fn restore(&mut self) -> Result<()> {
        if let Some(cursor) = &mut self.cursor {
            ensure!(
                cursor.set_hidden(false),
                "Could not restore the Windows pointer"
            );
        }
        self.layers[1].hide();
        Ok(())
    }

    fn listen(&mut self, enable: bool) -> Result<()> {
        if self.listening != enable {
            let mouse = RAWINPUTDEVICE {
                usUsagePage: 1,
                usUsage: 2,
                dwFlags: if enable {
                    RIDEV_INPUTSINK
                } else {
                    RIDEV_REMOVE
                },
                hwndTarget: if enable {
                    self.layers[0].hwnd
                } else {
                    null_mut()
                },
            };
            checked(
                unsafe { RegisterRawInputDevices(&mouse, 1, size_of::<RAWINPUTDEVICE>() as u32) }
                    != 0,
                "RegisterRawInputDevices",
            )?;
            self.listening = enable;
            EVENTS.with(|events| events.borrow_mut().clear());
        }
        Ok(())
    }
}

impl Desktop for Windows {
    fn name(&self) -> &'static str {
        "Windows"
    }

    fn supports_replacement(&self) -> bool {
        self.cursor.is_some()
    }

    fn poll(&mut self, track: &mut Track, s: &Settings, now: f64) -> Result<bool> {
        let mut cursor = POINT::default();
        if !s.enabled || unsafe { GetPhysicalCursorPos(&mut cursor) } == 0 {
            self.hide()?;
            return Ok(false);
        }
        if !s.replace {
            self.restore()?;
        }
        self.listen(true)?;
        let mut info = CURSORINFO {
            cbSize: size_of::<CURSORINFO>() as u32,
            ..Default::default()
        };
        let busy = unsafe { GetCursorInfo(&mut info) } != 0
            && !info.hCursor.is_null()
            && self.wait.contains(&info.hCursor);
        EVENTS.with(|events| {
            for event in events.borrow_mut().drain(..) {
                event.feed(track, now, s.sleep_after, busy);
            }
        });
        // Resync held mouse buttons even after missed events, switching
        // desktops, or resuming mid-drag. No keyboard device is registered.
        let down = |key| i32::from(unsafe { GetAsyncKeyState(i32::from(key)) } < 0);
        track.feed(
            Sample {
                point: Pt(cursor.x.into(), cursor.y.into()),
                buttons: down(VK_LBUTTON) | (down(VK_RBUTTON) << 1) | (down(VK_MBUTTON) << 2),
                wheel: 0,
                busy,
            },
            now,
            s.sleep_after,
        );
        Ok(true)
    }

    fn show(&mut self, track: &Track, pose: Pose, s: &Settings) -> Result<()> {
        if !s.enabled {
            return self.hide();
        }
        let _dpi = PhysicalPixels::enter();
        let mut effective = *s;
        effective.replace &= self.supports_replacement();
        if !effective.replace {
            self.restore()?;
        }
        for (layer, part) in self.layers.iter_mut().zip(Part::ALL) {
            if let Err(e) = layer.draw(part, track, pose, &effective) {
                self.hide()?;
                return Err(e);
            }
        }
        // Hide only after the marker is visible. A failed request leaves
        // Windows in control of the pointer for the rest of this session.
        if effective.replace
            && let Some(cursor) = &mut self.cursor
            && !cursor.set_hidden(true)
        {
            self.cursor = None;
            self.layers[1].hide();
        }
        Ok(())
    }

    fn hide(&mut self) -> Result<()> {
        self.restore()?;
        self.layers[0].hide();
        self.listen(false)
    }
}

impl Drop for Windows {
    fn drop(&mut self) {
        let _ = self.hide();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn replay(track: &mut Track, flags: u32, delta: i16) {
        MouseEvent {
            point: Pt::default(),
            flags,
            delta,
        }
        .feed(track, 0.1, 15., false)
    }
    fn stationary() -> Track {
        let mut tr = Track::default();
        tr.feed(Sample::default(), 0., 15.);
        tr
    }
    #[test]
    fn short_edge_pairs() {
        for (down, up, mask, expected) in [
            (
                RI_MOUSE_LEFT_BUTTON_DOWN,
                RI_MOUSE_LEFT_BUTTON_UP,
                1,
                Action::Left,
            ),
            (
                RI_MOUSE_RIGHT_BUTTON_DOWN,
                RI_MOUSE_RIGHT_BUTTON_UP,
                2,
                Action::Right,
            ),
            (
                RI_MOUSE_MIDDLE_BUTTON_DOWN,
                RI_MOUSE_MIDDLE_BUTTON_UP,
                4,
                Action::Both,
            ),
        ] {
            for combine in [false, true] {
                let mut tr = stationary();
                if combine {
                    replay(&mut tr, down | up, 0)
                } else {
                    replay(&mut tr, down, 0);
                    assert_eq!(tr.input.buttons, mask);
                    replay(&mut tr, up, 0)
                }
                tr.feed(Sample::default(), 0.1, 15.);
                assert_eq!(tr.input.buttons, 0);
                assert_eq!(tr.advance(0.17, &Settings::default()).action, expected);
            }
        }
    }
    #[test]
    fn signed_wheel() {
        for dir in [-1, 1] {
            for flags in [RI_MOUSE_WHEEL, RI_MOUSE_HWHEEL] {
                let mut tr = stationary();
                replay(&mut tr, flags, dir * 120);
                tr.feed(Sample::default(), 0.1, 15.);
                let pose = tr.advance(0.17, &Settings::default());
                assert_eq!(pose.action, Action::Roll);
                assert_eq!(pose.reverse, (dir < 0) ^ (flags == RI_MOUSE_HWHEEL));
            }
        }
    }
}
