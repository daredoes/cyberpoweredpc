#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod model;
mod store;

use std::{
    fs,
    io::Write,
    path::PathBuf,
    sync::{
        atomic::{AtomicBool, AtomicUsize, Ordering},
        Mutex,
    },
    thread,
    time::Duration,
};

use model::{Part, Quote, Record, State};
use serde::Serialize;
use store::{Store, ORIGIN};
use tauri::{
    menu::{Menu, MenuItem},
    tray::TrayIconBuilder,
    AppHandle, Emitter, Manager, RunEvent, WindowEvent,
};
use tauri_plugin_autostart::{MacosLauncher, ManagerExt};
use tauri_plugin_opener::OpenerExt;

/// Store windows open during a price check. Kept low to go easy on the site.
const WINDOWS: usize = 4;

/// One browser job at a time.
static BUSY: AtomicBool = AtomicBool::new(false);

#[derive(Serialize)]
struct View {
    build: Vec<Part>,
    best: Option<Record>,
    trend: Vec<Record>,
    last_run: i64,
    skipped: usize,
    autostart: bool,
    busy: bool,
}

fn now() -> i64 {
    chrono::Utc::now().timestamp()
}

fn data_file(app: &AppHandle, name: &str) -> Result<PathBuf, String> {
    let dir = app.path().app_data_dir().map_err(|e| e.to_string())?;
    fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    Ok(dir.join(name))
}

/// A missing file is an empty state; an unreadable one is an error, so it is never overwritten.
fn load_state(app: &AppHandle) -> Result<State, String> {
    match fs::read_to_string(data_file(app, "state.json")?) {
        Ok(json) => serde_json::from_str(&json).map_err(|e| format!("state.json: {e}")),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(State::default()),
        Err(e) => Err(e.to_string()),
    }
}

fn save_state(app: &AppHandle, state: &State) -> Result<(), String> {
    let path = data_file(app, "state.json")?;
    let temp = path.with_extension("tmp");
    let json = serde_json::to_string_pretty(state).map_err(|e| e.to_string())?;
    fs::write(&temp, json).map_err(|e| e.to_string())?;
    fs::rename(temp, path).map_err(|e| e.to_string())
}

fn load_history(app: &AppHandle) -> Result<Vec<Record>, String> {
    match fs::read_to_string(data_file(app, "history.jsonl")?) {
        // A line cut short by a crash is ignored.
        Ok(text) => Ok(text
            .lines()
            .filter_map(|line| serde_json::from_str(line).ok())
            .collect()),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(Vec::new()),
        Err(e) => Err(e.to_string()),
    }
}

fn append_history(app: &AppHandle, record: &Record) -> Result<(), String> {
    let mut file = fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(data_file(app, "history.jsonl")?)
        .map_err(|e| e.to_string())?;
    let line = serde_json::to_string(record).map_err(|e| e.to_string())?;
    writeln!(file, "{line}").map_err(|e| e.to_string())
}

fn status(app: &AppHandle, message: impl Into<String>) {
    let _ = app.emit_to("main", "status", message.into());
}

/// Runs a browser job on its own thread and reports the outcome to the UI.
fn start(app: &AppHandle, job: fn(&AppHandle) -> Result<String, String>) {
    if BUSY.swap(true, Ordering::SeqCst) {
        return status(app, "Already busy.");
    }
    let app = app.clone();
    thread::spawn(move || {
        let message = job(&app).unwrap_or_else(|e| e);
        BUSY.store(false, Ordering::SeqCst);
        status(&app, message);
        let _ = app.emit_to("main", "changed", ());
    });
}

fn record_build(app: &AppHandle) -> Result<String, String> {
    let store = Store::open(app, true)?;
    status(app, "Pick a PC in the store window and click Customize.");
    let result = (|| {
        store.wait::<bool>(
            "(window.cp?.ready() && !document.getElementById('cp-panel')) || null",
            None,
        )?;
        store.wait::<bool>("(window.cp.record(), true)", None)?;
        let build: Vec<Part> = store.wait("window.cpSaved ?? null", None)?;
        let mut state = load_state(app)?;
        state.build = build;
        state.build_saved = now();
        state.skipped.clear();
        state.last_run = 0;
        save_state(app, &state)?;
        Ok("Build saved.".to_string())
    })();
    store.close();
    result
}

fn check_prices(app: &AppHandle) -> Result<String, String> {
    let mut state = load_state(app)?;
    if state.build.is_empty() {
        return Err("Save a build first.".into());
    }
    let time = now();
    // Set before visiting anything, so a failing check is not retried every minute.
    state.last_run = time;
    save_state(app, &state)?;

    price_all(app, state, time)
}

