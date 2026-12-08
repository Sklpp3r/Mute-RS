// Copyright (c) 2026 Sklpp3r — https://github.com/Sklpp3r
// Licensed under the MIT License

use std::sync::atomic::Ordering;
use std::time::Duration;

use eframe::egui::{self, Align, Color32, Layout, RichText, Sense};

use crate::hotkey::Hotkey;
use crate::settings::{LEVELS, Settings, level_label};
use crate::system;
use crate::worker::{Cmd, EntryView, Worker, lock};

const GREEN: Color32 = Color32::from_rgb(0x90, 0xEE, 0x90);
const GRAY: Color32 = Color32::from_rgb(0x60, 0x60, 0x60);
const COLUMNS: usize = 4;
const TILE_GAP: f32 = 4.0;
const AUTHOR_URL: &str = "https://github.com/Sklpp3r";

pub struct MuteApp {
    worker: Worker,
    settings: Settings,
    capturing: bool,
    focused: bool,
    revision: u64,
    entries: Vec<EntryView>,
    status: String,
}

impl MuteApp {
    pub fn new(ctx: &egui::Context) -> Self {
        let settings = Settings::load();
        Self {
            worker: Worker::spawn(ctx.clone(), settings),
            settings,
            capturing: false,
            focused: true,
            revision: 0,
            entries: Vec::new(),
            status: String::new(),
        }
    }

    fn sync(&mut self) {
        let shared = lock(&self.worker.shared);
        if shared.revision != self.revision {
            self.revision = shared.revision;
            self.entries.clone_from(&shared.entries);
            self.status.clone_from(&shared.status);
        }
    }

    fn track_focus(&mut self, ctx: &egui::Context) {
        let focused = ctx.input(|i| {
            let viewport = i.viewport();
            viewport.focused.unwrap_or(true) && !viewport.minimized.unwrap_or(false)
        });
        if focused != self.focused {
            self.focused = focused;
            self.worker.ui_focused.store(focused, Ordering::Relaxed);
            if !focused {
                if self.capturing {
                    self.stop_capture(None);
                }
                self.worker.send(Cmd::Trim);
            }
        }
        if focused {
            ctx.request_repaint_after(Duration::from_secs(1));
        }
    }

    fn start_capture(&mut self) {
        self.capturing = true;
        self.worker.send(Cmd::SetHotkey(None));
    }

    fn stop_capture(&mut self, hotkey: Option<Hotkey>) {
        self.capturing = false;
        if let Some(hotkey) = hotkey {
            self.settings.hotkey = hotkey;
            self.settings.save();
        }
        self.worker.send(Cmd::SetHotkey(Some(self.settings.hotkey)));
    }

    fn read_capture(&mut self, ctx: &egui::Context) {
        let mut cancel = false;
        let mut picked = None;
        ctx.input_mut(|i| {
            i.events.retain(|event| {
                let egui::Event::Key {
                    key,
                    physical_key,
                    pressed,
                    modifiers,
                    ..
                } = event
                else {
                    return true;
                };
                if *pressed {
                    if *key == egui::Key::Escape {
                        cancel = true;
                    } else if picked.is_none() {
                        picked = Hotkey::from_input(*key, *physical_key, *modifiers);
                    }
                }
                false
            });
        });
        if cancel {
            self.stop_capture(None);
        } else if picked.is_some() {
            self.stop_capture(picked);
        }
    }

