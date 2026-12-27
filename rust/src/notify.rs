//! Panel health decisions use elapsed worker time; Windows UI lives on a separate thread.
use std::collections::VecDeque;
use std::sync::mpsc::{self, Receiver, SyncSender, TryRecvError};
use std::time::{Duration, Instant};

// Isolated days had up to 4 harmless drops/hour; storms before the 2026-12-21 disappearance had 5–10.
const REPEATED_DROP_THRESHOLD: usize = 5;
// Space storm notices six hours apart to avoid repeated interruptions.
const REPEATED_NOTICE_INTERVAL: Duration = Duration::from_secs(6 * 60 * 60);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Event {
    Lost,
    Repeated(u32),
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
    lost_warned: bool,
    prolonged: bool,
    startup_warned: bool,
    recovery: bool,
    last_drop: Option<Duration>,
    drops: VecDeque<Duration>,
    last_repeated: Option<Duration>,
    last_slow: Option<Duration>,
    pending: VecDeque<Event>,
}

impl Health {
    /// `now` is monotonic elapsed time since worker start, injected by the caller.
    pub fn update(&mut self, now: Duration, input: Input<'_>) -> Option<Event> {
        while self.drops.front().is_some_and(|t| now.saturating_sub(*t) > Duration::from_secs(3600)) {
            self.drops.pop_front();
        }
        // Check before reconnecting too: a delayed tick must not hide a long outage.
        if let Some(since) = self.gone {
            let elapsed = now.saturating_sub(since);
            if elapsed >= Duration::from_secs(5) && !self.lost_warned {
                self.lost_warned = true;
                if due(self.last_drop, now) {
                    self.last_drop = Some(now);
                    self.recovery = true;
                    self.pending.push_back(Event::Lost);
                }
            }
            if elapsed >= Duration::from_secs(30) && !self.prolonged {
                self.prolonged = true;
                self.recovery = true;
                self.pending.push_back(Event::StillGone);
            }
        }
        match input {
            Input::Lost if self.connected => {
                self.connected = false;
                self.gone = Some(now);
                self.lost_warned = false;
                self.prolonged = false;
                self.drops.push_back(now);
            }
            Input::Connected(speed) => {
                let reconnected = self.gone.is_some();
                self.connected = true;
                self.ever_connected = true;
                self.gone = None;
                self.prolonged = false;
                if matches!(speed, "Low" | "Full") && due(self.last_slow, now) {
                    self.last_slow = Some(now);
                    self.pending.push_back(Event::Slow);
                } else if matches!(speed, "High" | "Super" | "SuperPlus") && self.recovery {
                    self.recovery = false;
                    self.pending.push_back(Event::Recovery);
                }
                if reconnected && self.drops.len() >= REPEATED_DROP_THRESHOLD
                    && self.last_repeated.is_none_or(|t| now.saturating_sub(t) >= REPEATED_NOTICE_INTERVAL)
                    && !self.pending.iter().any(|e| matches!(e, Event::Repeated(_))) {
                    self.pending.push_back(Event::Repeated(self.drops.len().min(u32::MAX as usize) as u32));
                }
            }
            Input::Tick if !self.connected => {
                if !self.ever_connected && !self.startup_warned && now >= Duration::from_secs(60) {
                    self.startup_warned = true;
                    self.recovery = true;
                    self.pending.push_back(Event::NotFound);
                }
            }
            _ => {}
        }
        // Outage notices precede recovery/slow, then repeated drops. Keep the rest
        // for later updates; a repeated-drop notice waits until the panel is back.
        let next = self.pending.iter().position(|e| self.connected || !matches!(e, Event::Repeated(_)))?;
        let event = self.pending.remove(next)?;
        if matches!(event, Event::Repeated(_)) { self.last_repeated = Some(now); }
        Some(event)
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
    for event in [Event::Lost, Event::Repeated(3), Event::StillGone, Event::NotFound, Event::Slow, Event::Recovery] {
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
        assert_eq!(at(&mut h, 1, Input::Lost), None);
        assert_eq!(at(&mut h, 2, Input::Connected("High")), None);
        assert_eq!(at(&mut h, 60, Input::Tick), None);
    }
    #[test]
    fn reconnect_on_either_side_of_five_seconds() {
        for (millis, expected) in [(4999, None), (5000, Some(Event::Lost)), (5001, Some(Event::Lost))] {
            let mut h = connected();
            assert_eq!(at(&mut h, 1, Input::Lost), None);
            assert_eq!(h.update(Duration::from_millis(1000 + millis), Input::Connected("High")), expected);
            assert_eq!(at(&mut h, 7, Input::Tick), expected.map(|_| Event::Recovery));
            assert_eq!(at(&mut h, 8, Input::Tick), None);
        }
    }
    #[test]
    fn fourth_drop_is_silent_and_fifth_notifies_once_on_reconnect() {
        let mut h = connected();
        for (t, expected) in [(1, None), (10, None), (20, None), (30, None), (40, Some(Event::Repeated(5))), (50, None)] {
            assert_eq!(at(&mut h, t, Input::Lost), None);
            assert_eq!(at(&mut h, t, Input::Lost), None); // duplicate input is not a drop
            assert_eq!(at(&mut h, t + 1, Input::Connected("High")), expected);
            assert_eq!(at(&mut h, t + 2, Input::Tick), None);
        }
    }
    #[test]
    fn drops_outside_the_last_hour_do_not_count() {
        let mut h = connected();
        for t in [1, 1802, 3603, 5404] {
            assert_eq!(at(&mut h, t, Input::Lost), None);
            assert_eq!(at(&mut h, t + 1, Input::Connected("High")), None);
        }
        assert_eq!(h.drops.len(), 2);
    }
    #[test]
    fn repeated_notice_waits_six_hours_despite_continuing_drops() {
        let mut h = connected();
        for t in [1, 10, 20, 30] {
            at(&mut h, t, Input::Lost);
            assert_eq!(at(&mut h, t + 1, Input::Connected("High")), None);
        }
        at(&mut h, 40, Input::Lost);
        assert_eq!(at(&mut h, 41, Input::Connected("High")), Some(Event::Repeated(5)));
        for t in (600..=21600).step_by(600) {
            assert_eq!(at(&mut h, t, Input::Lost), None);
            assert_eq!(at(&mut h, t + 1, Input::Connected("High")), None);
        }
        assert_eq!(at(&mut h, 21639, Input::Lost), None);
        assert_eq!(at(&mut h, 21640, Input::Connected("High")), None); // one second before six hours
        assert_eq!(at(&mut h, 21641, Input::Tick), None); // only reconnects trigger a new notice
        assert_eq!(at(&mut h, 21642, Input::Lost), None);
        assert_eq!(at(&mut h, 21643, Input::Connected("High")), Some(Event::Repeated(8)));
        assert_eq!(at(&mut h, 21644, Input::Tick), None);
    }
    #[test]
    fn long_outage_then_recovery() {
        let mut h = connected();
        assert_eq!(at(&mut h, 1, Input::Lost), None);
        assert_eq!(at(&mut h, 5, Input::Tick), None);
        assert_eq!(at(&mut h, 6, Input::Tick), Some(Event::Lost));
        assert_eq!(at(&mut h, 30, Input::Tick), None);
        assert_eq!(at(&mut h, 31, Input::Tick), Some(Event::StillGone));
        assert_eq!(at(&mut h, 40, Input::Tick), None);
        assert_eq!(at(&mut h, 41, Input::Connected("SuperPlus")), Some(Event::Recovery));
        assert_eq!(at(&mut h, 42, Input::Tick), None);
    }
    #[test]
    fn still_gone_even_for_suppressed_drop() {
        let mut h = connected();
        at(&mut h, 1, Input::Lost);
        assert_eq!(at(&mut h, 6, Input::Tick), Some(Event::Lost));
        assert_eq!(at(&mut h, 7, Input::Connected("High")), Some(Event::Recovery));
        assert_eq!(at(&mut h, 10, Input::Lost), None);
        assert_eq!(at(&mut h, 15, Input::Tick), None);
        assert_eq!(at(&mut h, 39, Input::Tick), None);
        assert_eq!(at(&mut h, 40, Input::Tick), Some(Event::StillGone));
        assert_eq!(at(&mut h, 100, Input::Tick), None);
        assert_eq!(at(&mut h, 101, Input::Connected("High")), Some(Event::Recovery));
        assert_eq!(at(&mut h, 102, Input::Connected("High")), None);
    }
    #[test]
    fn suppressed_disconnect_without_other_notice_has_no_recovery() {
        let mut h = connected();
        at(&mut h, 1, Input::Lost);
        assert_eq!(at(&mut h, 6, Input::Tick), Some(Event::Lost));
        assert_eq!(at(&mut h, 7, Input::Connected("High")), Some(Event::Recovery));
        at(&mut h, 10, Input::Lost);
        assert_eq!(at(&mut h, 15, Input::Tick), None);
        assert_eq!(at(&mut h, 16, Input::Connected("High")), None);
        assert_eq!(at(&mut h, 17, Input::Tick), None);
    }
    #[test]
    fn disconnect_rate_limit_is_ten_minutes() {
        let mut h = connected();
        at(&mut h, 1, Input::Lost);
        assert_eq!(at(&mut h, 6, Input::Tick), Some(Event::Lost));
        assert_eq!(at(&mut h, 7, Input::Connected("High")), Some(Event::Recovery));
        at(&mut h, 601, Input::Lost);
        assert_eq!(at(&mut h, 605, Input::Tick), None);
        assert_eq!(at(&mut h, 606, Input::Tick), Some(Event::Lost));
        assert_eq!(at(&mut h, 607, Input::Tick), None);
    }
    #[test]
    fn recovery_then_repeated_notice_on_later_tick() {
        let mut h = connected();
        for t in [1, 5, 10, 15] {
            at(&mut h, t, Input::Lost);
            at(&mut h, t + 1, Input::Connected("High"));
        }
        assert_eq!(at(&mut h, 20, Input::Lost), None);
        assert_eq!(at(&mut h, 25, Input::Tick), Some(Event::Lost));
        assert_eq!(at(&mut h, 26, Input::Connected("High")), Some(Event::Recovery));
        assert_eq!(at(&mut h, 27, Input::Tick), Some(Event::Repeated(5)));
        assert_eq!(at(&mut h, 28, Input::Tick), None);
    }
    #[test]
    fn pending_repeated_notice_waits_for_reconnection() {
        let mut h = connected();
        for t in [1, 5, 10, 15] {
            at(&mut h, t, Input::Lost);
            at(&mut h, t + 1, Input::Connected("High"));
        }
        at(&mut h, 20, Input::Lost);
        assert_eq!(at(&mut h, 25, Input::Tick), Some(Event::Lost));
        assert_eq!(at(&mut h, 26, Input::Connected("High")), Some(Event::Recovery));
        assert_eq!(at(&mut h, 27, Input::Lost), None);
        assert_eq!(at(&mut h, 28, Input::Tick), None);
        assert_eq!(at(&mut h, 29, Input::Connected("High")), Some(Event::Repeated(5)));
        assert_eq!(at(&mut h, 30, Input::Tick), None);
    }
    #[test]
    fn slow_then_repeated_notice_on_later_tick() {
        let mut h = connected();
        for t in [1, 5, 10, 15] {
            at(&mut h, t, Input::Lost);
            at(&mut h, t + 1, Input::Connected("High"));
        }
        at(&mut h, 20, Input::Lost);
        assert_eq!(at(&mut h, 21, Input::Connected("Full")), Some(Event::Slow));
        assert_eq!(at(&mut h, 22, Input::Tick), Some(Event::Repeated(5)));
        assert_eq!(at(&mut h, 23, Input::Connected("High")), None);
    }
    #[test]
    fn delayed_tick_keeps_both_outage_notices() {
        let mut h = connected();
        at(&mut h, 1, Input::Lost);
        assert_eq!(at(&mut h, 31, Input::Tick), Some(Event::Lost));
        assert_eq!(at(&mut h, 32, Input::Tick), Some(Event::StillGone));
        assert_eq!(at(&mut h, 33, Input::Connected("High")), Some(Event::Recovery));
        assert_eq!(at(&mut h, 34, Input::Tick), None);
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
