# Contributing to ReviveKo

Thanks for checking out ReviveKo! Contributions, bug reports, and ideas are welcome.

## Reporting Bugs
- Check existing issues first to avoid duplicates.
- Open a **Bug Report** issue and include:
  - What happened vs. what you expected
  - Steps to reproduce
  - Your ReviveKo version and theme (e.g., Cyber Core, Acid Head, Sector 07, Xbox, Classic 9)
  - Screenshots if it's a visual issue

## Local Development
Prerequisites: **Node.js**, **Rust**, and Windows **WebView2** runtime.

```bash
npm install
npm run dev
```

To verify the Rust backend compiles:
```bash
cargo check --manifest-path src-tauri/Cargo.toml
```

## Submitting a Pull Request
1. Fork the repository and create a new branch from `master`.
2. Keep changes focused and test across the affected themes.
3. Do **not** commit private keys, tokens, or build artifacts (`src-tauri/target/`).
4. Open a Pull Request with a short description of what you changed and why.
