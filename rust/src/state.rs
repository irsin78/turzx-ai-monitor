//! Data shared between the collector threads and the renderer.

use std::collections::{HashMap, VecDeque};

use crate::sources::ai::{HttpStatus, RateLimited, SignedOut, Usage};
use crate::sensors::Hardware;
use crate::ui::HIST_LEN;
use crate::sources::weather::Weather;

pub const AI_NAMES: [&str; 3] = ["Claude", "Codex", "Antigravity"];

/// Why an AI value is missing or stale, reduced to what the screen shows.
#[derive(Clone, Debug)]
pub enum AiErr {
    RateLimited(f64),
    /// HTTP 401 or a CLI without a plan login: sign in again
    SignedOut,
    Http(u16),
    Other(String),
}

impl AiErr {
    pub fn from(e: &anyhow::Error) -> Self {
        if let Some(r) = e.downcast_ref::<RateLimited>() {
            AiErr::RateLimited(r.0)
        } else if e.downcast_ref::<SignedOut>().is_some() || e.downcast_ref::<HttpStatus>().is_some_and(|h| h.0 == 401) {
            AiErr::SignedOut
        } else if let Some(h) = e.downcast_ref::<HttpStatus>() {
            AiErr::Http(h.0)
        } else if let Some(h) = e.downcast_ref::<ureq::Error>() {
            AiErr::Other(match h {
                ureq::Error::Timeout(_) => "Timeout".into(),
                ureq::Error::Io(_) | ureq::Error::HostNotFound | ureq::Error::ConnectionFailed => "Network".into(),
                _ => "HTTP".into(),
            })
        } else {
            AiErr::Other("Error".into())
        }
    }
}

pub const HIST_KEYS: [&str; 17] = [
    "cpu", "ram", "gpu", "vram", "net_down", "net_up", "disk_read", "disk_write", "fan_radiator", "fan_pump", "fan_gpu",
    "cpu_temp", "ram_temp", "gpu_temp", "vram_temp", "disk0", "disk1",
];

#[derive(Clone, Default)]
pub struct State {
    pub hw: Hardware,
    pub weather: Option<Weather>,
    /// Claude Code / Codex sessions that finished or wait for the user
    pub agents: crate::agent_status::Sessions,
    pub ai: HashMap<&'static str, Usage>,
    pub ai_err: HashMap<&'static str, AiErr>,
    /// Gemini API spend this month (Google Cloud budget), when set up
    pub api_cost: Option<crate::sources::api_cost::ApiCost>,
    /// One sample per second, oldest first (scrolling graphs)
    pub hist: HashMap<&'static str, VecDeque<Option<f64>>>,
    /// Per-core CPU usage, same layout as `hist`
    pub cores: Vec<VecDeque<Option<f64>>>,
}

impl State {
    pub fn new() -> Self {
        let mut s = State::default();
        for k in HIST_KEYS {
            s.hist.insert(k, VecDeque::with_capacity(HIST_LEN));
        }
        s
    }

    pub fn record(&mut self, hw: &Hardware) {
        let pct = |used: Option<f64>, total: Option<f64>| Some(used? / total? * 100.0);
        let values = [
            ("cpu", hw.cpu), ("ram", pct(hw.ram_used, hw.ram_total)), ("gpu", hw.gpu),
            ("vram", pct(hw.vram_used, hw.vram_total)), ("net_down", hw.net_down), ("net_up", hw.net_up),
            ("disk_read", hw.disk_read), ("disk_write", hw.disk_write),
            ("fan_radiator", hw.fan_radiator), ("fan_pump", hw.fan_pump), ("fan_gpu", hw.fan_gpu),
            ("cpu_temp", hw.cpu_temp), ("ram_temp", hw.ram_temp), ("gpu_temp", hw.gpu_temp),
            ("vram_temp", hw.vram_temp),
            ("disk0", hw.disks.first().and_then(|d| d.1)),
            ("disk1", hw.disks.get(1).and_then(|d| d.1)),
        ];
        for (k, v) in values {
            let h = self.hist.get_mut(k).unwrap();
            if h.len() == HIST_LEN {
                h.pop_front();
            }
            h.push_back(v);
        }
        self.cores.resize_with(hw.cpu_cores.len(), || VecDeque::with_capacity(HIST_LEN));
        for (h, &v) in self.cores.iter_mut().zip(&hw.cpu_cores) {
            if h.len() == HIST_LEN {
                h.pop_front();
            }
            h.push_back(Some(v));
        }
    }
}
