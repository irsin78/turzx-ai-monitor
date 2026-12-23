//! Panel health decisions use elapsed worker time; Windows UI lives on a separate thread.
use std::sync::mpsc::{self, Receiver, SyncSender, TryRecvError};
use std::time::{Duration, Instant};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Event {
    Lost(u32),
    StillGone,
    NotFound,
    Slow,
    Recovery,
}

pub enum Input<'a> { Tick, Lost, Connected(&'a str) }

#[derive(Default)]
pub struct Health {
    connected: bool,
    ever_connected: bool,
    gone: Option<Duration>,
    prolonged: bool,
    startup_warned: bool,
    recovery: bool,
    last_drop: Option<Duration>,
    drops: u32,
    last_slow: Option<Duration>,
}

impl Health {
    /// `now` is monotonic elapsed time since worker start, injected by the caller.
    pub fn update(&mut self, now: Duration, input: Input<'_>) -> Option<Event> {
        match input {
            Input::Lost if self.connected => {
                self.connected = false;
                self.gone = Some(now);
                self.prolonged = false;
                self.drops = self.drops.saturating_add(1);
                if due(self.last_drop, now) {
                    self.last_drop = Some(now);
                    return Some(Event::Lost(std::mem::take(&mut self.drops)));
                }
            }
            Input::Connected(speed) => {
                self.connected = true;
                self.ever_connected = true;
                self.gone = None;
                self.prolonged = false;
                if matches!(speed, "Low" | "Full") && due(self.last_slow, now) {
                    self.last_slow = Some(now);
                    return Some(Event::Slow);
                }
                if matches!(speed, "High" | "Super" | "SuperPlus") && self.recovery {
                    self.recovery = false;
                    return Some(Event::Recovery);
                }
            }
            Input::Tick if !self.connected => {
                if self.gone.is_some_and(|t| now.saturating_sub(t) >= Duration::from_secs(30)) && !self.prolonged {
                    self.prolonged = true;
                    self.recovery = true;
                    return Some(Event::StillGone);
                }
                if !self.ever_connected && !self.startup_warned && now >= Duration::from_secs(60) {
                    self.startup_warned = true;
                    self.recovery = true;
                    return Some(Event::NotFound);
                }
            }
            _ => {}
        }
        None
    }
}

fn due(last: Option<Duration>, now: Duration) -> bool {
    last.is_none_or(|t| now.saturating_sub(t) >= Duration::from_secs(600))
}

fn take_over(elapsed: Duration, rx: &Receiver<Event>, pending: &mut Option<Event>) -> bool {
    if elapsed < Duration::from_secs(6) { return false; }
    match rx.try_recv() {
        Ok(next) => { *pending = Some(next); true }
        // Diagnostics close the sender: the final sample also needs only six seconds.
        Err(TryRecvError::Disconnected) => true,
        Err(TryRecvError::Empty) => false,
    }
}

pub struct Notifications {
    tx: SyncSender<Event>,
    thread: Option<std::thread::JoinHandle<()>>,
}

impl Notifications {
    pub fn start() -> Option<Self> {
        let (tx, rx) = mpsc::sync_channel(16);
        match std::thread::Builder::new().name("notifications".into()).spawn(move || {
            let mut pending = None;
            while let Some(event) = pending.take().or_else(|| rx.recv().ok()) {
                if crate::app::notifications_stopping() { continue; }
                if let Err(e) = show(event, &rx, &mut pending) { log::warn!("panel notification: {e:#}"); }
            }
        }) {
            Ok(thread) => Some(Self { tx, thread: Some(thread) }),
            Err(e) => { log::warn!("notification thread: {e}"); None }
        }
    }

    pub fn send(&self, event: Event) {
        if let Err(e) = self.tx.try_send(event) { log::warn!("notification queue: {e}"); }
    }

    /// Diagnostics only: let each sample finish before the windowless process exits.
    fn finish(mut self) {
        drop(self.tx);
        if let Some(thread) = self.thread.take() { let _ = thread.join(); }
    }
}

pub fn diagnostic() -> anyhow::Result<()> {
    let n = Notifications::start().ok_or_else(|| anyhow::anyhow!("notification thread unavailable"))?;
    for event in [Event::Lost(1), Event::Lost(4), Event::StillGone, Event::NotFound, Event::Slow, Event::Recovery] {
        n.send(event);
    }
    n.finish();
    Ok(())
}

