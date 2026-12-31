//! Icon near the clock, its menu and the global shortcuts.
use crate::{kuba_profile::Mode, locale, studio};
use eframe::egui;
use mali2_inspector::language::text as t;
use std::{
    cell::RefCell,
    sync::{
        atomic::{AtomicIsize, Ordering},
        mpsc::{self, Receiver, Sender},
        Arc, Mutex,
    },
};
use windows::{
    core::{w, HSTRING, PCWSTR},
    Win32::{
        Foundation::{HWND, LPARAM, LRESULT, POINT, WPARAM},
        System::LibraryLoader::GetModuleHandleW,
        UI::{
            Input::KeyboardAndMouse::{
                RegisterHotKey, UnregisterHotKey, MOD_ALT, MOD_CONTROL, MOD_NOREPEAT,
            },
            Shell::{
                Shell_NotifyIconW, NIF_ICON, NIF_MESSAGE, NIF_TIP, NIM_ADD, NIM_DELETE, NIM_MODIFY,
                NOTIFYICONDATAW,
            },
            WindowsAndMessaging::*,
        },
    },
};

const ICON: u32 = WM_APP + 1;
const REFRESH: u32 = WM_APP + 2;
const STOP: u32 = WM_APP + 3;
const NEXT_KEY: i32 = 1;
const EQ_KEY: i32 = 2;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Event {
    Show,
    Mode(Mode),
    NextMode,
    Room(usize),
    Equalizer,
    Quit,
}
/// What the menu shows. The window updates it on every frame.
#[derive(Clone, Default, PartialEq)]
pub struct State {
    pub connected: bool,
    pub battery: Option<u32>,
    pub mode: Option<Mode>,
    pub cycle: Vec<Mode>,
    pub rooms: [bool; 4],
    pub eq: bool,
    pub shortcuts: bool,
}
impl State {
    fn tip(&self) -> String {
        let mut text = String::from("Kuba Mali 2: ");
        text += if !self.connected {
            locale::strings().not_connected
        } else {
            self.mode
                .map_or(locale::strings().connected, studio::mode_name)
        };
        if let Some(battery) = self.battery.filter(|_| self.connected) {
            text += &format!(", {battery}%");
        }
        text
    }
    fn menu(&self) -> Vec<Option<(String, bool, bool, Event)>> {
        let mut items = vec![
            Some((
                t("Abrir Kuba Audio", "Open Kuba Audio").into(),
                false,
                true,
                Event::Show,
            )),
            None,
        ];
        items.extend(self.cycle.iter().map(|&m| {
            Some((
                studio::mode_name(m).into(),
                self.mode == Some(m),
                self.connected,
                Event::Mode(m),
            ))
        }));
        items.push(None);
        items.push(Some((
            t("Equalizador", "Equalizer").into(),
            self.eq,
            true,
            Event::Equalizer,
        )));
        for (i, _) in self.rooms.iter().enumerate().filter(|(_, saved)| **saved) {
            let name = format!("{} {}", t("Perfil", "Profile"), studio::room_name(i));
            items.push(Some((name, false, self.connected, Event::Room(i))));
        }
        items.push(None);
        items.push(Some((t("Sair", "Quit").into(), false, true, Event::Quit)));
        items
    }
}

fn handle(frame: &eframe::Frame) -> Option<HWND> {
    use raw_window_handle::{HasWindowHandle, RawWindowHandle};
    match frame.window_handle().ok()?.as_raw() {
        RawWindowHandle::Win32(handle) => Some(HWND(handle.hwnd.get() as _)),
        _ => None,
    }
}

/// Shows or removes the button of a window in the taskbar.
pub fn taskbar_button(frame: &eframe::Frame, show: bool) {
    use windows::Win32::{
        System::Com::{CoCreateInstance, CoInitializeEx, CLSCTX_ALL, COINIT_APARTMENTTHREADED},
        UI::Shell::{ITaskbarList, TaskbarList},
    };
    let Some(window) = handle(frame) else {
        return;
    };
    unsafe {
        // The window thread already uses COM for drag and drop, so a repeated call is harmless.
        let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
        let Ok(list) = CoCreateInstance::<_, ITaskbarList>(&TaskbarList, None, CLSCTX_ALL) else {
            return;
        };
        let _ = list.HrInit();
        let _ = if show {
            list.AddTab(window)
        } else {
            list.DeleteTab(window)
        };
    }
}

