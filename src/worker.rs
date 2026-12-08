// Copyright (c) 2026 Sklpp3r — https://github.com/Sklpp3r
// Licensed under the MIT License

use std::collections::{HashMap, HashSet};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, mpsc};
use std::thread::JoinHandle;

use eframe::egui;
use windows::Win32::Foundation::{LPARAM, WPARAM};
use windows::Win32::System::Com::{COINIT_MULTITHREADED, CoInitializeEx, CoUninitialize};
use windows::Win32::System::Threading::GetCurrentThreadId;
use windows::Win32::UI::Input::KeyboardAndMouse::{
    HOT_KEY_MODIFIERS, MOD_NOREPEAT, RegisterHotKey, UnregisterHotKey,
};
use windows::Win32::UI::WindowsAndMessaging::{
    GetMessageW, KillTimer, MSG, PM_NOREMOVE, PeekMessageW, PostThreadMessageW, SetTimer, WM_APP,
    WM_HOTKEY, WM_TIMER, WM_USER,
};

use crate::audio::{self, Mixer, Session};
use crate::hotkey::Hotkey;
use crate::settings::Settings;
use crate::system;

const HOTKEY_ID: i32 = 1;
const REFRESH_MS: u32 = 1500;
const TRIM_DELAY_MS: u32 = 700;
const VOLUME_TOLERANCE: f32 = 0.02;

pub enum Cmd {
    Release(String),
    Apply(String),
    ReleaseAll,
    SetHotkey(Option<Hotkey>),
    SetLevel(u8),
    Trim,
    Quit,
}

#[derive(Clone)]
pub struct EntryView {
    pub key: String,
    pub name: String,
    pub running: bool,
    pub active: bool,
    pub level: u8,
}

#[derive(Default)]
pub struct Shared {
    pub revision: u64,
    pub entries: Vec<EntryView>,
    pub status: String,
}

pub fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
}

pub struct Worker {
    thread_id: u32,
    queue: Arc<Mutex<Vec<Cmd>>>,
    handle: Option<JoinHandle<()>>,
    pub shared: Arc<Mutex<Shared>>,
    pub ui_focused: Arc<AtomicBool>,
}

impl Worker {
    #[cfg(feature = "demo")]
    pub fn spawn(_ctx: egui::Context, _settings: Settings) -> Self {
        let demo = [
            ("Neon Drift", true, 0),
            ("Crimson Harbor", true, 0),
            ("Night Courier", true, 20),
            ("Ashen Frontier", false, 0),
            ("Iron Tide", false, 30),
            ("Lantern Keep", false, 0),
        ];
        let entries = demo
            .iter()
            .map(|&(name, running, level)| EntryView {
                key: name.to_lowercase(),
                name: name.to_owned(),
                running,
                active: true,
                level,
            })
            .collect();
        Self {
            thread_id: 0,
            queue: Arc::new(Mutex::new(Vec::new())),
            handle: None,
            shared: Arc::new(Mutex::new(Shared {
                revision: 1,
                entries,
                status: "Muted Neon Drift.".to_owned(),
            })),
            ui_focused: Arc::new(AtomicBool::new(true)),
        }
    }

    #[cfg(not(feature = "demo"))]
    pub fn spawn(ctx: egui::Context, settings: Settings) -> Self {
        let shared = Arc::new(Mutex::new(Shared::default()));
        let queue = Arc::new(Mutex::new(Vec::new()));
        let ui_focused = Arc::new(AtomicBool::new(true));
        let (tx, rx) = mpsc::channel();
        let link = Link {
            ctx,
            shared: Arc::clone(&shared),
            queue: Arc::clone(&queue),
            ui_focused: Arc::clone(&ui_focused),
        };
        let handle = std::thread::Builder::new()
            .name("audio".into())
            .stack_size(256 * 1024)
            .spawn(move || run(link, settings, &tx))
            .ok();
        let thread_id = rx.recv().unwrap_or(0);
        Self {
            thread_id,
            queue,
            handle,
            shared,
            ui_focused,
        }
    }

    pub fn send(&self, cmd: Cmd) {
        if cfg!(feature = "demo") {
            return;
        }
        lock(&self.queue).push(cmd);
        let _ = unsafe { PostThreadMessageW(self.thread_id, WM_APP, WPARAM(0), LPARAM(0)) };
    }

    pub fn shutdown(&mut self) {
        if let Some(handle) = self.handle.take() {
            self.send(Cmd::Quit);
            let _ = handle.join();
        }
    }
}

