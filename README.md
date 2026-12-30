# Mouse Jiggler (Windows)

A lightweight (~214 KB), zero-dependency native Windows desktop app built in Rust that prevents your PC from going idle or sleeping when you step away. Double-click to run — no console window, no Python, no extra runtimes required.

---

## Features

- **Native desktop UI + System Tray** — clean Windows interface with live status badge, countdown progress bar, jiggle counter, and scrollable activity log.
- **Smart idle detection** — only activates after real mouse/keyboard inactivity (default: `120` seconds / 2 minutes).
- **Smooth curved movement** — glides along a gentle Bezier arc with ease-in-out timing inside multi-monitor virtual screen bounds, then returns to the exact starting cursor position.
- **4 Modes:**
  - **Jiggle (smooth curve)** — moves smoothly out and back at randomized intervals.
  - **Micro nudge (1–3 px)** — tiny, barely noticeable movement.
  - **Keep awake only** — prevents screen/system sleep via `SetThreadExecutionState` with zero cursor movement.
  - **Both (jiggle + keep awake)** — combines keep-awake and idle jiggling.
- **Optional left-click after return** — off by default; when enabled, performs a standard left-click after returning to the starting position.
- **User-interrupt safety** — skips if a mouse button is held down, and immediately aborts + resets the idle timer if you move the mouse or type.
- **Auto-saved settings** — automatically remembered across restarts in `%APPDATA%\mouse-jiggler\settings.ini`.

---

## Quick Start (How to Run)

### Option 1: Download the prebuilt `.exe` (Easiest)
No Rust or setup needed — just download and run:

- **[Download `mouse-jiggler.exe` (Latest Release)](https://github.com/goyalnish26/mouse-jiggler/releases/latest/download/mouse-jiggler.exe)** — `v1` · ~214 KB · Windows 10/11
- Browse all releases: https://github.com/goyalnish26/mouse-jiggler/releases

1. Save `mouse-jiggler.exe` anywhere convenient (e.g., `Desktop` or `Documents`).
2. Double-click `mouse-jiggler.exe`.
   - *Note:* If Windows SmartScreen pops up (because the binary isn't code-signed), click **More info** → **Run anyway**.
3. Pick your settings and click **Start**.

### Option 2: Build from source
Requires **Windows 10/11** and the **Rust toolchain** (with MSVC Build Tools — the Rust installer guides you if missing).

```powershell
# 1. Install Rust (skip if already installed)
winget install --id Rustlang.Rustup

# 2. Clone the repository
git clone https://github.com/goyalnish26/mouse-jiggler.git
cd mouse-jiggler

# 3. Build the release binary
cargo build --release

# 4. Run the app
.\target\release\mouse-jiggler.exe
```

The standalone executable is generated at `target\release\mouse-jiggler.exe`.

---

## How to Use

1. **Choose a Mode** from the dropdown (default: `Jiggle (smooth curve)`).
2. **Adjust Settings** if needed:

   | Setting | Default | Description |
   |---|---|---|
   | **Mode** | `Jiggle (smooth curve)` | Choose full curved movement, `1–3 px` micro nudge, keep-awake only, or both. |
   | **Idle delay (seconds)** | `120` | How long you must be inactive before the app starts moving the mouse. |
   | **Interval min / max (s)** | `20` to `45` | Random wait range between jiggles while you remain idle. |
   | **Max distance (px)** | `80` | Maximum movement radius from the starting cursor position (`1–500` px). |
   | **Hide to system tray when minimized** | On | Minimizing the window hides it to the system tray instead of the taskbar. |
   | **Left-click after return** | Off | Sends a single left-click after returning to the start position. **Keep the cursor on an empty area (e.g., desktop) when enabled.** |

3. **Click `Test Jiggle`** to verify movement immediately without waiting for the idle timer.
4. **Click `Start`** to begin monitoring idle time (click **Stop** anytime to pause).
5. **Click `Hide to Tray`** to tuck the app into the Windows system tray while it keeps running in the background.

### System Tray Icon
The circular icon in the system tray changes color based on the current state:

| Color | Status |
|---|---|
| Gray | **Stopped** |
| Blue | **Waiting for idle** / **Keep Awake** |
| Green | **Active** (jiggling) |

- **Left-click / double-click** the tray icon to reopen the window.
- **Right-click** the tray icon for quick actions: `Open Mouse Jiggler`, `Start` / `Stop`, `Test Jiggle`, `Exit`.

---

## Notes & Safety

- Uses only standard, documented Win32 APIs (`SendInput`, `GetLastInputInfo`, `GetCursorPos`, `GetAsyncKeyState`, `GetSystemMetrics`, `SetThreadExecutionState`, `Shell_NotifyIconW`).
- Does **not** include anti-detection or stealth features aimed at bypassing activity-tracking or monitoring software.
- Sleep settings (`SetThreadExecutionState`) are automatically restored when you click **Stop** or exit the app.
- To **completely quit** when hidden in the tray, right-click the tray icon and click **Exit**.

---

## Troubleshooting

- **Nothing happens after clicking `Start`:** Wait until the idle countdown finishes (default is 2 minutes without touching mouse/keyboard). Use **Test Jiggle** to test immediately.
- **The app keeps resetting while idle:** Moving the mouse or pressing any key resets the idle timer by design.
- **Windows blocks the `.exe` on first launch:** Click **More info** → **Run anyway** (expected for unsigned personal builds), or build from source yourself.
- **Build fails with missing linker (`link.exe`):** Install Visual Studio Build Tools with the **Desktop development with C++** workload, then re-run `cargo build --release`.
- **Where are my settings stored?** `%APPDATA%\mouse-jiggler\settings.ini` (delete this file to reset defaults).

---

## Project Structure

```text
├── Cargo.toml       # Package metadata & release optimization profile
├── Cargo.lock       # Locked build metadata (zero external crates)
├── build.rs         # Embeds Windows manifest for visual styles & DPI
├── app.manifest     # Common Controls v6 + PerMonitorV2 DPI awareness
└── src/
    ├── main.rs      # Native Win32 GUI, custom icons, system tray, worker thread
    └── platform.rs  # Win32 input, idle detection, virtual screen & keep-awake helpers
```