struct Local {
    state: Arc<Mutex<State>>,
    send: Sender<Event>,
    ctx: egui::Context,
    icon: HICON,
    keys: bool,
    restarted: u32,
}
thread_local! {
    static LOCAL: RefCell<Option<Local>> = const { RefCell::new(None) };
}

pub struct Tray {
    state: Arc<Mutex<State>>,
    window: Arc<AtomicIsize>,
    pub events: Receiver<Event>,
}
impl Tray {
    pub fn start(ctx: &egui::Context) -> Self {
        let (send, events) = mpsc::channel();
        let state = Arc::new(Mutex::new(State::default()));
        let window = Arc::new(AtomicIsize::new(0));
        let (shared, handle, ctx) = (state.clone(), window.clone(), ctx.clone());
        std::thread::spawn(move || {
            if let Err(error) = unsafe { run(shared, send, ctx, &handle) } {
                eprintln!("tray: {error}");
            }
            handle.store(0, Ordering::Release);
        });
        Self {
            state,
            window,
            events,
        }
    }
    pub fn ready(&self) -> bool {
        self.window.load(Ordering::Acquire) != 0
    }
    fn post(&self, message: u32) {
        let window = self.window.load(Ordering::Acquire);
        if window != 0 {
            let _ = unsafe { PostMessageW(Some(HWND(window as _)), message, WPARAM(0), LPARAM(0)) };
        }
    }
    pub fn update(&self, state: State) {
        if let Ok(mut current) = self.state.lock() {
            if *current == state {
                return;
            }
            *current = state;
        }
        self.post(REFRESH);
    }
}
impl Drop for Tray {
    fn drop(&mut self) {
        self.post(STOP);
        // The icon leaves the tray before the process ends.
        for _ in 0..20 {
            if !self.ready() {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(10));
        }
    }
}

fn data(window: HWND) -> NOTIFYICONDATAW {
    NOTIFYICONDATAW {
        cbSize: std::mem::size_of::<NOTIFYICONDATAW>() as u32,
        hWnd: window,
        uID: 1,
        ..Default::default()
    }
}
impl Local {
    fn draw(&mut self, window: HWND, add: bool) {
        let state = self.state.lock().map(|s| s.clone()).unwrap_or_default();
        let mut icon = data(window);
        icon.uFlags = NIF_ICON | NIF_MESSAGE | NIF_TIP;
        icon.uCallbackMessage = ICON;
        icon.hIcon = self.icon;
        for (to, from) in icon.szTip[..127].iter_mut().zip(state.tip().encode_utf16()) {
            *to = from;
        }
        unsafe {
            let _ = Shell_NotifyIconW(if add { NIM_ADD } else { NIM_MODIFY }, &icon);
            if state.shortcuts != self.keys {
                self.keys = state.shortcuts;
                for (id, key) in [(NEXT_KEY, b'M'), (EQ_KEY, b'E')] {
                    if self.keys {
                        let with = MOD_CONTROL | MOD_ALT | MOD_NOREPEAT;
                        let _ = RegisterHotKey(Some(window), id, with, u32::from(key));
                    } else {
                        let _ = UnregisterHotKey(Some(window), id);
                    }
                }
            }
        }
    }
    fn send(&self, event: Event) {
        let _ = self.send.send(event);
        self.ctx.request_repaint();
    }
}

unsafe fn choose(window: HWND, state: &State) -> windows::core::Result<Option<Event>> {
    let menu = CreatePopupMenu()?;
    let items = state.menu();
    for (i, item) in items.iter().enumerate() {
        match item {
            None => AppendMenuW(menu, MF_SEPARATOR, 0, PCWSTR::null())?,
            Some((name, checked, enabled, _)) => {
                let mut flags = MF_STRING;
                if *checked {
                    flags |= MF_CHECKED;
                }
                if !enabled {
                    flags |= MF_GRAYED;
                }
                AppendMenuW(menu, flags, i + 1, &HSTRING::from(name.as_str()))?;
            }
        }
    }
    let mut at = POINT::default();
    GetCursorPos(&mut at)?;
    // Without the focus the menu would stay open after a click outside it.
    let _ = SetForegroundWindow(window);
    let chosen = TrackPopupMenu(
        menu,
        TPM_RETURNCMD | TPM_NONOTIFY | TPM_RIGHTBUTTON,
        at.x,
        at.y,
        None,
        window,
        None,
    );
    DestroyMenu(menu)?;
    let index = (chosen.0 as usize).checked_sub(1);
    Ok(index.and_then(|i| items.get(i)?.as_ref().map(|item| item.3)))
}