impl Drop for Worker {
    fn drop(&mut self) {
        self.shutdown();
    }
}

struct Link {
    ctx: egui::Context,
    shared: Arc<Mutex<Shared>>,
    queue: Arc<Mutex<Vec<Cmd>>>,
    ui_focused: Arc<AtomicBool>,
}

struct Entry {
    key: String,
    name: String,
    level: u8,
    originals: HashMap<String, f32>,
    fallback: f32,
    active: bool,
    seen: HashSet<String>,
    pids: Vec<u32>,
}

impl Entry {
    fn target(&self) -> f32 {
        f32::from(self.level) / 100.0
    }

    fn apply(&self, session: &Session) {
        if self.level == 0 {
            session.set_muted(true);
        } else {
            session.set_volume(self.target());
        }
    }

    fn release(&self, session: &Session) {
        if self.level == 0 {
            session.set_muted(false);
        } else {
            let volume = self
                .originals
                .get(&session.instance)
                .copied()
                .unwrap_or(self.fallback);
            session.set_volume(volume);
        }
    }

    fn remember(&mut self, session: &Session) {
        if self.level == 0 || self.originals.contains_key(&session.instance) {
            return;
        }
        if let Some(volume) = session.volume()
            && (volume - self.target()).abs() >= VOLUME_TOLERANCE
        {
            self.originals.insert(session.instance.clone(), volume);
        }
    }

    fn is_applied(&self, session: &Session) -> bool {
        if self.level == 0 {
            session.is_muted()
        } else {
            session
                .volume()
                .is_some_and(|v| (v - self.target()).abs() < VOLUME_TOLERANCE)
        }
    }

    fn applied_text(&self) -> String {
        if self.level == 0 {
            format!("Muted {}.", self.name)
        } else {
            format!("Lowered {} to {}%.", self.name, self.level)
        }
    }

    fn released_text(&self) -> String {
        if self.level == 0 {
            format!("Unmuted {}.", self.name)
        } else {
            format!("Restored {} volume.", self.name)
        }
    }
}

struct State {
    link: Link,
    mixer: Mixer,
    entries: Vec<Entry>,
    level: u8,
    status: String,
    registered: bool,
    refresh_timer: usize,
    trim_timer: usize,
}

fn run(link: Link, settings: Settings, tx: &mpsc::Sender<u32>) {
    let mut msg = MSG::default();
    unsafe {
        let _ = PeekMessageW(&mut msg, None, WM_USER, WM_USER, PM_NOREMOVE);
        let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
    }
    let _ = tx.send(unsafe { GetCurrentThreadId() });

    let Some(mixer) = Mixer::new() else {
        let mut shared = lock(&link.shared);
        shared.status = "Windows audio is not available.".into();
        shared.revision += 1;
        link.ctx.request_repaint();
        return;
    };

    let mut state = State {
        link,
        mixer,
        entries: Vec::new(),
        level: settings.level,
        status: String::new(),
        registered: false,
        refresh_timer: 0,
        trim_timer: 0,
    };
    state.set_hotkey(Some(settings.hotkey));
    state.publish();

    loop {
        if unsafe { GetMessageW(&mut msg, None, 0, 0) }.0 <= 0 {
            break;
        }
        match msg.message {
            WM_HOTKEY if msg.wParam.0 == HOTKEY_ID as usize => state.toggle_foreground(),
            WM_TIMER => state.on_timer(msg.wParam.0),
            WM_APP if !state.drain() => break,
            _ => {}
        }
    }

    state.restore_all();
    state.set_hotkey(None);
    drop(state);
    unsafe { CoUninitialize() };
}

impl State {
    fn drain(&mut self) -> bool {
        let commands = std::mem::take(&mut *lock(&self.link.queue));
        for cmd in commands {
            match cmd {
                Cmd::Release(key) => self.release(&key),
                Cmd::Apply(key) => self.apply_again(&key),
                Cmd::ReleaseAll => {
                    let keys: Vec<String> = self.entries.iter().map(|e| e.key.clone()).collect();
                    for key in keys {
                        self.release(&key);
                    }
                    self.status = "Restored all apps.".into();
                }
                Cmd::SetHotkey(hotkey) => self.set_hotkey(hotkey),
                Cmd::SetLevel(level) => {
                    self.level = level;
                    self.status = if level == 0 {
                        "The hotkey now mutes the active app.".into()
                    } else {
                        format!("The hotkey now lowers the active app to {level}%.")
                    };
                }
                Cmd::Trim => self.schedule_trim(),
                Cmd::Quit => return false,
            }
        }
        self.after_change();
        true
    }

