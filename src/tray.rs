//! System-tray icon with a native Win32 hidden window + context menu.
//!
//! Left-clicking the tray icon restores/focuses the app window; right-clicking
//! opens a menu with "Open SpiredmSecure" and "Exit SpiredmSecure". The app
//! keeps running here when the main window is closed.

use egui::ViewportCommand;
use std::ptr;
use std::sync::atomic::{AtomicIsize, AtomicU32, Ordering};
use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::OnceLock;
use std::thread;
use windows_sys::Win32::Foundation::{HWND, LPARAM, LRESULT, POINT, WPARAM};
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
use windows_sys::Win32::UI::Shell::{
    Shell_NotifyIconW, NIF_ICON, NIF_INFO, NIF_MESSAGE, NIF_TIP, NIIF_INFO, NIM_ADD, NIM_DELETE,
    NIM_MODIFY, NOTIFYICONDATAW,
};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    AppendMenuW, CreatePopupMenu, CreateWindowExW, DefWindowProcW, DestroyMenu, DispatchMessageW,
    GetCursorPos, GetMessageW, GetSystemMetrics, LoadIconW, LoadImageW, PostMessageW,
    PostQuitMessage, RegisterClassExW, RegisterWindowMessageW, SetForegroundWindow,
    TrackPopupMenu, TranslateMessage, HICON, HMENU, IMAGE_ICON, LR_SHARED, MF_SEPARATOR,
    MF_STRING, MSG, SM_CXSMICON, SM_CYSMICON, TPM_NONOTIFY, TPM_RETURNCMD, TPM_RIGHTBUTTON,
    WM_APP, WM_CONTEXTMENU, WM_DESTROY, WM_LBUTTONDBLCLK, WM_LBUTTONUP, WM_NULL, WM_RBUTTONUP,
    WNDCLASSEXW, WS_OVERLAPPED,
};

pub enum TrayEvent {
    Show,
    Exit,
}

const TRAY_UID: u32 = 1;
const WM_TRAY: u32 = WM_APP + 1;
const CMD_OPEN: i32 = 1;
const CMD_EXIT: i32 = 2;

static EVENTS: OnceLock<Sender<TrayEvent>> = OnceLock::new();
static CTX: OnceLock<egui::Context> = OnceLock::new();
static ICON: AtomicIsize = AtomicIsize::new(0);
static TRAY_HWND: AtomicIsize = AtomicIsize::new(0);
static TASKBAR_CREATED: AtomicU32 = AtomicU32::new(0);

/// Starts the tray icon on its own message-loop thread and returns the
/// receiver the UI polls for tray clicks / menu commands.
pub fn spawn(ctx: egui::Context) -> Receiver<TrayEvent> {
    let (tx, rx) = mpsc::channel::<TrayEvent>();
    let _ = EVENTS.set(tx);
    let _ = CTX.set(ctx);
    thread::spawn(|| unsafe {
        run_message_loop();
    });
    rx
}

fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

fn send_event(event: TrayEvent) {
    if let Some(tx) = EVENTS.get() {
        let _ = tx.send(event);
    }
    if let Some(ctx) = CTX.get() {
        ctx.request_repaint();
    }
}

unsafe fn make_nid(hwnd: HWND) -> NOTIFYICONDATAW {
    let mut nid: NOTIFYICONDATAW = NOTIFYICONDATAW::default();
    nid.cbSize = std::mem::size_of::<NOTIFYICONDATAW>() as u32;
    nid.hWnd = hwnd;
    nid.uID = TRAY_UID;
    nid.uFlags = NIF_MESSAGE | NIF_ICON | NIF_TIP;
    nid.uCallbackMessage = WM_TRAY;
    nid.hIcon = ICON.load(Ordering::Relaxed) as HICON;
    for (i, ch) in wide("SpiredmSecure - protecting this PC").iter().take(127).enumerate() {
        nid.szTip[i] = *ch;
    }
    nid
}

unsafe fn add_icon(hwnd: HWND) {
    let nid = make_nid(hwnd);
    Shell_NotifyIconW(NIM_ADD, &nid);
}

unsafe fn remove_icon(hwnd: HWND) {
    let nid = make_nid(hwnd);
    Shell_NotifyIconW(NIM_DELETE, &nid);
}

/// Shows a native tray balloon notification (e.g. when the window is closed
/// to the tray for the first time in this session).
pub fn balloon(title: &str, body: &str) {
    let raw = TRAY_HWND.load(Ordering::Relaxed);
    if raw == 0 {
        return;
    }
    unsafe {
        let hwnd = raw as HWND;
        let mut nid = make_nid(hwnd);
        nid.uFlags = NIF_INFO;
        for (i, ch) in wide(title).iter().take(63).enumerate() {
            nid.szInfoTitle[i] = *ch;
        }
        for (i, ch) in wide(body).iter().take(255).enumerate() {
            nid.szInfo[i] = *ch;
        }
        nid.dwInfoFlags = NIIF_INFO;
        Shell_NotifyIconW(NIM_MODIFY, &nid);
    }
}

