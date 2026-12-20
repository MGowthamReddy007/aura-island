# Security Policy

## Supported Versions

Aura Island is currently in pre-1.0 (`v0.1.0`). Security fixes target the latest commit on `main` and the most recent GitHub release.

## Reporting a Vulnerability

Please **do not** open a public GitHub issue for security vulnerabilities.
Instead, use **GitHub Security Advisories** ("Report a vulnerability" on the repository's **Security** tab) or contact the maintainer privately before public disclosure.

Please include:
- A clear description of the issue and affected file/command
- Steps to reproduce or proof of concept
- Windows version and Aura Island version

## Security Architecture

- **Secrets at Rest:** Optional AI API keys and Supabase credentials/session tokens are encrypted on Windows with **DPAPI (`CryptProtectData`)** tied to the current Windows user account before storage in SQLite (`%APPDATA%\dev.auraisland.desktop\aura-island.db`).
- **IPC Redaction:** Raw API keys and Supabase tokens are never returned to the React frontend over Tauri IPC; only masked hints (`••••last4`) are sent.
- **No Cloud Telemetry:** There is no analytics tracking or hardcoded developer backend.
- **Permission Broker:** Destructive or external actions (`process:close`, `launcher:run_script`, `mcp:call`) require backend-enforced confirmation and are logged to the local `audit_log` table.
- **Database Hardening:** SQLite runs with `PRAGMA foreign_keys = ON` and `PRAGMA secure_delete = ON`.
- **Network Safety:** Remote AI endpoints and Supabase project URLs require HTTPS, block link-local/metadata hosts (`169.254.*`, `0.0.0.0`), disable HTTP redirects, and enforce sliding-window rate limits.
- **Strict CSP:** Production builds enforce a restrictive Content Security Policy (`script-src 'self'`, `object-src 'none'`, `base-uri 'self'`, `form-action 'self'`, `connect-src 'self' ipc: http://ipc.localhost https://ipc.localhost`).