    fn top_bar(&mut self, ui: &mut egui::Ui) {
        ui.add_space(6.0);
        ui.horizontal(|ui| {
            ui.heading("Mute RS");
            ui.add_space(12.0);
            ui.label("Hotkey");
            let (text, tip) = if self.capturing {
                (
                    "Press a key combo... (Esc to cancel)".to_owned(),
                    "Waiting for keys",
                )
            } else {
                (self.settings.hotkey.label(), "Click to change the hotkey")
            };
            if ui.button(text).on_hover_text(tip).clicked() {
                if self.capturing {
                    self.stop_capture(None);
                } else {
                    self.start_capture();
                }
            }
            ui.add_space(12.0);
            ui.label("Lower to");
            let before = self.settings.level;
            egui::ComboBox::from_id_salt("level")
                .selected_text(level_label(before))
                .width(64.0)
                .show_ui(ui, |ui| {
                    for level in LEVELS {
                        ui.selectable_value(&mut self.settings.level, level, level_label(level));
                    }
                })
                .response
                .on_hover_text("What the hotkey does to the active app");
            if self.settings.level != before {
                self.settings.save();
                self.worker.send(Cmd::SetLevel(self.settings.level));
            }
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                ui.add(egui::Hyperlink::from_label_and_url(
                    RichText::new("by Sklpp3r").small(),
                    AUTHOR_URL,
                ));
            });
        });
        ui.add_space(6.0);
    }

    fn status_bar(&self, ui: &mut egui::Ui) {
        ui.add_space(2.0);
        ui.horizontal(|ui| {
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                let ram = format!("RAM Usage: {:.1} MB", system::ram_usage_mb());
                ui.label(RichText::new(ram).color(GREEN))
                    .on_hover_text("Memory used by this app");
                ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
                    ui.add(egui::Label::new(&self.status).truncate());
                });
            });
        });
        ui.add_space(2.0);
    }

    fn game_list(&self, ui: &mut egui::Ui, actions: &mut Vec<Cmd>) {
        let total = self.entries.len();
        let running = self.entries.iter().filter(|e| e.running).count();
        ui.horizontal(|ui| {
            ui.label(RichText::new(format!("Apps ({total})")).strong());
            if running > 0 {
                ui.colored_label(GREEN, format!("{running} running"));
            }
            if total > 0 {
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if ui
                        .small_button("Restore All")
                        .on_hover_text("Unmute or restore every app in this list")
                        .clicked()
                    {
                        actions.push(Cmd::ReleaseAll);
                    }
                });
            }
        });
        ui.separator();

        if total == 0 {
            ui.add_space(8.0);
            ui.label(format!(
                "Nothing here yet. Focus a game or app and press {}.",
                self.settings.hotkey.label()
            ));
            return;
        }

        egui::ScrollArea::vertical()
            .auto_shrink([false, false])
            .show(ui, |ui| {
                ui.spacing_mut().item_spacing = egui::vec2(TILE_GAP, TILE_GAP);
                let gap = TILE_GAP;
                let width = ((ui.available_width() - gap * (COLUMNS as f32 - 1.0))
                    / COLUMNS as f32)
                    .floor();
                for row in self.entries.chunks(COLUMNS) {
                    ui.horizontal(|ui| {
                        for entry in row {
                            tile(ui, entry, width, actions);
                        }
                    });
                }
            });
    }
}

fn tile(ui: &mut egui::Ui, entry: &EntryView, width: f32, actions: &mut Vec<Cmd>) {
    let frame = egui::Frame::group(ui.style()).inner_margin(5);
    let inner = width - frame.total_margin().sum().x;
    frame.show(ui, |ui| {
        ui.set_width(inner);
        ui.vertical(|ui| {
            ui.horizontal(|ui| {
                let (rect, response) =
                    ui.allocate_exact_size(egui::vec2(12.0, 12.0), Sense::hover());
                let (color, tip) = if entry.running {
                    (GREEN, "Running")
                } else {
                    (GRAY, "Not running")
                };
                ui.painter().circle_filled(rect.center(), 5.0, color);
                response.on_hover_text(tip);
                ui.add(egui::Label::new(RichText::new(&entry.name).strong()).truncate())
                    .on_hover_text(&entry.name);
            });
            ui.horizontal(|ui| {
                let (text, tip) = if entry.level == 0 {
                    ("Unmute", "Muted by this app".to_owned())
                } else {
                    (
                        "Restore",
                        format!("Lowered to {}% by this app", entry.level),
                    )
                };
                if entry.active {
                    let button = egui::Button::new(RichText::new(text).color(Color32::BLACK))
                        .fill(GREEN)
                        .small();
                    if ui.add(button).on_hover_text(tip).clicked() {
                        actions.push(Cmd::Release(entry.key.clone()));
                    }
                } else if ui
                    .add(egui::Button::new("Keep").small())
                    .on_hover_text("Restores when the app starts. Click to keep it.")
                    .clicked()
                {
                    actions.push(Cmd::Apply(entry.key.clone()));
                }
                if entry.level > 0 {
                    ui.label(RichText::new(format!("{}%", entry.level)).small().weak());
                }
            });
        });
    });
}

impl eframe::App for MuteApp {
    fn logic(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        self.sync();
        if self.capturing {
            self.read_capture(ctx);
        }
        self.track_focus(ctx);
    }

    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let mut actions = Vec::new();

        egui::Panel::top("top").show(ui, |ui| self.top_bar(ui));
        egui::Panel::bottom("status").show(ui, |ui| self.status_bar(ui));
        egui::CentralPanel::default().show(ui, |ui| self.game_list(ui, &mut actions));

        for action in actions {
            self.worker.send(action);
        }
    }

    fn on_exit(&mut self, _gl: Option<&eframe::glow::Context>) {
        self.worker.shutdown();
    }
}