unsafe extern "system" fn wnd_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    let taskbar_msg = TASKBAR_CREATED.load(Ordering::Relaxed);
    if taskbar_msg != 0 && msg == taskbar_msg {
        // Explorer restarted — re-add the tray icon.
        add_icon(hwnd);
        return 0;
    }

    if msg == WM_TRAY {
        let event = (lparam & 0xFFFF) as u32;
        match event {
            WM_LBUTTONUP | WM_LBUTTONDBLCLK => send_event(TrayEvent::Show),
            WM_RBUTTONUP | WM_CONTEXTMENU => {
                let mut pt = POINT { x: 0, y: 0 };
                GetCursorPos(&mut pt);
                let menu: HMENU = CreatePopupMenu();
                if !menu.is_null() {
                    let open = wide("Open SpiredmSecure");
                    let exit = wide("Exit SpiredmSecure");
                    AppendMenuW(menu, MF_STRING, CMD_OPEN as usize, open.as_ptr());
                    AppendMenuW(menu, MF_SEPARATOR, 0, ptr::null());
                    AppendMenuW(menu, MF_STRING, CMD_EXIT as usize, exit.as_ptr());
                    SetForegroundWindow(hwnd);
                    let cmd = TrackPopupMenu(
                        menu,
                        TPM_RETURNCMD | TPM_RIGHTBUTTON | TPM_NONOTIFY,
                        pt.x,
                        pt.y,
                        0,
                        hwnd,
                        ptr::null(),
                    );
                    PostMessageW(hwnd, WM_NULL, 0, 0);
                    DestroyMenu(menu);
                    if cmd == CMD_OPEN {
                        send_event(TrayEvent::Show);
                    } else if cmd == CMD_EXIT {
                        send_event(TrayEvent::Exit);
                    }
                }
            }
            _ => {}
        }
        return 0;
    }

    if msg == WM_DESTROY {
        remove_icon(hwnd);
        PostQuitMessage(0);
        return 0;
    }

    DefWindowProcW(hwnd, msg, wparam, lparam)
}

unsafe fn run_message_loop() {
    let hinstance = GetModuleHandleW(ptr::null());
    let class_name = wide("SpiredmTrayWindow");
    let wc = WNDCLASSEXW {
        cbSize: std::mem::size_of::<WNDCLASSEXW>() as u32,
        style: 0,
        lpfnWndProc: Some(wnd_proc),
        cbClsExtra: 0,
        cbWndExtra: 0,
        hInstance: hinstance,
        hIcon: ptr::null_mut(),
        hCursor: ptr::null_mut(),
        hbrBackground: ptr::null_mut(),
        lpszMenuName: ptr::null(),
        lpszClassName: class_name.as_ptr(),
        hIconSm: ptr::null_mut(),
    };
    RegisterClassExW(&wc);

    let title = wide("SpiredmSecure Tray");
    let hwnd = CreateWindowExW(
        0,
        class_name.as_ptr(),
        title.as_ptr(),
        WS_OVERLAPPED,
        0,
        0,
        0,
        0,
        ptr::null_mut(),
        ptr::null_mut(),
        hinstance,
        ptr::null(),
    );
    if hwnd.is_null() {
        return;
    }
    TRAY_HWND.store(hwnd as isize, Ordering::Relaxed);

    // Use the exe's embedded icon resource (ID 1 from build.rs).
    let icon_size = GetSystemMetrics(SM_CXSMICON);
    let mut icon = LoadImageW(
        hinstance,
        1 as *const u16,
        IMAGE_ICON,
        icon_size,
        GetSystemMetrics(SM_CYSMICON),
        LR_SHARED,
    );
    if icon.is_null() {
        icon = LoadIconW(hinstance, 1 as *const u16);
    }
    ICON.store(icon as isize, Ordering::Relaxed);

    let taskbar_msg = RegisterWindowMessageW(wide("TaskbarCreated").as_ptr());
    TASKBAR_CREATED.store(taskbar_msg, Ordering::Relaxed);

    add_icon(hwnd);

    let mut msg: MSG = std::mem::zeroed();
    while GetMessageW(&mut msg, ptr::null_mut(), 0, 0) > 0 {
        TranslateMessage(&msg);
        DispatchMessageW(&msg);
    }
}

/// Restores and focuses the hidden main window using egui viewport commands.
pub fn restore_window(ctx: &egui::Context) {
    ctx.send_viewport_cmd(ViewportCommand::Visible(true));
    ctx.send_viewport_cmd(ViewportCommand::Minimized(false));
    ctx.send_viewport_cmd(ViewportCommand::Focus);
    ctx.request_repaint();
}
