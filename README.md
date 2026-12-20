<div align="center">
  <img src="./apps/desktop/src-tauri/icons/aura-island-logo-1024.png" alt="Aura Island logo" width="96" height="96" />
  <h1>Aura Island (System Edition)</h1>
  <p>A lightweight, open-source, dark-glass Dynamic Island overlay for Windows 11 built with <strong>Tauri 2</strong>, <strong>Rust</strong>, and <strong>React + TypeScript</strong>.</p>

  <p>
    <a href="https://github.com/MGowthamReddy007/aura-island/releases/latest">
      <img src="https://img.shields.io/badge/Install_for_Windows-.exe_%2F_.msi-7C6CFF?style=for-the-badge&logo=windows11&logoColor=white" alt="Install Aura Island for Windows" />
    </a>
    <a href="https://github.com/MGowthamReddy007/aura-island/releases">
      <img src="https://img.shields.io/github/v/release/MGowthamReddy007/aura-island?style=for-the-badge&color=22D3EE&label=Latest" alt="Latest Release" />
    </a>
    <a href="./LICENSE">
      <img src="https://img.shields.io/badge/License-MIT-10B981?style=for-the-badge" alt="MIT License" />
    </a>
  </p>

  <p>
    <a href="https://github.com/MGowthamReddy007/aura-island/releases/latest"><strong>⬇ Download & Install (Windows 10/11)</strong></a>
    ·
    <a href="https://github.com/MGowthamReddy007/aura-island/actions">Build Status</a>
    ·
    <a href="https://github.com/MGowthamReddy007/aura-island/issues">Report a Bug</a>
  </p>
</div>

## Install Aura Island

1. Click **[⬇ Download & Install (Windows 10/11)](https://github.com/MGowthamReddy007/aura-island/releases/latest)**.
2. Under **Assets**, download either the **`_x64-setup.exe`** (recommended) or **`.msi`** installer.
3. Run the installer. *(If Windows SmartScreen warns about an unsigned open-source app, click **More info → Run anyway**.)*
4. Launch **Aura Island** — hover the top-center notch to open, move away to minimize, or press `Alt+Shift+Space` anytime.

> **100% local on your laptop:** Aura Island has zero developer-hosted servers or telemetry. Weather, lyrics, AI agent, and Supabase Cloud Backup are direct optional connections.

## What's Included (`v0.1.0`)

- **Overlay Shell:** Top-center DirectComposition transparent window (`688 × 280` expanded) with 6 notch designs (`Mac Notch`, `Aura Glow`, `Comet Rim`, `Notch Eyes`, `Dynamic Pill`, `Minimal Slit`), hover-to-open & cursor-leave-to-minimize, smooth marquee scrolling, and 7 themes including **Liquid Glass (Beta)** with dynamic media/album color tinting.
- **Implemented Modules:**
  - **Home:** Time/date, live weather, today's screen time, recent notifications, quick AI Coding & Ask launchers.
  - **System:** Live CPU/RAM/disk/network metrics, health verdict, quick controls (brightness, keep awake, radios), audio/Bluetooth snapshot, mic/camera privacy status, safe process closing with confirmations.
  - **Music:** Windows SMTC Now Playing, album art, seekable timeline (±10s & scrubbing), and LRCLIB synced lyrics.
  - **Timer & Reminder Session:** Countdown presets + custom **Reminder Sessions** (`Once` or repeating `Loop` intervals) with Web Audio chimes and notch auto-peek alerts.
  - **Clipboard & Links:** Searchable copy history with password-manager exclusion and safe external URL launcher.
  - **Notes, Shelf, Launcher, Water, Weather, Screen Time, AI Coding, Ask (Local Agent + Ollama / OpenAI-compatible).**
  - **Settings:** Appearance, Notch designs, Modules (pin/enable), Live Activities, **Cloud Backup (BYO Supabase)**, Privacy & Audit Log, and About.
- **Planned / In Progress (`implemented: false`):** Calendar, Messages (MSIX notifications), File Converter, Analytics, and Dev (Power mode ports/Git/Docker).

## Security & Privacy

- Zero telemetry, zero hardcoded API keys, zero developer-hosted cloud backend.
- Optional AI API keys and Supabase credentials/tokens are encrypted at rest with **Windows DPAPI** and never echoed back over IPC.
- Destructive/external actions are gated by `permission_broker` confirmations and logged locally in `audit_log`.
- Read [SECURITY.md](./SECURITY.md) and [PRIVACY.md](./PRIVACY.md) for full details.

## Optional Supabase Cloud Backup (Bring Your Own Project)

Aura Island never ships hardcoded Supabase keys. To back up your settings, notes, timers/reminders, launcher tiles, shelf paths, and pinned links:

1. Create a free project at [supabase.com](https://supabase.com).
2. Open the **SQL Editor** and run [docs/supabase-schema.sql](./docs/supabase-schema.sql) (creates `public.aura_backups` with strict Row Level Security).
3. In Aura Island, open **Settings → Cloud Backup**.
4. Enter your `https://<project>.supabase.co` URL and **anon / publishable** key, click **Save**.
5. Sign up or sign in with your email and password (password is never stored locally), then click **Backup** or **Restore**.

> AI API keys and unpinned clipboard text are strictly excluded from cloud backups.

## Development & Building the Installer

### Prerequisites
- Windows 10/11
- Node.js 22+ and `pnpm` 10+
- Rust stable toolchain (MSVC) + WebView2 Runtime

### Commands

```powershell
pnpm install
pnpm dev:desktop
```

Run checks:

```powershell
pnpm typecheck
pnpm lint
pnpm --filter @aura-island/desktop build
pnpm audit
```

Build the Windows installers (`.msi` and `.exe` NSIS setup):

```powershell
pnpm build:desktop
```

Installers are output to `apps/desktop/src-tauri/target/release/bundle/`.

## Repository Structure

- `apps/desktop/` — Tauri 2 desktop app (`src-tauri` Rust core + `src` React UI)
- `packages/ui/` — Shared design tokens
- `docs/` — Architecture notes, `DECISIONS.md`, `CONTRIBUTING.md`, `supabase-schema.sql`

## License

MIT — see [LICENSE](./LICENSE).