fn show(event: Event, rx: &Receiver<Event>, pending: &mut Option<Event>) -> anyhow::Result<()> {
    use std::cell::Cell;
    use windows::core::w;
    use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, WPARAM};
    use windows::Win32::System::LibraryLoader::GetModuleHandleW;
    use windows::Win32::UI::{Shell::*, WindowsAndMessaging::*};
    // No AUMID/shortcut/registry registration: classic Shell balloons also work elevated.
    // Each notification owns a temporary icon and message-only window, both removed below.
    unsafe extern "system" fn wndproc(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
        if msg == WM_APP + 1 {
            // Sent messages run here inside PeekMessageW too, without entering its queue.
            if matches!((lp.0 as u32) & 0xffff, NIN_BALLOONHIDE | NIN_BALLOONTIMEOUT | NIN_BALLOONUSERCLICK) {
                let complete = unsafe { GetWindowLongPtrW(hwnd, GWLP_USERDATA) } as *const Cell<bool>;
                if !complete.is_null() { unsafe { (*complete).set(true); } }
            }
            return LRESULT(0);
        }
        unsafe { DefWindowProcW(hwnd, msg, wp, lp) }
    }
    unsafe {
        let instance = GetModuleHandleW(None)?;
        let class = w!("TurzxPanelNotification");
        let wc = WNDCLASSW { lpfnWndProc: Some(wndproc), hInstance: instance.into(), lpszClassName: class, ..Default::default() };
        // Already registered for subsequent samples on this same thread.
        RegisterClassW(&wc);
        let hwnd = CreateWindowExW(WINDOW_EX_STYLE::default(), class, w!(""), WINDOW_STYLE::default(), 0, 0, 0, 0, Some(HWND_MESSAGE), None, Some(instance.into()), None)?;
        let complete = Cell::new(false);
        SetWindowLongPtrW(hwnd, GWLP_USERDATA, &complete as *const Cell<bool> as isize);
        // Explorer may be unelevated while the scheduled worker is elevated. Allow only
        // this harmless completion callback through UIPI, not arbitrary window messages.
        if let Err(e) = ChangeWindowMessageFilterEx(hwnd, WM_APP + 1, MSGFLT_ALLOW, None) {
            log::warn!("notification callback filter: {e}");
        }
        let result = (|| -> anyhow::Result<()> {
            let mut icon = NOTIFYICONDATAW {
                cbSize: std::mem::size_of::<NOTIFYICONDATAW>() as u32,
                hWnd: hwnd, uID: 1, uFlags: NIF_ICON | NIF_MESSAGE,
                uCallbackMessage: WM_APP + 1,
                hIcon: LoadIconW(None, IDI_INFORMATION)?,
                ..Default::default()
            };
            anyhow::ensure!(Shell_NotifyIconW(NIM_ADD, &icon).as_bool(), "Shell_NotifyIconW add failed");
            let shown = (|| -> anyhow::Result<()> {
                if crate::app::notifications_stopping() { return Ok(()); }
                let (title, text) = crate::i18n::panel_notification(event);
                copy_wide(&mut icon.szInfoTitle, title);
                copy_wide(&mut icon.szInfo, &text);
                icon.uFlags = NIF_INFO;
                icon.dwInfoFlags = if event == Event::Recovery { NIIF_INFO } else { NIIF_WARNING };
                anyhow::ensure!(Shell_NotifyIconW(NIM_MODIFY, &icon).as_bool(), "Shell_NotifyIconW info failed");
                let start = Instant::now();
                while start.elapsed() < Duration::from_secs(35) && !crate::app::notifications_stopping() {
                    let mut msg = MSG::default();
                    while PeekMessageW(&mut msg, None, 0, 0, PM_REMOVE).as_bool() {
                        let _ = TranslateMessage(&msg);
                        DispatchMessageW(&msg);
                    }
                    if complete.get() { break; }
                    if take_over(start.elapsed(), rx, pending) { break; }
                    std::thread::sleep(Duration::from_millis(100));
                }
                Ok(())
            })();
            if !Shell_NotifyIconW(NIM_DELETE, &icon).as_bool() { log::warn!("notification icon removal failed"); }
            shown
        })();
        let _ = DestroyWindow(hwnd);
        result
    }
}