unsafe extern "system" fn procedure(
    window: HWND,
    message: u32,
    wide: WPARAM,
    long: LPARAM,
) -> LRESULT {
    // The menu runs its own message loop, so nothing stays borrowed while it is open.
    let with = |action: &mut dyn FnMut(&mut Local)| {
        LOCAL.with(|local| {
            if let Ok(mut local) = local.try_borrow_mut() {
                if let Some(local) = local.as_mut() {
                    action(local);
                }
            }
        })
    };
    match message {
        ICON => match long.0 as u32 {
            WM_LBUTTONDBLCLK => with(&mut |l| l.send(Event::Show)),
            WM_LBUTTONUP | WM_RBUTTONUP => {
                let mut state = State::default();
                with(&mut |l| state = l.state.lock().map(|s| s.clone()).unwrap_or_default());
                if let Ok(Some(event)) = choose(window, &state) {
                    with(&mut |l| l.send(event));
                }
            }
            _ => {}
        },
        WM_HOTKEY => with(&mut |l| {
            l.send(if wide.0 as i32 == NEXT_KEY {
                Event::NextMode
            } else {
                Event::Equalizer
            })
        }),
        REFRESH => with(&mut |l| l.draw(window, false)),
        STOP => {
            let _ = Shell_NotifyIconW(NIM_DELETE, &data(window));
            let _ = DestroyWindow(window);
        }
        WM_DESTROY => PostQuitMessage(0),
        _ => {
            // Explorer restarted and lost every icon.
            with(&mut |l| {
                if l.restarted != 0 && message == l.restarted {
                    l.draw(window, true);
                }
            });
            return DefWindowProcW(window, message, wide, long);
        }
    }
    LRESULT(0)
}

unsafe fn run(
    state: Arc<Mutex<State>>,
    send: Sender<Event>,
    ctx: egui::Context,
    handle: &AtomicIsize,
) -> windows::core::Result<()> {
    let module = GetModuleHandleW(None)?;
    let class = w!("KubaAudioTray");
    RegisterClassW(&WNDCLASSW {
        lpfnWndProc: Some(procedure),
        hInstance: module.into(),
        lpszClassName: class,
        ..Default::default()
    });
    let window = CreateWindowExW(
        WINDOW_EX_STYLE(0),
        class,
        w!("Kuba Audio"),
        WINDOW_STYLE(0),
        0,
        0,
        0,
        0,
        None,
        None,
        Some(module.into()),
        None,
    )?;
    let ico = include_bytes!("../assets/kuba-k.ico");
    let offset = LookupIconIdFromDirectoryEx(ico.as_ptr(), true, 32, 32, LR_DEFAULTCOLOR) as usize;
    let icon = match ico.get(offset..).filter(|_| offset != 0) {
        Some(bits) => CreateIconFromResourceEx(bits, true, 0x0003_0000, 32, 32, LR_DEFAULTCOLOR),
        None => LoadIconW(None, IDI_APPLICATION),
    }?;
    LOCAL.with(|local| {
        let mut local = local.borrow_mut();
        local
            .insert(Local {
                state,
                send,
                ctx,
                icon,
                keys: false,
                restarted: RegisterWindowMessageW(w!("TaskbarCreated")),
            })
            .draw(window, true);
    });
    handle.store(window.0 as isize, Ordering::Release);
    let mut message = MSG::default();
    while GetMessageW(&mut message, None, 0, 0).as_bool() {
        DispatchMessageW(&message);
    }
    let _ = DestroyIcon(icon);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn menu_shows_only_chosen_modes_and_saved_profiles() {
        let state = State {
            connected: true,
            battery: Some(80),
            mode: Some(Mode::Anc),
            cycle: vec![Mode::Anc, Mode::Normal],
            rooms: [false, true, false, false],
            ..Default::default()
        };
        let events: Vec<_> = state.menu().into_iter().flatten().map(|i| i.3).collect();
        assert_eq!(
            events,
            [
                Event::Show,
                Event::Mode(Mode::Anc),
                Event::Mode(Mode::Normal),
                Event::Equalizer,
                Event::Room(1),
                Event::Quit
            ]
        );
        assert!(state.tip().ends_with("80%"));
        assert!(!State::default().tip().contains('%'));
    }
}
