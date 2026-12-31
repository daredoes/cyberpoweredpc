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
mise x -- cargo test --manifest-path src-tauri/Cargo.toml csv_escapes   # one Rust test
node --test --test-name-pattern=totals ui/table.test.js                   # one JS test
```

## Architecture

Three kinds of window:

- `main` shows `ui/` (plain HTML and JS, no bundler) and calls the commands in `src-tauri/src/main.rs`.
- Store windows (`store`, `store-0`, ...) load the live site: one visible to record a build, hidden ones to price. `src-tauri/src/inject.js` is injected as a userscript.
- `configure` shows a recorded result with its parts applied, for the user to finish an order.

A price check runs several hidden store windows in parallel (`WINDOWS` in `main.rs`). `store.rs` drives each: Rust navigates, then polls with `eval_with_callback`. The remote page has no IPC permission (`capabilities/default.json` lists only `main`). Keep it that way.

The site is a `petite-vue` app. `inject.js` reads `cp_config` (sections, parts, `oSystem.p` for price) and selects parts with `cp_config.oRender.sel(section, part, attr)`. Part ids are shared across systems, which is what makes one build portable. A slot also lists `alternatives`; the cheapest one a system sells wins. Only ids sold by the recorded PC can be ticked in the UI. When the CPU has alternatives, `MOTHERBOARD` and `FAN` are never treated as required. If checks suddenly price nothing, the site changed; look at its `configurator_vue.js`. No automated test covers `inject.js` or `store.rs`, so verify changes to them against the live site.

The automatic check runs only when 24 hours have passed since the last one (`model::is_due`), so restarting during development reuses the stored history. **Check prices now** always runs, and saving a build resets `last_run`, which starts a check within about a minute. Do not reset `last_run` just to see the UI.

Under `mise run dev`, editing anything in `src-tauri/` (including `inject.js`) restarts the app and kills a running check.

`model.rs` is pure logic and takes the time as an input; only `main.rs` reads the clock.

Data lives in the app data directory: `state.json` (saved build, skipped URLs, last run) and `history.jsonl`, which is append-only and never rewritten. Dev and release builds share this directory, so testing in dev writes to the real history. The UI groups results by `build_saved`: saving a new build hides the old build's results, which stay in `history.jsonl` and the CSV export.

`bh.py`, if present, is an unrelated untracked script.

PCPartPicker prices are typed in by the user (`localStorage`); `search_part` only opens a search in their browser. Its terms bar robots and collecting prices, so do not fetch them.
