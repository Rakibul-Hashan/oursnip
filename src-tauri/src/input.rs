//! Watches mouse clicks and key presses while a recording with effects runs.
//!
//! Windows calls the two hooks below for every event; they only take a note and
//! pass the event on. Nothing is stored beyond a few seconds, and the keyboard
//! is not watched at all unless "Show keys" is on.

use crate::effects::{memory, Click, Keys, Look, Snapshot};
use std::{
    sync::{Arc, Mutex},
    time::{Duration, Instant},
};

#[derive(Default)]
struct State {
    /// Screen coordinates.
    clicks: Vec<Click>,
    key: Option<(String, Instant)>,
    /// The label is typed text that further characters are added to.
    typing: bool,
    new_clicks: usize,
}

/// Running watcher; stops when dropped.
pub struct Watcher {
    state: Arc<Mutex<State>>,
    #[cfg(all(windows, feature = "video-recording"))]
    thread: u32,
}

/// Longest typed text on screen.
const MAX_TEXT: usize = 26;

impl State {
    #[cfg_attr(not(windows), allow(dead_code))]
    fn click(&mut self, x: i32, y: i32) {
        let now = Instant::now();
        self.clicks.retain(|c| now.duration_since(c.at) < memory() + Duration::from_secs(1));
        self.clicks.push(Click { x: f64::from(x), y: f64::from(y), at: now });
        self.new_clicks += 1;
    }

    /// `text`: the character typed without Ctrl, Alt or Win, if any.
    fn press(&mut self, combo: String, text: Option<char>) {
        let now = Instant::now();
        let fresh = self.key.as_ref().is_some_and(|(_, at)| now.duration_since(*at) < Duration::from_millis(1200));
        let label = match (text, &self.key) {
            (Some(c), Some((old, _))) if self.typing && fresh => {
                let mut all: Vec<char> = old.chars().chain([c]).collect();
                let over = all.len().saturating_sub(MAX_TEXT);
                all.drain(..over);
                all.into_iter().collect()
            }
            (Some(c), _) => c.to_string(),
            (None, _) => combo,
        };
        self.typing = text.is_some();
        self.key = Some((label, now));
    }
}

impl Watcher {
    /// `None` when nothing needs watching or Windows refuses the hooks.
    pub fn start(look: Look) -> Option<Self> {
        if !look.needs_input() {
            return None;
        }
        Self::spawn(look.keys)
    }

    /// `map` turns screen coordinates into picture coordinates.
    pub fn snapshot(&self, cursor: Option<(f64, f64)>, map: impl Fn(f64, f64) -> (f64, f64)) -> Snapshot {
        let state = self.state.lock().unwrap();
        Snapshot {
            cursor: cursor.map(|(x, y)| map(x, y)),
            clicks: state
                .clicks
                .iter()
                .map(|c| {
                    let (x, y) = map(c.x, c.y);
                    Click { x, y, at: c.at }
                })
                .collect(),
            key: state.key.clone(),
        }
    }

    /// Clicks since the last call, for the click sound.
    #[cfg_attr(not(windows), allow(dead_code))]
    pub fn take_clicks(&self) -> usize {
        std::mem::take(&mut self.state.lock().unwrap().new_clicks)
    }
}

#[cfg(not(all(windows, feature = "video-recording")))]
impl Watcher {
    fn spawn(_keys: Keys) -> Option<Self> {
        // Highlighting the pointer works everywhere; clicks and keys need hooks.
        Some(Self { state: Arc::default() })
    }
}

#[cfg(all(windows, feature = "video-recording"))]
mod hooks {
    use super::{Arc, Keys, Mutex, State, Watcher};
    use windows::Win32::{
        Foundation::{LPARAM, LRESULT, WPARAM},
        System::Threading::GetCurrentThreadId,
        UI::{
            Input::KeyboardAndMouse::{
                GetAsyncKeyState, GetKeyState, ToUnicode, VIRTUAL_KEY, VK_BACK, VK_CAPITAL, VK_CONTROL, VK_DELETE,
                VK_DOWN, VK_END, VK_ESCAPE, VK_F1, VK_F24, VK_HOME, VK_INSERT, VK_LEFT, VK_LWIN, VK_MENU, VK_NEXT,
                VK_PACKET, VK_PRIOR, VK_RETURN, VK_RIGHT, VK_RWIN, VK_SHIFT, VK_SNAPSHOT, VK_SPACE, VK_TAB, VK_UP,
            },
            WindowsAndMessaging::{
                CallNextHookEx, GetMessageW, PostThreadMessageW, SetWindowsHookExW, UnhookWindowsHookEx, HC_ACTION,
                KBDLLHOOKSTRUCT, MSG, MSLLHOOKSTRUCT, WH_KEYBOARD_LL, WH_MOUSE_LL, WM_KEYDOWN, WM_LBUTTONDOWN,
                WM_MBUTTONDOWN, WM_QUIT, WM_RBUTTONDOWN, WM_SYSKEYDOWN,
            },
        },
    };

