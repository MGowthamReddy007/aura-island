# Aura Island (System Edition)

A lightweight, open-source, dark-glass Dynamic Island overlay for Windows 11 built with **Tauri 2**, **Rust**, and **React + TypeScript**.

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
