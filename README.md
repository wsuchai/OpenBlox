# OpenBlox

Personal Windows app that stores several Roblox accounts (by cookie, encrypted with DPAPI) and launches them into a game in one click, with a queue and delay. Rust + Tauri 2, TanStack Start (SPA) + shadcn/ui. Runs entirely on your machine; cookies are only ever sent to `*.roblox.com`.

- Spec and milestones: [docs/PLAN.md](docs/PLAN.md)
- UI theme: [DESIGN.md](DESIGN.md) (read before writing UI)
- M0 spike findings: [docs/spike-notes.md](docs/spike-notes.md)

## Setup (Windows 10/11 only)

1. Rust via rustup, toolchain `stable-x86_64-pc-windows-msvc`
2. Visual Studio Build Tools with "Desktop development with C++"
3. WebView2 Runtime (built into Windows 11)
4. Node.js LTS + pnpm

## Commands

```powershell
pnpm install
pnpm tauri dev      # run with hot reload
pnpm tauri build    # installers in src-tauri/target/release/bundle/
pnpm typecheck
cargo test --manifest-path src-tauri/Cargo.toml
```

## Where data lives

`%APPDATA%\openblox\` holds `openblox.db` (accounts and settings, cookies as DPAPI ciphertext) and `logs\`. Nothing user-specific is stored in the repo. Only the Windows user who added a cookie can decrypt it. Data from the old name (`%APPDATA%\hive\hive.db`) is moved here on first launch.

## Rules

- Cookies never cross IPC to the UI, never appear in logs (`Cookie` redacts its `Debug`), and are only attached to requests for `*.roblox.com`.
- No real cookies in tests or fixtures. Testing with real accounts is manual.
