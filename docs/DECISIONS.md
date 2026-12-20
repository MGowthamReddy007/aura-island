# Architectural Decisions (`DECISIONS.md`)

## 1. Tauri 2 + React + TypeScript over C# / WinUI 3
- **Decision:** Use Tauri 2 with a Rust core and React + TypeScript UI.
- **Why:** Small memory/CPU footprint, direct Win32/WinRT access via Rust (`windows` crate), native glass via `window-vibrancy`, and UI component reuse for the future web demo.

## 2. Strictly Typed IPC & On-Demand Polling
- **Decision:** Metrics and OS state poll only while at least one UI subscriber is active (`1s` expanded, `5s` collapsed, `0` hidden).
- **Why:** Keeps idle CPU under 1% and RAM under ~150 MB.

## 3. Tiered Permission Broker & Audit Log
- **Decision:** Every UI-triggered OS command passes through `permission_broker` (`Read`, `Act`, `Risky`, `External`). `Risky` actions require explicit confirmation and write an audit log entry.
- **Why:** Prevents accidental or silent system changes; no admin rights required by default.

## 4. Monorepo Workspace Layout
- **Decision:** Organize as `apps/*` and `packages/*` managed with `pnpm` workspaces.
- **Why:** Allows `packages/ui` design tokens and `packages/widget-sdk` types to be shared across desktop, web demo, and future plugins.
