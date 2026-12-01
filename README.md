# Cross Remote

**Apple Universal Control–style seamless mouse/keyboard sharing + Jump Desktop–style remote desktop** between **macOS** and **Windows**, built with Rust and Tauri v2.

## Key Features

1. **Zero-Friction Connection**
   - Multi-interface auto-discovery across **USB-C / Thunderbolt Direct (`169.254.x.x` / `bridge0`)**, **Wired Ethernet**, **Wi-Fi**, and **VPN / Tailscale**.
   - One-time **6-digit Security PIN (SAS)** pairing over **X25519 + ChaCha20-Poly1305 End-to-End Encryption (E2EE)**. Once trusted, future connections happen automatically with zero clicks.
2. **Wired + Wireless with Smart Priority**
   - Automatically ranks and routes traffic over **USB / Thunderbolt Direct > Wired Ethernet > Wi-Fi > VPN > Cloud Relay**.
   - Plug in a cable for sub-millisecond latency; unplug and seamlessly fall back to Wi-Fi.
3. **Apple Universal Control–Style Seamless KM Sharing**
   - Visual **Display Layout Editor** to position your Mac and Windows monitors Left, Right, Above, or Below each other with edge-offset tuning.
   - Smooth edge resistance delay & corner dead-zone protection (so window close buttons aren't accidentally crossed).
   - **Smart Mac ↔ Windows Key Mapping**: automatically translates `⌘ Command` ↔ `Ctrl` across OSes (`⌘C`/`⌘V` on Mac triggers `Ctrl+C`/`Ctrl+V` on Windows).
   - Emergency cursor return shortcut: `⌘ + ⌥ + Esc` (macOS) or `Ctrl + Alt + Esc` (Windows).
4. **Jump Desktop–Style Remote Desktop**
   - Low-latency encrypted screen streaming with dirty-frame skipping, adaptive resizing (720p / 1080p / QHD / Native), configurable FPS (15 / 30 / 60), and quality presets.
   - Multi-monitor switching, Fit / 1:1 scaling, Fullscreen mode, live FPS / RTT HUD, and one-click special keys (`Ctrl+Alt+Del`, `Alt+Tab`, `Win/⌘`, `Esc`).
   - **Anywhere Access**: Connect directly via IP / Tailscale or via the included **Zero-Knowledge E2EE Relay Server** (`cross-remote-relay`) using a Room Code (`CR-XXXX-XXXX`).
5. **Universal Clipboard & File Transfer**
   - Automatic bidirectional text & screenshot (PNG) clipboard sync with SHA-256 loop protection.
   - Direct LAN/USB-speed file transfer with live progress bars and SHA-256 integrity verification.

---

## Architecture

- `crates/cross-remote-core`: Binary protocol, X25519 + ChaCha20-Poly1305 E2EE transport, multi-interface discovery, wired-first smart connector, display topology & edge switcher, smart keymap, relay client, persistent config.
- `crates/cross-remote-native`:
  - **macOS**: Native CoreGraphics `CGEventTap` input capture/suppression, `CGEvent` injection, multi-display bounds, CoreGraphics/`screencapture` screen capture, Accessibility & Screen Recording permission diagnostics.
  - **Windows**: Native Win32 `WH_MOUSE_LL` / `WH_KEYBOARD_LL` hooks, `SendInput`, `EnumDisplayMonitors`, GDI `BitBlt` screen capture.
  - Cross-platform clipboard bridge (`arboard`) and adaptive JPEG frame encoder.
- `crates/cross-remote-relay`: Standalone zero-knowledge E2EE relay server for remote access behind NAT/firewalls.
- `src-tauri`: Tauri v2 native desktop host, background session engine, and menu bar / system tray integration.
- `src`: React + TypeScript + Tailwind v4 Apple-inspired desktop interface.

---

## Quick Start

### Prerequisites
- **Node.js 20+** and **npm**
- **Rust (stable)** via [rustup](https://rustup.rs)
- **macOS**: Xcode Command Line Tools (`xcode-select --install`)
- **Windows**: Visual Studio Build Tools (C++ workload) & WebView2 (pre-installed on Windows 10/11)

### Run in Development Mode
```bash
npm install
npm run tauri dev
```

### Build Native Installer (macOS `.dmg` / `.app` or Windows `.msi` / `.exe`)
```bash
npm run tauri build
```

> **Building for Windows from macOS:** Push this repository to GitHub — `.github/workflows/build-release.yml` automatically builds signed/unsigned installers for **macOS (Apple Silicon & Intel)** and **Windows (x64)** plus the `cross-remote-relay` binary.

### Run the Optional E2EE Relay Server (for Remote Access Outside Home)
On any VPS or cloud machine with a public IP:
```bash
CROSS_REMOTE_RELAY_BIND=0.0.0.0:24802 cargo run --release -p cross-remote-relay
```
Then on your home desktop, open **Cross Remote → Devices → Host on Relay**, and from your laptop anywhere in the world enter the relay server address and Room Code (`CR-XXXX-XXXX`) to connect with full End-to-End Encryption.

---

## Tips for Wired USB-C / Direct Ethernet Connection

- **USB-C / Thunderbolt Cable (Mac ↔ Windows USB4 / Thunderbolt)** or **Direct Ethernet Cable**: Both macOS and Windows automatically assign Link-Local IPv4 addresses (`169.254.x.x`). Cross Remote broadcasts discovery beacons on every interface (including `bridge0` and Link-Local subnets), detects the wired link automatically, and prioritizes it over Wi-Fi for `< 1 ms` latency.
- **macOS Permissions**: On first launch on macOS, open **Settings → System Permissions** inside Cross Remote and click **Open Settings** to grant **Accessibility** (for mouse/keyboard control) and **Screen Recording** (for streaming the Mac's screen).