fn listed_pcs(app: &AppHandle) -> Result<Vec<String>, String> {
    let store = Store::open(app, false)?;
    let paths: Result<Vec<String>, String> = store.wait(
        "(() => { const links = [...document.querySelectorAll('a[href^=\"/system/\"]')];
          return links.length ? [...new Set(links.map(a => a.getAttribute('href')))] : null; })()",
        Some(Duration::from_secs(30)),
    );
    store.close();
    Ok(paths?
        .iter()
        .map(|path| format!("{ORIGIN}{path}"))
        .collect())
}

fn quote(store: &Store, url: &str, build: &str) -> Result<Quote, String> {
    store.visit(url, "window.cp?.ready()")?;
    // The page finishes wiring its options a few seconds after it reports ready.
    thread::sleep(Duration::from_secs(4));
    store.wait(
        &format!("window.cp.apply({build})"),
        Some(Duration::from_secs(30)),
    )
}

/// Prices every listed PC, `WINDOWS` at a time. Each page does its own calculation.
fn price_all(app: &AppHandle, state: State, time: i64) -> Result<String, String> {
    let build = serde_json::to_string(&state.build).map_err(|e| e.to_string())?;
    let build_saved = state.build_saved;
    let todo: Vec<String> = listed_pcs(app)?
        .into_iter()
        .filter(|url| !state.skipped.contains(url))
        .collect();
    let (next, priced, failed) = (
        AtomicUsize::new(0),
        AtomicUsize::new(0),
        AtomicUsize::new(0),
    );
    // Held while writing, so windows never write the files at the same time.
    let files = Mutex::new(state);

    let work = |number: usize| -> Result<(), String> {
        let store = Store::worker(app, number)?;
        let result = (|| {
            while let Some(url) = todo.get(next.fetch_add(1, Ordering::SeqCst)) {
                status(
                    app,
                    format!(
                        "Checking PC {}/{}",
                        next.load(Ordering::SeqCst).min(todo.len()),
                        todo.len()
                    ),
                );
                match quote(&store, url, &build) {
                    Ok(quote) if !quote.missing.is_empty() => {
                        let mut state = files.lock().map_err(|e| e.to_string())?;
                        state.skipped.push(url.clone());
                        save_state(app, &state)?;
                    }
                    Ok(quote) if quote.price > 0.0 => {
                        let _guard = files.lock().map_err(|e| e.to_string())?;
                        append_history(
                            app,
                            &Record {
                                time,
                                build: build_saved,
                                url: url.clone(),
                                title: quote.title,
                                price: quote.price,
                                parts: quote.parts,
                                selected: quote.selected,
                            },
                        )?;
                        priced.fetch_add(1, Ordering::SeqCst);
                    }
                    Err(e) if e.contains("closed") => return Err(e),
                    outcome => {
                        eprintln!("{url}: {}", outcome.err().unwrap_or("no price".into()));
                        failed.fetch_add(1, Ordering::SeqCst);
                    }
                }
            }
            Ok(())
        })();
        store.close();
        result
    };

    thread::scope(|scope| {
        let work = &work;
        let workers: Vec<_> = (0..WINDOWS).map(|n| scope.spawn(move || work(n))).collect();
        workers
            .into_iter()
            .try_for_each(|w| w.join().map_err(|_| "A price check crashed.".to_string())?)
    })?;

    Ok(format!(
        "Done: priced {} of {} PCs, {} failed.",
        priced.into_inner(),
        todo.len(),
        failed.into_inner()
    ))
}

#[tauri::command]
fn view(app: AppHandle) -> Result<View, String> {
    let state = load_state(&app)?;
    let history = load_history(&app)?;
    Ok(View {
        trend: model::trend(&history, state.build_saved),
        best: model::best(&history, state.build_saved),
        build: state.build,
        last_run: state.last_run,
        skipped: state.skipped.len(),
        autostart: app.autolaunch().is_enabled().unwrap_or(false),
        busy: BUSY.load(Ordering::SeqCst),
    })
}

#[tauri::command]
fn check_at(app: AppHandle, time: i64) -> Result<Vec<Record>, String> {
    let build = load_state(&app)?.build_saved;
    Ok(model::check(&load_history(&app)?, build, time))
}

// Async, because creating a window from a synchronous command deadlocks on Windows.
#[tauri::command]
async fn create(app: AppHandle) {
    start(&app, record_build);
}

#[tauri::command]
async fn find(app: AppHandle) {
    start(&app, check_prices);
}

#[tauri::command]
fn clear_skipped(app: AppHandle) -> Result<(), String> {
    if BUSY.load(Ordering::SeqCst) {
        return Err("Wait for the current job to finish.".into());
    }
    let mut state = load_state(&app)?;
    state.skipped.clear();
    save_state(&app, &state)
}

#[tauri::command]
fn set_autostart(app: AppHandle, enabled: bool) -> Result<(), String> {
    let auto = app.autolaunch();
    if enabled {
        auto.enable()
    } else {
        auto.disable()
    }
    .map_err(|e| e.to_string())
}

