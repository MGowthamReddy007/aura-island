# Privacy Policy

Aura Island is a local-first, open-source Windows 11 desktop application.

## Data Stored Locally

All local data stays in your Windows user profile at:

`%APPDATA%\dev.auraisland.desktop\aura-island.db`

This includes preferences, notes, timers/reminders, launcher tiles, shelf file paths, clipboard history, hydration logs, daily screen-time app aggregates, local notification activity feed, and action audit logs.

- Clipboard entries flagged by password managers (`ExcludeClipboardContentFromMonitorProcessing` / `ClipboardManagerIgnore`) are automatically ignored.
- Deleted records are zeroed on SQLite pages via `PRAGMA secure_delete = ON`.
- Optional AI API keys and Supabase tokens are encrypted using **Windows DPAPI** tied to your Windows user login.

## Optional External Network Calls

Aura Island does **not** include telemetry, ads, or developer-hosted tracking servers. External calls occur only for features you use:

- **Weather (`ipwho.is` & `api.open-meteo.com` / `geocoding-api.open-meteo.com`):** Approximate IP city lookup (when auto-location is enabled) and live weather forecasts (no API key required).
- **Lyrics (`lrclib.net`):** Track title and artist sent to fetch synced lyrics when media is playing.
- **Ask / AI Agent (Optional):** Sent only if you switch from `local_agent` to `ollama` or an `openai_compatible` endpoint and confirm external prompts.
- **Supabase Cloud Backup (Optional, Bring Your Own Project):** Connects strictly to the HTTPS Supabase URL you enter. Backups include preferences (with AI API keys stripped), notes, timers/reminders, launcher tiles, shelf paths, and pinned links only. Unpinned clipboard text and AI API keys are **never** uploaded.

## Data Deletion

You can clear unpinned clipboard items, notes, timers, water logs, and saved API keys directly inside Aura Island, sign out of Supabase anytime, or delete `%APPDATA%\dev.auraisland.desktop\` completely after closing the app.
