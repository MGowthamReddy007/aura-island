# Contributing to Aura Island

1. **Spec first:** Document module behavior and IPC types before writing implementation code.
2. **One module at a time:** Keep the desktop app runnable and passing tests after every change.
3. **Permissions:** Any destructive or OS-mutating action must classify through `permission_broker` and log to `audit_log`.
4. **Performance:** Collapsed idle CPU must remain under 1% and RAM under ~150 MB.
