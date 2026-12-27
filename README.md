# turzx-ai-monitor

A replacement dashboard for the **TURZX 8.8" USB bar LCD** (1920×480) on Windows.
It shows how much of your AI plans is left — **Claude, Codex and Antigravity** — next to
CPU / GPU / RAM / VRAM load, temperatures and power, fans, network, a clock, a calendar with
public holidays, and the weather with air quality.

[한국어 README](README.ko.md)

![Dashboard](docs/images/dashboard-en.png)

| Korean | Japanese |
|---|---|
| ![Korean](docs/images/dashboard-ko.png) | ![Japanese](docs/images/dashboard-ja.png) |

When Windows shuts down, the panel switches to a standby screen and keeps it until the next start:

![Standby](docs/images/standby.png)

## Features

- **AI plan usage**: what is left of the 5-hour and weekly limits, with the time until each resets,
  and the plan name (Pro, Max 5x, ...). Refreshes right after a reset.
- **Gemini API spend** this month under Antigravity (optional, from a Google Cloud budget; see
  [Gemini API spend](#gemini-api-spend-optional)).
- **Hardware**: CPU (with per-core graphs), memory, GPU and VRAM usage with history graphs,
  temperatures, CPU package and GPU board power, two board fans and the GPU fan, network up/down,
  total disk read/write speed, and the temperature of two disks.
- **Clock and calendar** (12/24-hour) with the public holidays of your country.
- **Weather** for your city: now, tomorrow, sunrise/sunset, PM2.5/PM10 with Korean or US AQI grades.
- **16 languages**: English, 한국어, 日本語, 简体中文, 繁體中文, Español, Français, Deutsch,
  Italiano, Português, Русский, Polski, Türkçe, Nederlands, Tiếng Việt, Bahasa Indonesia.
- **Smooth and light**: a steady 12 fps for the animations, also under full CPU load; ~70 MB and a
  few percent of one core.
- **Robust**: reconnects within a second when the USB cable is knocked, restarts itself if a
  driver crashes it.
- **Black panel** while the PC is locked, the monitors are off or the screen saver runs.
- **While the PC is off** the panel plays a video by itself from its TF card: today's calendar
  with upcoming and current movies (from [TMDB](https://www.themoviedb.org), free API key), or
  your own clips with their details. The dashboard makes it every day and uploads it in the
  background; at shutdown it starts it (the panel must keep getting power).
- **Your own start-up picture**: put pictures in a folder and the panel shows one of them, picked
  at random, when it powers on instead of the TURZX logo (see `[boot]` below).
- **Mounted upside down?** `rotation = 180` turns the picture around.
- **Panel alerts** — Windows notifications for disconnects lasting 5 seconds, repeated drops (3 or more in an hour), prolonged outages and slow USB connections. Isolated brief drops stay silent.

## Requirements

- Windows 10 or 11 (x64)
- TURZX 8.8" USB LCD (USB `1CBE:0088`, 480×1920). Close the vendor app first; only one program
  can drive the panel.
- Optional:
  - an NVIDIA GPU for GPU/VRAM readings
  - [PawnIO](https://pawnio.eu) (also installed by FanControl) for CPU/RAM temperatures, CPU power
    and board fans. Board fan channels are currently set up for Nuvoton Super I/O chips.
  - Claude Code, Codex or Antigravity signed in on this PC for the AI usage

## Install

1. Download `turzx-dashboard.exe` from [Releases](../../releases) (or build it, below).
2. Double-click it and answer **Yes** to install. It copies itself to
   `%LOCALAPPDATA%\Programs\TurzxDashboard`, adds Start menu shortcuts and an entry in
   *Settings → Apps*, starts with Windows and starts now.
   - With PawnIO installed, autostart is a scheduled task with administrator rights (one UAC
     prompt during install, none at logon) so all sensors work. The task also checks every
     5 minutes and starts the dashboard again if something ended it.
   - Without PawnIO it uses the normal startup list (no prompt).

From a terminal:

```
turzx-dashboard install [--no-autostart]
turzx-dashboard uninstall [--purge]     # --purge also removes settings, logs and caches
turzx-dashboard autostart on|off
turzx-dashboard settings                # open the settings window
turzx-dashboard install --quiet         # update without message boxes (no UAC once the task exists)
turzx-dashboard run                     # run without installing
```

Uninstall from *Settings → Apps → TURZX AI Monitor* or with `turzx-dashboard uninstall`.

## Settings

Panel connection notifications are on by default. Toggle **Panel connection notifications** in Settings, or set `[notify]` → `panel = false` in config.toml. `diag notify` shows sample notifications without accessing the panel.

Start menu → *TURZX AI Monitor settings* opens a small window for the common settings. Everything
else is in `%APPDATA%\TurzxDashboard\config.toml` (*Edit file…* in that window). Save either and
the dashboard restarts with the new settings.

```toml
language = "auto"        # auto = Windows display language; en, ko, ja, zh-CN, zh-TW, es, fr, de, it, pt, ru, pl, tr, nl, vi, id
clock = "12h"            # or "24h"
temperature = "C"        # or "F"
rotation = 0             # 180 when the panel is mounted upside down

[location]
city = "Seoul"           # looked up by name; or set latitude / longitude
# latitude = 37.5665
# longitude = 126.978

[holidays]
country = "auto"         # ISO code ("US", "JP", "DE", ...), auto = Windows region, or "none"

[air_quality]
scale = "auto"           # "kr" (Korean grades), "us" (US AQI); auto = kr in Korea

[ai]
claude = true
codex = true
antigravity = true

[plan_labels]            # names shown next to the AI names, by the value the service reports
# codex.pro = "Pro 200"
# claude.default_claude_max_5x = "Max 5x"

[offline]                # the video while the PC is off (needs a TF card in the panel)
tmdb_key = ""            # TMDB API key for the movies (also in the settings window)
videos = ""              # clip folder: <name>.mp4 + <name>.json (title, release, now_playing, rating,
                         # overview); empty = %LOCALAPPDATA%\TurzxDashboard\videos; clips win over movie stills
fetch = ""               # a command run before the video is made, e.g. one that fills the clip folder

[boot]                   # the panel's start-up picture (only here, not in the settings window)
images = ""              # folder of .jpg/.png, scaled to cover 1920x480; empty = %LOCALAPPDATA%\TurzxDashboard\boot.
                         # Each time the panel connects (about 3 s) a random one, not the last one, is uploaded
                         # to the panel's flash; it shows when the panel next powers on. No pictures = the panel's
                         # own logo is left alone (to get it back, also delete /usr/data/boot.jpg: `diag sd-rm`)

[api_cost]               # Gemini API spend this month (see "Gemini API spend" below); empty = off
subscription = ""        # "projects/<project id>/subscriptions/<subscription>"
key_file = ""            # service account key (JSON); empty = gcp-key.json next to config.toml

[fans]
labels = []              # e.g. ["Radiator", "Pump", "GPU"]

[disks]
show = []                # disk temperatures: up to two drive letters, e.g. ["C", "D"]; empty = first two internal drives
labels = []              # names for them; empty = the drive model ("990 PRO")
```

## How the AI usage is read

The dashboard reads the login each tool already stores on your PC and asks the same usage
endpoints those tools and [CodexBar](https://github.com/steipete/CodexBar) use. Nothing is sent
anywhere else, and credentials are only read, never written.

- **Claude**: the `/usage` screen of Claude Code, every 5 minutes (the numbers Claude Code itself
  shows; the OAuth usage endpoint was seen answering with hours-old numbers).
- **Codex**: ChatGPT's usage endpoint with the Codex CLI login, every 5 minutes.
- **Antigravity**: Google's Cloud Code quota endpoint with the Antigravity login, every 5 minutes.

These endpoints are not public APIs and may change or stop working. Turn off any of them under `[ai]`.

## Gemini API spend (optional)

An API key cannot be asked what it cost, so the spend comes from a Google Cloud **budget**: the
budget publishes its accrued cost for the month to a Pub/Sub topic several times a day (also when
nothing was spent), and the dashboard reads those messages every 30 minutes and shows
"Gemini API ₩1,234" under Antigravity. The amount is Google's estimate in your billing account's
currency and can lag by a few hours; the first message can take a few hours to arrive.

In the [Google Cloud console](https://console.cloud.google.com), for the project your Gemini API
key belongs to (AI Studio keys live in a `gen-lang-client-…` project):

1. **Billing → Budgets & alerts → Create budget**: *Alerts only* (a spend cap would pause the API),
   scope it to that project, any amount (it only sets the e-mail alert thresholds). Under
   *Actions*, tick **Connect a Pub/Sub topic to this budget** and create a topic in the project.
2. **Pub/Sub → Subscriptions → Create subscription** on that topic: delivery *Pull*, expiration
   *Never expire* (so it survives the PC being off for a month).
3. **IAM & Admin → Service accounts → Create service account** without any project role. Then on
   the subscription: *Permissions → Add principal* → the service account's e-mail, role
   **Pub/Sub Subscriber**. This key can read that subscription and nothing else.
4. On the service account: **Keys → Add key → Create new key → JSON**. Save the file as
   `%APPDATA%\TurzxDashboard\gcp-key.json` and keep it private.
5. In `config.toml`:

   ```toml
   [api_cost]
   subscription = "projects/<project id>/subscriptions/<subscription>"
   ```

`turzx-dashboard diag api-cost` checks the setup (it takes the waiting messages, as the dashboard
does). The line is drawn only while Antigravity is shown under `[ai]`. Once a new month starts it
reads 0 until the first report of that month.

## Data and services

- Weather and air quality: [Open-Meteo](https://open-meteo.com) (no key; city lookup by its geocoding API), with [MET Norway](https://api.met.no) as the backup forecast source.
  Air quality is the CAMS model, not station measurements.
- Holidays: built-in table for Korea, [Nager.Date](https://date.nager.at) for other countries.
- Movies: [TMDB](https://www.themoviedb.org) (free API key for non-commercial use, cached for a
  week). This product uses the TMDB API but is not endorsed or certified by TMDB.
- Gemini API spend (optional): Google Cloud Billing budget notifications through
  [Pub/Sub](https://cloud.google.com/pubsub), with your own service account.
- Logs: `%LOCALAPPDATA%\TurzxDashboard\dashboard.log`.

## Build

Requires Rust (stable) on Windows.

```
cd rust
cargo build --release
```

`turzx-dashboard diag <command>` renders previews and runs checks without the panel:
`layout`, `standby`, `sensors`, `weather`, `profile`, `jpeg-check`, `fps-test`, `test-pattern`.
`TURZX_LANGUAGE=ja` overrides the language for a preview.

How the panel is driven (USB protocol, JPEG frames, partial re-encoding): [docs/protocol.md](docs/protocol.md).

## License

MIT, see [LICENSE](LICENSE). Bundled fonts and PawnIO modules keep their own licenses:
[THIRD_PARTY_NOTICES.md](THIRD_PARTY_NOTICES.md). Not affiliated with TURZX, Anthropic, OpenAI or Google.
