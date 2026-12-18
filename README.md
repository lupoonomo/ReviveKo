# ReviveKo

A lightweight, skinned desktop media player built with **Tauri v2** (low RAM usage, native Windows WebView2, and update-ready).

## One-Tap Download

- **[Download ReviveKo Installer (Windows x64 — Recommended)](https://github.com/lupoonomo/ReviveKo/releases/latest/download/ReviveKo_0.1.0_x64-setup.exe)**
- **[Download Portable ReviveKo.exe (No install required)](https://github.com/lupoonomo/ReviveKo/releases/latest/download/ReviveKo.exe)**

> **Note:** On Windows, you may see a SmartScreen prompt ("Windows protected your PC") for unsigned executables. Click **More info** -> **Run anyway** to launch.

## Development

```bash
npm install
npm run dev
```

## Build

```bash
# Build portable executable
npx tauri build --no-bundle

# Build Windows installer (requires NSIS at %LOCALAPPDATA%\tauri\NSIS\makensis.exe)
"$env:LOCALAPPDATA\tauri\NSIS\makensis.exe" installer.nsi
```