    fn set_hotkey(&mut self, hotkey: Option<Hotkey>) {
        if self.registered {
            let _ = unsafe { UnregisterHotKey(None, HOTKEY_ID) };
            self.registered = false;
        }
        let Some(hotkey) = hotkey else { return };
        let mods = HOT_KEY_MODIFIERS(hotkey.mods) | MOD_NOREPEAT;
        if unsafe { RegisterHotKey(None, HOTKEY_ID, mods, hotkey.vk) }.is_ok() {
            self.registered = true;
            self.status = format!("Ready. Press {} in any window.", hotkey.label());
        } else {
            self.status = format!(
                "{} is already used by another app. Pick a different hotkey.",
                hotkey.label()
            );
        }
    }

    fn toggle_foreground(&mut self) {
        let Some(window) = audio::foreground() else {
            self.status = "No active window found.".into();
            return self.after_change();
        };
        if window.pid == std::process::id() {
            self.status =
                "Switch to the game or app you want to mute, then press the hotkey.".into();
            return self.after_change();
        }

        let sessions = self.mixer.sessions();
        let key = sessions
            .iter()
            .find(|s| s.pid == window.pid)
            .map(|s| s.key.clone())
            .or_else(|| {
                let exe = audio::process_file_name(window.pid)?;
                sessions
                    .iter()
                    .find(|s| s.file_name() == exe)
                    .map(|s| s.key.clone())
            });
        let Some(key) = key else {
            let name = if window.title.is_empty() {
                "The active window"
            } else {
                &window.title
            };
            self.status = format!("{name} is not playing any audio right now.");
            return self.after_change();
        };
        let matching: Vec<&Session> = sessions.iter().filter(|s| s.key == key).collect();

        if let Some(index) = self.entries.iter().position(|e| e.key == key) {
            if self.entries[index].active {
                let entry = self.entries.remove(index);
                for session in &matching {
                    entry.release(session);
                }
                self.status = entry.released_text();
            } else {
                let entry = &mut self.entries[index];
                entry.active = true;
                for session in &matching {
                    entry.remember(session);
                    entry.apply(session);
                }
                entry.seen = instances(&matching);
                self.status = entry.applied_text();
            }
            return self.after_change();
        }

        let name = if window.title.is_empty() {
            stem(audio::file_name(&matching[0].path)).to_owned()
        } else {
            window.title
        };
        let originals: HashMap<String, f32> = matching
            .iter()
            .filter_map(|s| Some((s.instance.clone(), s.volume()?)))
            .collect();
        let loudest = originals.values().copied().fold(0.0_f32, f32::max);

        if self.level == 0 && matching.iter().all(|s| s.is_muted()) {
            for session in &matching {
                session.set_muted(false);
            }
            self.status = format!("Unmuted {name}.");
            return self.after_change();
        }
        if self.level > 0 && loudest <= f32::from(self.level) / 100.0 + VOLUME_TOLERANCE {
            self.status = format!("{name} is already at {}% or lower.", self.level);
            return self.after_change();
        }

        let entry = Entry {
            pids: pids_of(&matching),
            seen: instances(&matching),
            key,
            name,
            level: self.level,
            originals,
            fallback: loudest,
            active: true,
        };
        for session in &matching {
            entry.apply(session);
        }
        self.status = entry.applied_text();
        self.entries.push(entry);
        self.after_change();
    }

    fn release(&mut self, key: &str) {
        let Some(index) = self.entries.iter().position(|e| e.key == key) else {
            return;
        };
        let sessions = self.mixer.sessions();
        let matching: Vec<&Session> = sessions.iter().filter(|s| s.key == key).collect();
        if matching.is_empty() {
            let entry = &mut self.entries[index];
            entry.active = false;
            self.status = format!(
                "{} is not running. It will be restored when it starts.",
                entry.name
            );
        } else {
            let entry = self.entries.remove(index);
            for session in &matching {
                entry.release(session);
            }
            self.status = entry.released_text();
        }
    }

    fn apply_again(&mut self, key: &str) {
        let Some(entry) = self.entries.iter_mut().find(|e| e.key == key) else {
            return;
        };
        entry.active = true;
        entry.seen.clear();
        self.status = format!("{} will stay {}.", entry.name, state_word(entry.level));
        self.refresh();
    }

