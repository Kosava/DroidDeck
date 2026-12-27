use crate::Deck;
use ksni::blocking::TrayMethods;
use slint::{
    ComponentHandle,
    winit_030::{EventResult, WinitWindowAccessor, winit},
};
use std::{cell::RefCell, path::PathBuf, rc::Rc, sync::mpsc::Sender};

struct Tray(slint::Weak<Deck>);
impl Tray {
    fn show(&self) {
        let _ = self.0.upgrade_in_event_loop(|ui| {
            let _ = ui.show();
            ui.window().set_minimized(false);
        });
    }
}
impl ksni::Tray for Tray {
    fn id(&self) -> String {
        "droiddeck".into()
    }
    fn title(&self) -> String {
        "DroidDeck".into()
    }
    fn icon_name(&self) -> String {
        "droiddeck".into()
    }
    fn activate(&mut self, _: i32, _: i32) {
        self.show()
    }
    fn menu(&self) -> Vec<ksni::MenuItem<Self>> {
        use ksni::menu::StandardItem;
        vec![
            StandardItem {
                label: "Prikaži DroidDeck".into(),
                activate: Box::new(|s: &mut Self| s.show()),
                ..Default::default()
            }
            .into(),
            StandardItem {
                label: "Izlaz".into(),
                activate: Box::new(|tray: &mut Self| {
                    let _ = tray.0.upgrade_in_event_loop(|ui| {
                        if ui.get_setup_busy() || ui.get_profile_busy() {
                            let _ = ui.show();
                        } else {
                            let _ = slint::quit_event_loop();
                        }
                    });
                }),
                ..Default::default()
            }
            .into(),
        ]
    }
}

pub fn attach(ui: &Deck, tx: Sender<Vec<PathBuf>>) {
    let weak = ui.as_weak();
    let tray = Tray(ui.as_weak());
    std::thread::spawn(move || match tray.spawn() {
        Ok(handle) => {
            let _ = weak.upgrade_in_event_loop(move |ui| {
                ui.set_tray(true);
                let weak = ui.as_weak();
                ui.on_hide_window(move || {
                    let _keep_alive = &handle;
                    if let Some(ui) = weak.upgrade() {
                        let _ = ui.hide();
                    }
                });
            });
        }
        Err(e) => eprintln!("Tray: {e}"),
    });
    let closing = ui.as_weak();
    ui.window().on_close_requested(move || {
        if let Some(ui) = closing.upgrade()
            && (ui.get_setup_busy() || ui.get_profile_busy())
        {
            ui.set_page(if ui.get_profile_busy() { 6 } else { 4 });
            ui.set_message("Sačekaj završetak podešavanja.".into());
            return slint::CloseRequestResponse::KeepWindowShown;
        }
        let _ = slint::quit_event_loop();
        slint::CloseRequestResponse::HideWindow
    });
    let files = Rc::new(RefCell::new(Vec::new()));
    let pending = files.clone();
    let weak = ui.as_weak();
    ui.window().on_winit_window_event(move |_, event| {
        if let winit::event::WindowEvent::DroppedFile(path) = event
            && let Some(ui) = weak.upgrade()
        {
            if ui.get_busy() || !ui.get_ready() {
                return EventResult::PreventDefault;
            }
            if path.is_file()
                && path
                    .extension()
                    .is_some_and(|s| s.eq_ignore_ascii_case("apk"))
            {
                let mut list = pending.borrow_mut();
                if ui.get_selected() != "" {
                    return EventResult::PreventDefault;
                }
                if !list.contains(path) {
                    list.push(path.clone());
                }
                ui.set_filenames(
                    list.iter()
                        .map(|p| p.display().to_string())
                        .collect::<Vec<_>>()
                        .join("\n")
                        .into(),
                );
                ui.set_pending(format!("Instaliraj ({})", list.len()).into());
                ui.set_page(2);
            } else {
                ui.set_message("Prevuci postojeći APK fajl.".into());
            }
        }
        EventResult::Propagate
    });
    let weak = ui.as_weak();
    ui.on_dropped(move |accept| {
        if let Some(ui) = weak.upgrade() {
            let list = std::mem::take(&mut *files.borrow_mut());
            ui.set_filenames("".into());
            ui.set_pending("".into());
            if accept && !list.is_empty() && tx.send(list).is_ok() {
                ui.invoke_action("drop".into());
            }
        }
    });
}
