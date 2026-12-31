@/root/.codex/RTK.md

# Working on wotool

wotool is a Rust 2024 desktop app built with CPUI for Windows and Linux. Run Cargo commands from the repository root. The minimum Rust version is 1.89.

## Before changing a feature

Inspect the corresponding implementation in `/root/Arke` first and use it as a reference for behavior and design. For example, start with `crates/app/src/workspace/settings_panel.rs` for settings or `crates/app/src/tray.rs` for tray interactions. If Arke has no equivalent, follow the closest existing wotool flow.

Trace the action through wotool's entry points. A tray item, hotkey and Linux command can all trigger the same action. Keep their behavior consistent through `desktop::Action` and `Wotool::action`.

## Where to make changes

| Area | Entry points |
| --- | --- |
| Startup, windows and event dispatch | `src/main.rs` and `src/ui/mod.rs` |
| Settings and results | `src/ui/settings.rs`, `src/ui/result.rs` and shared provider controls in `src/ui/controls.rs` |
| Desktop integration | `src/desktop/mod.rs` selects Windows modules in `src/desktop/` or Linux modules in `src/desktop/linux/`. Both use `src/desktop/store.rs` for settings locations. |
| OCR and translation | `src/services/ocr.rs`, `src/services/translation.rs` and `src/services/ai.rs`. Shared HTTP handling lives in `src/services/mod.rs`. |
| Defaults, migration and language choices | `assets/Setting.json`, `src/config.rs` and `src/languages.rs` |
| Packaging and updates | `Cargo.toml`, `build.rs`, `.github/workflows/build.yml` and `src/ui/update.rs` |

## Behavior to preserve

- Use `Locale::s` for English and Simplified Chinese UI labels. Keep provider controls shared between Settings and the result window. Per-result choices become persistent when the user selects **Set as default**.
- Run blocking service calls off the UI thread. Send results through `Events::send` so CPUI wakes up. Preserve selection and job ID checks so late responses cannot overwrite newer work or edits.
- Keep `assets/Setting.json` and the Serde mappings in `src/config.rs` in sync. Preserve legacy field names, numeric hotkey values and the `Translate.OpenAi` migration. Use `Config::save` for atomic replacement. Use placeholder credentials in examples and fixtures.
- When adding a provider, check its configuration, language direction, credentials, request handling and both sets of UI controls. Normalize dependent choices after the user changes a provider or removes a model.
- Keep platform code behind the existing `cfg` boundaries. Linux uses the active session's primary selection. Falling back from Wayland to X11 can send unrelated text to a translation provider.
- Keep update checks user-initiated. Verify signatures before installation and preserve the manual update path for Debian packages and builds without an embedded public key.

## Verification

For Rust changes, run the relevant checks from the repository root.

```sh
cargo fmt --all -- --check
cargo check --locked --all-targets
cargo test --locked
```

- For settings changes, `cargo test --locked --test settings` covers defaults, migration, persistence, model fallback and language direction. For streaming changes, `cargo test --locked --lib` exercises the AI response parser.
- For desktop changes, run `cargo run --locked` in the affected graphical session. Check the relevant tray action and shortcut, cancellation, and reopening the window. Report which of Windows, X11 and Wayland you tested. Cargo's `--all-targets` checks targets for the selected platform only.
- For documentation changes, verify commands, paths and UI labels against the implementation. Keep shared usage instructions aligned in [README.md](README.md) and [README_zh.md](README_zh.md). Run `git diff --check`.