    fn refresh(&mut self) {
        if self.entries.is_empty() {
            return;
        }
        let sessions = self.mixer.sessions();
        let mut notes = Vec::new();
        let before = self.entries.len();
        let mut changed = false;

        self.entries.retain_mut(|entry| {
            let matching: Vec<&Session> = sessions.iter().filter(|s| s.key == entry.key).collect();
            let pids = pids_of(&matching);
            if pids != entry.pids {
                entry.pids = pids;
                changed = true;
            }

            if !entry.active {
                if matching.is_empty() {
                    return true;
                }
                for session in &matching {
                    entry.release(session);
                }
                notes.push(entry.released_text());
                return false;
            }

            let changed_outside = matching
                .iter()
                .any(|s| entry.seen.contains(&s.instance) && !entry.is_applied(s));
            if changed_outside {
                if entry.level == 0 {
                    for session in &matching {
                        session.set_muted(false);
                    }
                }
                notes.push(format!("{} was changed from Windows.", entry.name));
                return false;
            }

            let fresh: Vec<&Session> = matching
                .iter()
                .copied()
                .filter(|s| !entry.seen.contains(&s.instance))
                .collect();
            for session in fresh {
                entry.remember(session);
                entry.apply(session);
            }
            entry.seen = instances(&matching);
            if !matching.is_empty() {
                entry.originals.retain(|id, _| entry.seen.contains(id));
            }
            true
        });

        if let Some(note) = notes.pop() {
            self.status = note;
        }
        if changed || self.entries.len() != before {
            self.after_change();
        }
    }

    fn restore_all(&mut self) {
        if !self.entries.iter().any(|e| e.active) {
            return;
        }
        let sessions = self.mixer.sessions();
        for entry in self.entries.iter().filter(|e| e.active) {
            for session in sessions.iter().filter(|s| s.key == entry.key) {
                entry.release(session);
            }
        }
        self.entries.clear();
    }

    fn on_timer(&mut self, id: usize) {
        if id == self.trim_timer && id != 0 {
            let _ = unsafe { KillTimer(None, self.trim_timer) };
            self.trim_timer = 0;
            system::trim_memory();
        } else if id == self.refresh_timer && id != 0 {
            self.refresh();
        }
    }

    fn after_change(&mut self) {
        self.publish();
        if self.entries.is_empty() {
            if self.refresh_timer != 0 {
                let _ = unsafe { KillTimer(None, self.refresh_timer) };
                self.refresh_timer = 0;
            }
        } else if self.refresh_timer == 0 {
            self.refresh_timer = unsafe { SetTimer(None, 0, REFRESH_MS, None) };
        }
        if !self.link.ui_focused.load(Ordering::Relaxed) {
            self.schedule_trim();
        }
    }

    fn schedule_trim(&mut self) {
        if self.trim_timer != 0 {
            let _ = unsafe { KillTimer(None, self.trim_timer) };
        }
        self.trim_timer = unsafe { SetTimer(None, 0, TRIM_DELAY_MS, None) };
    }

    fn publish(&self) {
        let mut views: Vec<EntryView> = self
            .entries
            .iter()
            .map(|e| EntryView {
                key: e.key.clone(),
                name: e.name.clone(),
                running: !e.pids.is_empty(),
                active: e.active,
                level: e.level,
            })
            .collect();
        views.sort_by(|a, b| {
            b.running
                .cmp(&a.running)
                .then_with(|| a.name.to_lowercase().cmp(&b.name.to_lowercase()))
        });

        let mut shared = lock(&self.link.shared);
        shared.entries = views;
        shared.status.clone_from(&self.status);
        shared.revision += 1;
        drop(shared);
        self.link.ctx.request_repaint();
    }
}

fn state_word(level: u8) -> &'static str {
    if level == 0 { "muted" } else { "lowered" }
}

fn instances(sessions: &[&Session]) -> HashSet<String> {
    sessions.iter().map(|s| s.instance.clone()).collect()
}

fn pids_of(sessions: &[&Session]) -> Vec<u32> {
    let mut pids: Vec<u32> = sessions.iter().map(|s| s.pid).collect();
    pids.sort_unstable();
    pids.dedup();
    pids
}

fn stem(file: &str) -> &str {
    file.rsplit_once('.').map_or(file, |(name, _)| name)
}
