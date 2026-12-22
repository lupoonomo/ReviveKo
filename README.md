# ReviveKo

A lightweight, skinned desktop media player built with **Tauri v2** (low RAM usage, native Windows WebView2, and update-ready).

![ReviveKo Preview](assets/preview.jpg)

## Download

- **[Latest Release (Installer & Portable .exe)](https://github.com/lupoonomo/ReviveKo/releases/latest)**

> **Note:** On Windows, you may see a SmartScreen prompt ("Windows protected your PC") for unsigned executables. Click **More info** -> **Run anyway** to launch.

## Patch Notes

### v0.2.0

#### Major Changes
- **10-Band Machined Hardware EQ Deck (`#mp9EqDeck`):** Replaced the legacy EQ sliders inside the slide-out left wing with a tactile 10-band graphic equalizer featuring center-origin bi-directional plasma fills, machined fader caps, `EQ` power/bypass toggle, `0dB` flat reset, presets (`FLAT`, `ROCK`, `BASS+`, `CLUB`, `VOCAL`, `ELECTRO`, `CUSTOM`), and an auto-reverting LCD readout (`PRE -2.8 dB` / `EQ BYPASS`). Wired directly into 10 Web Audio `BiquadFilterNode` peaking filters with smooth `setTargetAtTime` transitions, `-2.8 dB` preamp, soft-knee limiter, and `localStorage` persistence.
- **Hz-Accurate Multi-Band `AudioReactiveEngine`:** Upgraded Web Audio analysis to `fftSize = 2048` (`smoothingTimeConstant = 0.65`) with real frequency mapping (`sampleRate / fftSize`) across 6 bands (Sub-Bass `20–60 Hz`, Bass/Kick `60–160 Hz`, Low-Mids `160–500 Hz`, High-Mids/Vocals `500 Hz–2.5 kHz`, Presence/Snare `2.5–6 kHz`, Treble/Hi-Hats `6–16 kHz`), Spectral Centroid color-temperature tracking, Adaptive Auto-Gain (AGC), asymmetric attack/release smoothing, and 40-frame rolling spectral flux onset detectors (`kickImpulse`, `snareImpulse`) shared across all visualizers.
- **Curved-Glass Visor Optics & Xbox Plasma Visualizer:** Wrapped the visualizer canvas in `.mp9-visor-stage` and `.mp9-visor-glass` for recessed visor depth, subtle 1px CRT scanlines, and lens glare. Added `createXboxPlasmaVisualizer` for the Xbox / Acid Head themes with sub-bass aura & rim glow, kick shockwave rings + feedback zoom punch, low-mid swirling plasma lobes, vocal-driven waveform plasma ribbon, snare radial flares, treble bio-electric perimeter arcs & bio-spores, and smooth idle breathing when paused.
- **Zero-Copy Persistent Playlist:** Opening or dropping audio files in Tauri now saves lightweight filesystem path references in `localStorage` and streams directly from disk via Tauri's `assetProtocol` (`convertFileSrc`) and native `pick_audio_files` dialog—preserving your playlist across restarts without duplicating audio data or bloating storage.

#### Minor Changes
- **Skin-Synced EQ Accents:** Reused `--mp9-accent`, `--mp9-accent-bright`, `--mp9-accent-dark`, `--mp9-accent-glow`, and `--mp9-lcd-bg` tokens so EQ fills, cap gel slits, power LED, and LCD automatically match `Cyber Core`, `Acid Head`, `Sector 07`, and `Xbox Y2K`.
- **Plasma Brightness & Whiteout Fix:** Tuned feedback buffer decay (`0.72`) and green-dominant color stops so the Xbox plasma core stays vivid emerald/acid-lime without washing out to flat white.
- **EQ Ergonomics:** Added double-click to snap any EQ band to `0 dB`, gentle magnetic snap near `0 dB`, and mouse-wheel fine control (`Shift` for `0.5 dB` steps).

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

## Contributing

See [CONTRIBUTING.md](CONTRIBUTING.md) for guidelines on reporting bugs and submitting pull requests.

## License

Licensed under the [MIT License](LICENSE).

## Disclaimer

ReviveKo is an independent, non-commercial project and is not affiliated with, endorsed by, or sponsored by Microsoft (Xbox) or Spotify. All trademarks belong to their respective owners.
