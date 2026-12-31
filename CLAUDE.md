# CLAUDE.md

This file provides guidance to Claude Code (claude.ai/code) when working with code in this repository.

Tauri 2 desktop app that applies one saved PC build to every system on cyberpowerpc.com, keeps a price history, and repeats the check daily from the tray.

## Commands

The toolchain comes from `mise` (`mise install`). Use `mise run` or `mise x --` instead of the system `cargo`.

```bash
mise run dev     # run the app
mise run build   # bundle it
mise run test    # Rust tests and the table logic tests (ui/table.test.js)
mise run lint    # fmt, clippy, JS syntax check
mise x -- cargo test --manifest-path src-tauri/Cargo.toml csv_escapes   # one test
```

## Architecture

Two windows:

- `main` shows `ui/` (plain HTML and JS, no bundler) and calls the commands in `src-tauri/src/main.rs`.
- `store` loads the live site. `src-tauri/src/inject.js` is injected into it as a userscript.

A second remote window, `configure`, shows a recorded result with its parts applied; it has no IPC permission either.

A price check runs several hidden store windows in parallel (`WINDOWS` in `main.rs`). `store.rs` drives each: Rust navigates, then polls with `eval_with_callback`. The remote page has no IPC permission (`capabilities/default.json` lists only `main`). Keep it that way.

The site is a `petite-vue` app. `inject.js` reads `cp_config` (sections, parts, `oSystem.p` for price) and selects parts with `cp_config.oRender.sel(section, part, attr)`. Part ids are shared across systems, which is what makes one build portable. A slot also lists `alternatives`; the cheapest one a system sells wins. Only ids sold by the recorded PC can be ticked in the UI. When the CPU has alternatives, `MOTHERBOARD` and `FAN` are never treated as required. If checks suddenly price nothing, the site changed; look at its `configurator_vue.js`. No automated test covers `inject.js` or `store.rs`, so verify changes to them against the live site.

A check is skipped unless 24 hours passed since the last one, so restarting during development reuses the stored history. Do not reset `last_run` just to see the UI.

`model.rs` is pure logic and takes the time as an input; only `main.rs` reads the clock.

Data lives in the app data directory: `state.json` (saved build, skipped URLs, last run) and `history.jsonl`, which is append-only and never rewritten.

`bh.py`, if present, is an unrelated untracked script.

PCPartPicker prices are typed in by the user (`localStorage`); `search_part` only opens a search in their browser. Its terms bar robots and collecting prices, so do not fetch them.