fn copy_wide(dst: &mut [u16], text: &str) {
    // All translations fit; reserve the terminating zero even for future longer text.
    let limit = dst.len() - 1;
    for (d, s) in dst[..limit].iter_mut().zip(text.encode_utf16()) { *d = s; }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn at(h: &mut Health, seconds: u64, input: Input<'_>) -> Option<Event> { h.update(Duration::from_secs(seconds), input) }
    fn connected() -> Health { let mut h = Health::default(); at(&mut h, 0, Input::Connected("High")); h }

    #[test]
    fn queued_event_takes_over_after_six_seconds_without_losing_it() {
        let (tx, rx) = mpsc::sync_channel(2);
        let mut pending = None;
        tx.send(Event::Recovery).unwrap();
        assert!(!take_over(Duration::from_millis(5999), &rx, &mut pending));
        assert_eq!(pending, None);
        assert!(take_over(Duration::from_secs(6), &rx, &mut pending));
        assert_eq!(pending.take(), Some(Event::Recovery));
        assert!(!take_over(Duration::from_secs(30), &rx, &mut pending));
        drop(tx);
        assert!(!take_over(Duration::from_secs(5), &rx, &mut pending));
        assert!(take_over(Duration::from_secs(6), &rx, &mut pending));
    }

    #[test]
    fn single_short_drop() {
        let mut h = connected();
        assert_eq!(at(&mut h, 1, Input::Lost), Some(Event::Lost(1)));
        assert_eq!(at(&mut h, 2, Input::Connected("High")), None);
        assert_eq!(at(&mut h, 60, Input::Tick), None);
    }
    #[test]
    fn storm_counts_since_last_notice() {
        let mut h = connected();
        assert_eq!(at(&mut h, 1, Input::Lost), Some(Event::Lost(1)));
        for t in [10, 20, 600] {
            at(&mut h, t, Input::Connected("High"));
            assert_eq!(at(&mut h, t, Input::Lost), None);
        }
        at(&mut h, 601, Input::Connected("High"));
        assert_eq!(at(&mut h, 601, Input::Lost), Some(Event::Lost(4)));
    }
    #[test]
    fn still_gone_even_for_suppressed_drop() {
        let mut h = connected();
        at(&mut h, 1, Input::Lost);
        at(&mut h, 2, Input::Connected("High"));
        assert_eq!(at(&mut h, 3, Input::Lost), None);
        assert_eq!(at(&mut h, 32, Input::Tick), None);
        assert_eq!(at(&mut h, 33, Input::Tick), Some(Event::StillGone));
        assert_eq!(at(&mut h, 100, Input::Tick), None);
        assert_eq!(at(&mut h, 101, Input::Connected("High")), Some(Event::Recovery));
        assert_eq!(at(&mut h, 102, Input::Connected("High")), None);
    }
    #[test]
    fn startup_and_recovery() {
        let mut h = Health::default();
        assert_eq!(at(&mut h, 59, Input::Tick), None);
        assert_eq!(at(&mut h, 60, Input::Tick), Some(Event::NotFound));
        assert_eq!(at(&mut h, 90, Input::Tick), None);
        assert_eq!(at(&mut h, 91, Input::Connected("Full")), Some(Event::Slow));
        assert_eq!(at(&mut h, 92, Input::Connected("unknown")), None);
        assert_eq!(at(&mut h, 93, Input::Connected("Super")), Some(Event::Recovery));
    }
    #[test]
    fn slow_rate_limit() {
        let mut h = Health::default();
        assert_eq!(at(&mut h, 0, Input::Connected("Full")), Some(Event::Slow));
        assert_eq!(at(&mut h, 599, Input::Connected("Low")), None);
        assert_eq!(at(&mut h, 600, Input::Connected("Low")), Some(Event::Slow));
    }
    #[test]
    fn normal_and_unknown_are_silent() {
        for speed in ["unknown", "High", "Super", "SuperPlus"] {
            let mut h = Health::default();
            assert_eq!(at(&mut h, 0, Input::Connected(speed)), None);
            assert_eq!(at(&mut h, 61, Input::Tick), None);
        }
    }
}
