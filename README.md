# Plinth

**Editorial Hi-Fi local music player, DSP workstation, and LAN-synced audio archive for Windows and Android.**

Built with **Tauri v2**, a pure-Rust audio/database/sync workspace, and a **React + TypeScript** frontend styled around physical hi-fi hardware aesthetics (**Warm Paper** light mode and **Warm Espresso** dark mode with subtle album-sleeve color tinting).

**Download:** grab the Windows installer (`.exe` or `.msi`) from the [latest release](https://github.com/yash-aeron/plinth/releases/latest).

---

## Screenshots

> Captured from the browser-preview build, which uses the bundled mock catalog (not a real library or real listening data).

| Now Playing — Warm Paper | Now Playing — Warm Espresso |
|---|---|
| ![Now Playing in Warm Paper](docs/screenshots/01-now-playing-paper.png) | ![Now Playing in Warm Espresso](docs/screenshots/02-now-playing-espresso.png) |

| Equalizer & Signal Rack | Library |
|---|---|
| ![10-band equalizer and signal rack](docs/screenshots/03-equalizer-rack.png) | ![Library browser](docs/screenshots/04-library.png) |

| Listening Report | LAN Sync |
|---|---|
| ![Private listening statistics](docs/screenshots/05-stats.png) | ![LAN sync pairing](docs/screenshots/06-lan-sync.png) |

---

## Key Capabilities

### Audio Engine & DSP (`audio-core`)
- **Pure-Rust Decoding (`symphonia`):** Native playback for `FLAC`, `WAV`, `ALAC`, `MP3`, `AAC`/`M4A`, `OGG`, `Opus`, and `AIFF`.
- **Low-Latency Output (`cpal` + lock-free `ringbuf`):** Dedicated decoder thread feeding real-time audio callbacks with preloaded **gapless transitions** and configurable **equal-power crossfade**.
- **Real-Time Signal Rack:**
  - **10-band stereo biquad Equalizer** (`31 Hz` – `16 kHz`) with preamp and persistent custom presets.
  - **ReplayGain** normalization (`Track`, `Album`, `Off`).
  - **Speed & Pitch Control** supporting both **Tape Varispeed** (`0.5×–2.0×`) and **Independent** WSOLA time-stretching + pitch shifting (`-12` to `+12` semitones).
  - **A-B Loop Repeat**, **Sleep Timer** (countdown or end of track), **waveform peak caching**, and real-time stereo **RMS / Peak VU telemetry**.
- **OS Media Integration:** Windows SMTC (`souvlaki`) and Android `ForegroundService` + `MediaSession` (`PlinthMediaService.kt`).

### Library, Tagging & Local Ingestion (`library-db`)
- **SQLite + FTS5 Indexing (`rusqlite`):** Parallel folder scanning (`walkdir` + `rayon`) with instant prefix/substring full-text search and views for Tracks, Albums, Artists, Directory Folders, and Playlists.
- **Smart Playlists:** Declarative rule builder compiling parameterized SQL filters (codec, lossless, sample rate, bitrate, genre, artist, year, days since added, completed plays).
- **Zero-Friction Import:** Single/multi-file picker, system Music folder quick scan, drag-and-drop anywhere on the window, plus an auto-seeded demo study (`Warm Plinth Study`) with synced `.lrc` lyrics.
- **Online Tag & Cover Enrichment:** Filename cleanup + automatic or interactive lookup against **iTunes Search API** and **MusicBrainz / Cover Art Archive**, embedding tags and front cover art directly to audio files via `lofty`.

### Private Local Analytics (`library-db::stats`)
- **100% Offline Listening Ledger:** Tracks completed vs. skipped plays, total hours, and listening streaks locally in SQLite.
- **Editorial Report Dashboard:** Filterable across `Today`, `7 Days`, `30 Days`, `Year`, and `All Time` with an activity heatmap, 24-hour listening clock, library format/resolution health breakdown, and Monthly/Yearly recap cards.

### Zero-Cloud LAN Sync (`lan-sync`)
- **mDNS Discovery + Embedded Axum Server:** Zero-config discovery over local Wi-Fi (`_plinth._tcp.local.`) with QR/PIN pairing.
- **Conflict-Free Merge:** Last-write-wins playlist merge (`updatedAtUnix`) paired with idempotent set-union play-session syncing.
- **Offline Mirror & Byte-Range Streaming:** Resumable HTTP file downloads (`.part` resume via `Range`) and direct HTTP `206 Partial Content` streaming over LAN via a seekable `MediaSource`.

---

## Workspace Architecture

```text
plinth/
├── crates/
│   ├── audio-core/        # symphonia decoding, cpal ring-buffer engine, biquad EQ, WSOLA DSP
│   ├── library-db/        # SQLite + FTS5 schema, lofty scanner/tagger, LRC lyrics, stats, online lookup
│   └── lan-sync/          # mdns-sd discovery, axum HTTP/WS server, PIN/QR pairing, byte-range streaming
├── src/                   # React 19 + TypeScript UI (Now Playing Deck, Library, Stats, LAN Sync)
└── src-tauri/             # Tauri v2 desktop + Android shell, IPC commands, SMTC & Kotlin MediaService
```

---

## Prerequisites & Setup (Fresh Clone)

### Common Requirements
- [Rust toolchain](https://rustup.rs/) (`stable`, edition 2021)
- [Node.js](https://nodejs.org/) (v20+ recommended) & `npm`

### Windows Desktop
Install Tauri v2 Windows prerequisites (Visual Studio C++ Build Tools + WebView2), then:

```powershell
git clone https://github.com/yash-aeron/plinth.git
cd plinth
npm install
npx tauri dev
```

To build the release executable (`plinth.exe`) and Windows `.exe` / `.msi` installers:

```powershell
npx tauri build
```

### Android (SDK / NDK)
Ensure Android SDK Platform 35–37, NDK r27 (`NDK_HOME`), Java 17 (`JAVA_HOME`), and Rust Android targets (`rustup target add aarch64-linux-android x86_64-linux-android`) are installed:

```powershell
npm install
npx tauri android dev
```

> **Windows Note:** `src-tauri/build.rs` links NDK `libc++_static.a` and `libc++abi.a` directly for Android `cdylib` builds (`oboe-sys`). On Windows hosts without Developer Mode symlink privileges, compile `libplinth_lib.so` with `cargo build -p plinth --lib --target x86_64-linux-android --features tauri/custom-protocol`, copy it to `src-tauri/gen/android/app/src/main/jniLibs/x86_64/libplinth_lib.so`, and run `gradlew.bat assembleX86_64Debug -x rustBuildX86_64Debug`.

---

## Keyboard Shortcuts (Desktop)

| Key | Action |
|---|---|
| `Space` | Play / Pause |
| `←` / `→` | Seek `-5s` / `+5s` |
| `Shift + ←` / `Shift + →` | Previous / Next Track |
| `↑` / `↓` | Output Gain `+1.5 dB` / `-1.5 dB` |
| `T` | Toggle `Warm Paper` / `Warm Espresso` theme |
| `M` | Toggle Mute |

---

## Verification

Run frontend typechecking/bundling and the full Rust test suite across `audio-core`, `library-db`, and `lan-sync`:

```powershell
npm run build
cargo check --workspace
cargo test --workspace
```

---

## Security & Privacy

Plinth operates offline by default with zero telemetry or cloud accounts. Online tag lookups are user-initiated (or toggleable during import via `Auto-Tag`) and restrict cover downloads to HTTPS artwork CDNs (`mzstatic.com`, `coverartarchive.org`, `archive.org`). See [SECURITY.md](SECURITY.md) for LAN Sync hardening details and private vulnerability reporting.

## License

Licensed under the [MIT License](LICENSE).