    /// Hooks are plain functions, so they find the running watcher here.
    static ACTIVE: Mutex<Option<(Arc<Mutex<State>>, Keys)>> = Mutex::new(None);

    unsafe extern "system" fn on_mouse(code: i32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
        if code == HC_ACTION as i32 && matches!(wparam.0 as u32, WM_LBUTTONDOWN | WM_RBUTTONDOWN | WM_MBUTTONDOWN) {
            // SAFETY: for HC_ACTION Windows passes a valid MSLLHOOKSTRUCT.
            let at = unsafe { (*(lparam.0 as *const MSLLHOOKSTRUCT)).pt };
            if let Some((state, _)) = ACTIVE.lock().unwrap().as_ref() {
                state.lock().unwrap().click(at.x, at.y);
            }
        }
        // SAFETY: passes the event on unchanged.
        unsafe { CallNextHookEx(None, code, wparam, lparam) }
    }

    unsafe extern "system" fn on_key(code: i32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
        if code == HC_ACTION as i32 && matches!(wparam.0 as u32, WM_KEYDOWN | WM_SYSKEYDOWN) {
            // SAFETY: for HC_ACTION Windows passes a valid KBDLLHOOKSTRUCT.
            let key = unsafe { *(lparam.0 as *const KBDLLHOOKSTRUCT) };
            let active = ACTIVE.lock().unwrap().clone();
            if let Some((state, keys)) = active {
                if let Some((combo, text)) = describe(key.vkCode as u16, key.scanCode, keys) {
                    state.lock().unwrap().press(combo, text);
                }
            }
        }
        // SAFETY: passes the event on unchanged.
        unsafe { CallNextHookEx(None, code, wparam, lparam) }
    }

    fn down(key: VIRTUAL_KEY) -> bool {
        // SAFETY: reads the key state only.
        unsafe { GetAsyncKeyState(i32::from(key.0)) < 0 }
    }

    fn special(vk: VIRTUAL_KEY) -> Option<String> {
        if (VK_F1.0..=VK_F24.0).contains(&vk.0) {
            return Some(format!("F{}", vk.0 - VK_F1.0 + 1));
        }
        let name = match vk {
            VK_ESCAPE => "Esc",
            VK_RETURN => "Enter",
            VK_TAB => "Tab",
            VK_BACK => "Backspace",
            VK_DELETE => "Delete",
            VK_INSERT => "Insert",
            VK_HOME => "Home",
            VK_END => "End",
            VK_PRIOR => "Page Up",
            VK_NEXT => "Page Down",
            VK_LEFT => "←",
            VK_RIGHT => "→",
            VK_UP => "↑",
            VK_DOWN => "↓",
            VK_SNAPSHOT => "Print Screen",
            _ => return None,
        };
        Some(name.into())
    }

    /// What the key types with the current Shift and Caps Lock.
    fn typed(vk: VIRTUAL_KEY, scan: u32, shift: bool) -> Option<char> {
        let mut keys = [0u8; 256];
        if shift {
            keys[usize::from(VK_SHIFT.0)] = 0x80;
        }
        // SAFETY: reads the toggle state only.
        if unsafe { GetKeyState(i32::from(VK_CAPITAL.0)) } & 1 != 0 {
            keys[usize::from(VK_CAPITAL.0)] = 1;
        }
        let mut out = [0u16; 4];
        // SAFETY: buffers are valid; flag 4 leaves the keyboard state (dead keys) alone.
        let n = unsafe { ToUnicode(u32::from(vk.0), scan, Some(&keys), &mut out, 4) };
        if n < 1 {
            return None;
        }
        char::decode_utf16(out[..n as usize].iter().copied()).next()?.ok().filter(|c| !c.is_control())
    }

