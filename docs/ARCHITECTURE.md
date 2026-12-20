# Aura Island Architecture

1. **UI Layer (React + TypeScript in WebView2):** Island shell, widget tabs (`Music`, `Timer`, `Shelf`, `Launcher`, `System`, `Dev`, `Ask`), Settings.
2. **Typed IPC (Tauri 2):** Generated/mirrored command & event contracts. Telemetry streams poll only while active subscribers exist.
3. **Core Layer (Rust):** `window_manager`, `metrics`, `processes`, `media`, `devices`, `quick_settings`, `notifications`, `shelf`, `launcher`, `dev_tools`, `settings_store`, `updater`, `permission_broker`, `audit_log`.
4. **OS & Extension Layers:** Win32/WinRT (`windows` crate), `sysinfo`, `window-vibrancy`, sandboxed plugin WebViews, and isolated MCP sidecar.
