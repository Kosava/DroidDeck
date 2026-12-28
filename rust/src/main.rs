mod apps;
mod compositor;
mod desktop;
mod diagnostics;
mod health;
mod installer;
mod instance;
mod profiles;
mod settings;
mod setup;
mod waydroid;
use slint::{ComponentHandle, Image, ModelRc, VecModel};
use std::{cell::RefCell, env, path::PathBuf, rc::Rc, sync::mpsc, thread, time::Duration};

slint::slint! {#[edition = "1.19"] import { Deck, Entry } from "ui/main.slint"; export { Deck, Entry } }

fn filter(ui: &Deck, entries: &[Entry], query: &str) {
    let query = query.to_lowercase();
    let mut found: Vec<_> = entries
        .iter()
        .filter(|e| {
            (ui.get_page() != 1 || e.favorite)
                && (ui.get_page() != 5 || e.rank > 0)
                && (e.name.to_lowercase().contains(&query)
                    || e.package.to_lowercase().contains(&query))
        })
        .cloned()
        .collect();
    if ui.get_page() == 5 {
        found.sort_by_key(|e| e.rank);
    }
    ui.set_apps(ModelRc::new(VecModel::from(found)));
}

fn show_profiles(ui: &Deck, catalog: &profiles::Catalog) {
    ui.set_profile(catalog.active as i32);
    ui.set_profile_name(catalog.names[catalog.active].as_str().into());
    let names: Vec<slint::SharedString> = catalog.names.iter().map(|n| n.as_str().into()).collect();
    ui.set_profiles(ModelRc::new(VecModel::from(names)));
}
fn settings_path(base: &std::path::Path, id: usize) -> PathBuf {
    if id == 0 {
        base.join("settings.json")
    } else {
        base.join(format!("profile-{id}.json"))
    }
}
fn main() -> Result<(), Box<dyn std::error::Error>> {
    let Some(listener) = instance::primary()? else {
        return Ok(());
    };
    let ui = Deck::new()?;
    ui.set_message("Proveravam stanje Androida…".into());
    let mut manager = profiles::Profiles::load()?;
    show_profiles(&ui, &manager.catalog);
    let entries = Rc::new(RefCell::new(Vec::<Entry>::new()));
    let query = Rc::new(RefCell::new(String::new()));
    let weak = ui.as_weak();
    let data = entries.clone();
    let search = query.clone();
    ui.on_search(move |q| {
        *search.borrow_mut() = q.to_string();
        if let Some(ui) = weak.upgrade() {
            filter(&ui, &data.borrow(), &q)
        }
    });
    let path = env::var_os("XDG_CONFIG_HOME")
        .map(PathBuf::from)
        .filter(|p| p.is_absolute())
        .unwrap_or_else(|| PathBuf::from(env::var_os("HOME").unwrap()).join(".config"))
        .join("DroidDeck");
    let config_dir = path;
    let path = settings_path(&config_dir, manager.catalog.active);
    let settings = Rc::new(RefCell::new(settings::Settings::load(&path)?));
    ui.set_light(settings.borrow().light);
    ui.set_resolution(settings.borrow().resolution.min(2) as i32);
    let path = Rc::new(RefCell::new(path));
    let history_path = path.clone();
    let cfg = settings.clone();
    let data = entries.clone();
    let search = query.clone();
    let weak = ui.as_weak();
    ui.on_preference(move |key| {
        let Some(ui) = weak.upgrade() else { return };
        let mut prefs = cfg.borrow_mut();
        if let Some(size) = key
            .strip_prefix("size:")
            .and_then(|n| n.parse::<usize>().ok())
            .filter(|n| *n < 3)
        {
            prefs.resolution = size;
            ui.set_resolution(size as i32);
        } else if key == "theme" {
            prefs.light = !prefs.light;
            ui.set_light(prefs.light);
        } else if apps::valid(&key) {
            if !prefs.favorites.remove(key.as_str()) {
                prefs.favorites.insert(key.to_string());
            }
            for app in data.borrow_mut().iter_mut() {
                app.favorite = prefs.favorites.contains(app.package.as_str());
            }
            filter(&ui, &data.borrow(), &search.borrow());
        }
        if let Err(e) = prefs.save(&path.borrow()) {
            ui.set_message(format!("Podešavanja nisu sačuvana — {e}").into());
        }
    });
    let (drop_tx, drop_rx) = mpsc::channel();
    desktop::attach(&ui, drop_tx);
    let (tx, rx) = mpsc::channel::<(String, usize)>();
    let weak = ui.as_weak();
    ui.on_action(move |action| {
        if let Some(ui) = weak.upgrade() {
            if ui.get_busy() {
                return;
            }
            ui.set_profile_busy(action.starts_with("profile:"));
            if ui.get_profile_busy() {
                ui.set_profile_result("Obrada je u toku…".into());
            }
            ui.set_setup_busy(action.starts_with("setup:"));
            if ui.get_setup_busy() {
                ui.set_progress(-1.);
                ui.set_feedback("Obrada je u toku…".into());
            }
            ui.set_busy(true);
            ui.set_message(
                match action.as_str() {
                    "start" => "Pokrećem Android…",
                    "stop" => "Gasim Android…",
                    "back" | "home" | "recent" => "Navigacija…",
                    a if a.contains(':') => "Izvršavam komandu…",
                    "drop" | "install" => "Instalacija APK fajlova…",
                    "screen" => "Otvaram Android…",
                    _ => "Pokrećem aplikaciju…",
                }
                .into(),
            );
            let _ = tx.send((action.to_string(), ui.get_resolution() as usize));
        }
    });
    let weak = ui.as_weak();
    let (updates, events) = mpsc::channel();
    let (log, lines) = mpsc::channel::<String>();
    let (wizard, notifications) = mpsc::channel();
    let (launched, launches) = mpsc::channel::<String>();
    let mut history = String::new();
    let worker_config = config_dir.clone();
    thread::spawn(move || {
        waydroid::set_home(manager.home());

        let mut profiles_update = None;
        let mut previous = vec![];
        let mut error = None;
        let mut completed = false;
        let mut last_error = None;
        let mut multi = None;
        let mut was_running = false;
        loop {
            let state = waydroid::status();
            if state == Ok(false) {
                compositor::stop();
            }
            if state == Ok(true) && (!was_running || multi.is_none() || completed) {
                multi = waydroid::multi();
            }
            was_running = state == Ok(true);
            if !was_running {
                multi = None;
            }
            let changed = match apps::list(&manager.home().join("applications")) {
                Ok(list) if list != previous => {
                    previous = list;
                    Some(previous.clone())
                }
                Ok(_) => None,
                Err(e) => {
                    error = Some(e.to_string());
                    None
                }
            };
            let problem = error.as_ref().or(state.as_ref().err());
            if let Some(msg) = problem
                && Some(msg) != last_error.as_ref()
            {
                diagnostics::record(msg);
            }
            last_error = problem.cloned();
            if updates
                .send((
                    state,
                    changed,
                    error.clone(),
                    completed,
                    multi,
                    profiles_update.take(),
                    if was_running {
                        health::warning(&manager.home())
                    } else {
                        ""
                    },
                ))
                .is_err()
            {
                break;
            }
            completed = false;
            match rx.recv_timeout(Duration::from_secs(4)) {
                Ok((action, size)) => {
                    compositor::configure(size);
                    completed = true;
                    error = match action.as_str() {
                        a if a.starts_with("profile:") => {
                            let old = manager.catalog.active;
                            if let Some(id) = a
                                .strip_prefix("profile:switch:")
                                .and_then(|s| s.parse::<usize>().ok())
                            {
                                if let Ok(prefs) =
                                    settings::Settings::load(&settings_path(&worker_config, id))
                                {
                                    compositor::configure(prefs.resolution);
                                }
                            }
                            let result = manager.action(&a[8..]);
                            if old != manager.catalog.active {
                                previous.clear();
                            }
                            profiles_update = Some((
                                manager.catalog.clone(),
                                match &result {
                                    Ok(text) | Err(text) => text.clone(),
                                },
                            ));
                            result.map(drop)
                        }
                        a if a.starts_with("setup:") => setup::run(&a[6..], &wizard),
                        "start" => waydroid::start(),
                        "stop" => waydroid::stop(),
                        "multi:on" => waydroid::set_multi(true),
                        "multi:off" => waydroid::set_multi(false),
                        "install" => installer::choose_and_install(&log),
                        "screen" => waydroid::full_ui(),
                        "drop" => drop_rx
                            .try_recv()
                            .map_err(|e| e.to_string())
                            .and_then(|files| installer::install(files, &log)),
                        a if matches!(a, "home" | "recent" | "back") || a.contains(':') => {
                            waydroid::control(a)
                        }
                        package => waydroid::launch(package).map(|()| {
                            let _ = launched.send(package.to_owned());
                        }),
                    }
                    .err()
                }
                Err(mpsc::RecvTimeoutError::Disconnected) => break,
                Err(_) => error = None,
            }
        }
    });
    let timer = slint::Timer::default();
    timer.start(
        slint::TimerMode::Repeated,
        Duration::from_millis(120),
        move || {
            let Some(ui) = weak.upgrade() else { return };
            if listener.requested().unwrap_or(false) {
                let _ = ui.show();
                ui.window().set_minimized(false);
            }
            for event in notifications.try_iter() {
                match event {
                    setup::Event::Report(text) => ui.set_report(text.into()),
                    setup::Event::Id(id) => ui.set_android_id(id.into()),
                    setup::Event::Progress(text, value) => {
                        ui.set_feedback(text.into());
                        ui.set_progress(value);
                    }
                }
            }
            for line in lines.try_iter() {
                history = format!("{line}\n\n{history}");
                ui.set_history(history.as_str().into());
            }
            for package in launches.try_iter() {
                let mut cfg = settings.borrow_mut();
                cfg.remember(&package);
                if let Err(e) = cfg.save(&history_path.borrow()) {
                    diagnostics::record(&e.to_string());
                }
                for entry in entries.borrow_mut().iter_mut() {
                    entry.rank = cfg
                        .recent
                        .iter()
                        .position(|p| p == entry.package.as_str())
                        .map_or(0, |i| i as i32 + 1);
                }
                filter(&ui, &entries.borrow(), &query.borrow());
            }
            for (state, changed, error, completed, multi, profile_change, warning) in
                events.try_iter()
            {
                if ui.get_warning() != warning {
                    ui.set_warning(warning.into());
                    if !warning.is_empty() {
                        diagnostics::record(warning);
                        let _ = ui.show();
                        ui.window().set_minimized(false);
                    }
                }
                if let Some((catalog, msg)) = profile_change {
                    ui.set_profile_busy(false);
                    ui.set_profile_result(msg.into());
                    if catalog.active != ui.get_profile() as usize {
                        *history_path.borrow_mut() = settings_path(&config_dir, catalog.active);
                        let prefs = settings::Settings::load(&history_path.borrow())
                            .unwrap_or_else(|e| {
                                ui.set_profile_result(
                                    format!("Greška u podešavanjima profila — {e}").into(),
                                );
                                settings::Settings::default()
                            });
                        ui.set_light(prefs.light);
                        ui.set_resolution(prefs.resolution.min(2) as i32);
                        *settings.borrow_mut() = prefs;
                        entries.borrow_mut().clear();
                        query.borrow_mut().clear();
                        ui.set_query("".into());
                        filter(&ui, &[], "");
                        history.clear();
                        ui.set_history("".into());
                        ui.set_android_id("".into());
                        ui.set_feedback("".into());
                        ui.set_report("".into());
                        ui.invoke_dropped(false);
                    }
                    show_profiles(&ui, &catalog);
                }
                ui.set_multi(multi.map_or(-1, i32::from));
                if completed || !ui.get_busy() {
                    ui.set_busy(false);
                    ui.set_setup_busy(false);
                    ui.set_needs_setup(
                        state.as_ref().err().map(String::as_str) == Some(waydroid::NOT_INITIALIZED),
                    );
                    ui.set_ready(state.is_ok());
                    ui.set_running(state == Ok(true));
                    ui.set_message(
                        error
                            .unwrap_or_else(|| match state {
                                Ok(true) => "Android je aktivan".into(),
                                Ok(false) => "Android je ugašen".into(),
                                Err(e) => e,
                            })
                            .into(),
                    );
                }
                if let Some(list) = changed {
                    *entries.borrow_mut() = list
                        .into_iter()
                        .map(|a| {
                            let icon = PathBuf::from(a.icon);
                            Entry {
                                rank: settings
                                    .borrow()
                                    .recent
                                    .iter()
                                    .position(|p| p == &a.package)
                                    .map_or(0, |i| i as i32 + 1),
                                favorite: settings.borrow().favorites.contains(&a.package),
                                initial: a.name.chars().next().unwrap_or('?').to_string().into(),
                                name: a.name.into(),
                                package: a.package.into(),
                                icon: if icon.is_absolute() && icon.is_file() {
                                    Image::load_from_path(&icon).unwrap_or_default()
                                } else {
                                    Image::default()
                                },
                            }
                        })
                        .collect();
                    filter(&ui, &entries.borrow(), &query.borrow());
                }
            }
        },
    );
    ui.show()?;
    slint::run_event_loop_until_quit()?;
    Ok(())
}

#[test]
fn render_library_and_installs() {
    use slint::platform::{
        Platform, WindowAdapter,
        software_renderer::{MinimalSoftwareWindow, RepaintBufferType, Rgb565Pixel},
    };
    struct Headless(Rc<MinimalSoftwareWindow>);
    impl Platform for Headless {
        fn create_window_adapter(&self) -> Result<Rc<dyn WindowAdapter>, slint::PlatformError> {
            Ok(self.0.clone())
        }
        fn duration_since_start(&self) -> Duration {
            Duration::ZERO
        }
    }
    let window = MinimalSoftwareWindow::new(RepaintBufferType::NewBuffer);
    slint::platform::set_platform(Box::new(Headless(window.clone()))).unwrap();
    let deck = Deck::new().unwrap();
    deck.set_ready(true);
    use slint::Model;
    deck.set_page(1);
    filter(
        &deck,
        &[
            Entry {
                favorite: true,
                name: "Demo".into(),
                ..Default::default()
            },
            Entry::default(),
        ],
        "",
    );
    assert_eq!(deck.get_apps().row_count(), 1);
    deck.set_page(0);
    let entries: Vec<_> = (0..30)
        .map(|n| Entry {
            name: format!("Demo {n}").into(),
            package: format!("org.demo{n}").into(),
            initial: "D".into(),
            ..Default::default()
        })
        .collect();
    filter(&deck, &entries, "");
    deck.show().unwrap();
    for (w, h) in [(680, 460), (960, 660)] {
        window.set_size(slint::PhysicalSize::new(w, h));
        let render = || {
            let mut pixels = vec![Rgb565Pixel::default(); (w * h) as usize];
            window.request_redraw();
            assert!(window.draw_if_needed(|r| {
                r.render(&mut pixels, w as usize);
            }));
            pixels
        };
        deck.set_page(0);
        let library = render();
        deck.set_ready(false);
        deck.set_needs_setup(true);
        assert!(library != render());
        deck.set_needs_setup(false);
        deck.set_ready(true);
        deck.set_light(true);
        assert!(library != render());
        deck.set_light(false);
        show_profiles(
            &deck,
            &profiles::Catalog {
                active: 0,
                names: vec!["Glavni".into(), "Igre".into()],
            },
        );
        deck.set_page(6);
        let shot = render();
        assert!(library != shot);
        deck.set_page(3);
        assert!(library != render());
        deck.set_page(2);
        deck.set_history("Demo · Instalirano".into());
        assert!(library != render());
        deck.set_page(4);
        deck.set_report("Linux 6.9 · Binder aktivan\nWaydroid · GAPPS\nServis — aktivan, automatski start\nARM64 — nije detektovan".into());
        let mut prev = library;
        for step in 0..4 {
            deck.set_step(step);
            let pixels = render();
            assert!(prev != pixels);
            prev = pixels;
        }
    }
}