    /// Label for a pressed key, or `None` when it should not be shown.
    fn describe(vk: u16, scan: u32, keys: Keys) -> Option<(String, Option<char>)> {
        let vk = VIRTUAL_KEY(vk);
        // The modifiers themselves (also left/right variants) only show in combinations.
        if matches!(vk, VK_SHIFT | VK_CONTROL | VK_MENU | VK_LWIN | VK_RWIN | VK_CAPITAL | VK_PACKET)
            || (0xA0..=0xA5).contains(&vk.0)
        {
            return None;
        }
        let (ctrl, alt, shift) = (down(VK_CONTROL), down(VK_MENU), down(VK_SHIFT));
        let win = down(VK_LWIN) || down(VK_RWIN);
        let combination = ctrl || alt || win;
        let name = special(vk);
        if !combination && name.is_none() {
            // Plain typing.
            return (keys == Keys::All).then(|| typed(vk, scan, shift)).flatten().map(|c| (String::new(), Some(c)));
        }
        let key = match name {
            Some(n) => n,
            None if vk == VK_SPACE => "Space".into(),
            None => typed(vk, scan, false)?.to_uppercase().to_string(),
        };
        let mut parts: Vec<String> = [(win, "Win"), (ctrl, "Ctrl"), (alt, "Alt"), (shift, "Shift")]
            .into_iter()
            .filter(|(on, _)| *on)
            .map(|(_, n)| n.to_string())
            .collect();
        parts.push(key);
        Some((parts.join(" + "), None))
    }

    impl Watcher {
        pub(super) fn spawn(keys: Keys) -> Option<Self> {
            let state = Arc::new(Mutex::new(State::default()));
            *ACTIVE.lock().unwrap() = Some((state.clone(), keys));
            let (tx, rx) = std::sync::mpsc::channel();
            // The hooks run on the thread that installed them, which needs a message loop.
            std::thread::spawn(move || {
                // SAFETY: the hooks are removed on this same thread before it ends.
                unsafe {
                    let mouse = SetWindowsHookExW(WH_MOUSE_LL, Some(on_mouse), None, 0);
                    let keyboard =
                        (keys != Keys::Off).then(|| SetWindowsHookExW(WH_KEYBOARD_LL, Some(on_key), None, 0));
                    let mut msg = MSG::default();
                    // Creates the thread's message queue, so the stop message cannot get lost.
                    let _ = windows::Win32::UI::WindowsAndMessaging::PeekMessageW(
                        &raw mut msg,
                        None,
                        0,
                        0,
                        windows::Win32::UI::WindowsAndMessaging::PM_NOREMOVE,
                    );
                    if let Err(e) = &mouse {
                        log::warn!("mouse effects: {e}");
                    }
                    let _ = tx.send(GetCurrentThreadId());
                    while GetMessageW(&raw mut msg, None, 0, 0).as_bool() {}
                    for hook in [mouse.ok(), keyboard.and_then(Result::ok)].into_iter().flatten() {
                        let _ = UnhookWindowsHookEx(hook);
                    }
                }
            });
            rx.recv().ok().map(|thread| Self { state, thread })
        }
    }

    impl Drop for Watcher {
        fn drop(&mut self) {
            *ACTIVE.lock().unwrap() = None;
            // SAFETY: only asks our own thread to end.
            unsafe {
                let _ = PostThreadMessageW(self.thread, WM_QUIT, WPARAM(0), LPARAM(0));
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn typed_text_grows_and_shortcuts_replace_it() {
        let mut s = State::default();
        for c in "hello".chars() {
            s.press(String::new(), Some(c));
        }
        assert_eq!(s.key.as_ref().unwrap().0, "hello");
        s.press("Ctrl + S".into(), None);
        assert_eq!(s.key.as_ref().unwrap().0, "Ctrl + S");
        s.press(String::new(), Some('a'));
        assert_eq!(s.key.as_ref().unwrap().0, "a");
        for _ in 0..60 {
            s.press(String::new(), Some('b'));
        }
        assert_eq!(s.key.unwrap().0.chars().count(), MAX_TEXT);
    }
}
