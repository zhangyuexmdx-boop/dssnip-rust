# DSSnip

One-shot screen snip for Windows, written in Rust: run it, drag a region, get the image on the clipboard and saved as PNG, and the process exits. No resident process, no keyboard hook, no tray, no autostart.

~193 KB executable, no runtime dependencies, ~130 ms from launch to a usable overlay.

## How it works

- `DSSnip.exe` opens a fullscreen topmost overlay over the whole virtual screen (physical pixels, per-monitor DPI aware v2).
- The screen is captured once with `BitBlt` (`SRCCOPY | CAPTUREBLT`) straight into a 32-bit top-down DIB; a pre-dimmed copy (62% brightness) is computed once.
- A persistent back buffer holds the composed frame (dimmed screen + current selection + badge). Mouse moves only mark dirty rectangles; each `WM_PAINT` recomposes that region in the back buffer and presents it with a single `BitBlt`, so dragging shows no intermediate states (no flicker) and never repaints the whole screen.
- Drag with the left button to select; release to finish. `Esc` or right click cancels.
- On release the crop is copied to the clipboard as `CF_DIB` and `PNG`, and written to `Pictures\Screenshots\Screenshot-YYYYMMDD-HHmmss.png`.
- A single-instance mutex prevents two overlays.

## Build

```powershell
cargo build --release
```

Only dependency: [`png`](https://crates.io/crates/png). All Win32 bindings are hand-written FFI in `src/main.rs`.

## Test

```powershell
cargo test --release        # geometry, clamping, lParam unpacking, PNG roundtrip
powershell -Sta -NoProfile -ExecutionPolicy Bypass -File test.ps1   # end-to-end smoke test
```

The E2E test launches the overlay, posts a synthetic drag, and checks that a PNG lands on disk, that the clipboard `PNG` payload matches the saved file byte for byte, and that `Esc` cancels without writing a file.

## Measured on Windows 11 (2560x1440)

| Metric | Value |
| --- | --- |
| Executable | 198,144 bytes |
| Launch to overlay window | 163-208 ms typical |
| Peak working set while overlay is open | 65.2 MB (three fullscreen 32-bit bitmaps) |
| CPU per snip (to overlay / full run) | 125 ms / 203 ms |
| Idle cost | none: the process only exists during a snip |

The table is also the cost model: a snip is a fraction of a second. The overlay is usable
163-208 ms after launch, the whole run costs 203 ms of CPU (125 ms of it before the overlay
appears), and the 65.2 MB peak working set is three fullscreen 32-bit bitmaps that disappear when
the process exits. Between snips the cost is exactly zero - no tray icon, no hook, no idle
process - and all of it is delivered by a 198,144-byte executable with no runtime dependencies.

## Usage without a hotkey

Windows shortcut hotkeys only support Ctrl/Alt/Shift combinations, so there is no global `Win+A` without a resident hook. A Start Menu shortcut with a hotkey (handled by Explorer, no background process) is a good middle ground.