#[tauri::command]
fn export_csv(app: AppHandle) -> Result<String, String> {
    let path = app
        .path()
        .download_dir()
        .map_err(|e| e.to_string())?
        .join(format!("cyberpoweredpc-{}.csv", now()));
    let csv = model::to_csv(&load_history(&app)?, |time| {
        chrono::DateTime::from_timestamp(time, 0)
            .map(|t| {
                t.with_timezone(&chrono::Local)
                    .format("%Y-%m-%d")
                    .to_string()
            })
            .unwrap_or_default()
    });
    fs::write(&path, csv).map_err(|e| e.to_string())?;
    Ok(path.display().to_string())
}

/// Opens a recorded PC with its parts selected. The parts come from history, not the caller.
#[tauri::command]
async fn open_config(app: AppHandle, url: String, time: i64) -> Result<(), String> {
    let record = load_history(&app)?
        .into_iter()
        .find(|r| r.time == time && r.url == url && !r.selected.is_empty())
        .ok_or("No saved parts for that result.")?;
    thread::spawn(move || {
        let run = || -> Result<String, String> {
            let store = Store::configure(&app, &record.url)?;
            let limit = Some(Duration::from_secs(30));
            store.wait::<bool>("window.cp?.ready() || null", limit)?;
            thread::sleep(Duration::from_secs(4));
            let parts = serde_json::to_string(&record.selected).map_err(|e| e.to_string())?;
            let quote: Quote = store.wait(&format!("window.cp.apply({parts})"), limit)?;
            Ok(format!(
                "Configured at ${:.2} (recorded ${:.2}).",
                quote.price, record.price
            ))
        };
        let message = run().unwrap_or_else(|e| e);
        status(&app, message);
    });
    Ok(())
}

/// Opens a PCPartPicker search in the user's own browser. Their terms bar fetching prices.
#[tauri::command]
fn search_part(app: AppHandle, terms: String) -> Result<(), String> {
    let url = tauri::Url::parse_with_params("https://pcpartpicker.com/search/", [("q", terms)])
        .map_err(|e| e.to_string())?;
    app.opener()
        .open_url(url.as_str(), None::<&str>)
        .map_err(|e| e.to_string())
}

fn show_main(app: &AppHandle) {
    if let Some(window) = app.get_webview_window("main") {
        let _ = window.show();
        let _ = window.set_focus();
    }
}

fn setup(app: &mut tauri::App) -> Result<(), Box<dyn std::error::Error>> {
    let menu = Menu::with_items(
        app,
        &[
            &MenuItem::with_id(app, "open", "Open", true, None::<&str>)?,
            &MenuItem::with_id(app, "check", "Check prices now", true, None::<&str>)?,
            &MenuItem::with_id(app, "quit", "Quit", true, None::<&str>)?,
        ],
    )?;
    let mut tray = TrayIconBuilder::new()
        .menu(&menu)
        .tooltip("Cyber-Powered PC")
        .on_menu_event(|app, event| match event.id.as_ref() {
            "open" => show_main(app),
            "check" => start(app, check_prices),
            "quit" => app.exit(0),
            _ => {}
        });
    if let Some(icon) = app.default_window_icon() {
        tray = tray.icon(icon.clone());
    }
    tray.build(app)?;

    // The daily check. Polling also covers time spent asleep.
    let handle = app.handle().clone();
    thread::spawn(move || loop {
        thread::sleep(Duration::from_secs(60));
        match load_state(&handle) {
            Ok(state) if model::is_due(&state, now()) && !BUSY.load(Ordering::SeqCst) => {
                start(&handle, check_prices)
            }
            Ok(_) => {}
            Err(e) => eprintln!("{e}"),
        }
    });
    Ok(())
}

fn main() {
    let app = tauri::Builder::default()
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_autostart::init(
            MacosLauncher::LaunchAgent,
            None,
        ))
        .invoke_handler(tauri::generate_handler![
            view,
            check_at,
            create,
            find,
            clear_skipped,
            set_autostart,
            export_csv,
            open_config,
            search_part
        ])
        .setup(setup)
        .on_window_event(|window, event| {
            // Closing the main window leaves the app in the tray.
            if let WindowEvent::CloseRequested { api, .. } = event {
                if window.label() == "main" {
                    api.prevent_close();
                    let _ = window.hide();
                }
            }
        })
        .build(tauri::generate_context!())
        .expect("error while building the app");
    app.run(|app, event| {
        #[cfg(target_os = "macos")]
        if let RunEvent::Reopen { .. } = event {
            show_main(app);
        }
        #[cfg(not(target_os = "macos"))]
        let _ = (app, event, RunEvent::Ready);
    });
}
