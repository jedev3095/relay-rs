#![windows_subsystem = "windows"]
//the lunatic is on the grass
mod engine;
mod model;
mod ui;
use engine::{Command, Engine, Notice, Options};
use gpui::{
    App, Bounds, FocusHandle, KeyDownEvent, TitlebarOptions, Window, WindowBounds, WindowOptions,
    prelude::*, px, size,
};
use model::*;
use std::{
    fs,
    path::PathBuf,
    sync::atomic::Ordering,
    time::{Duration, Instant},
};
#[derive(PartialEq, Clone, Copy)]
enum Mode {
    Idle,
    Recording,
    Playing,
    Clicking,
    Stopping,
}
#[derive(Clone, Copy, PartialEq)]
enum Field {
    Speed,
    Scale,
    Interval,
    Cell(usize, usize),
    Bind(usize),
}
enum Pending {
    Close,
    Record,
    Load(PathBuf, Doc),
}
struct Relay {
    pending: Option<Pending>,
    engine: Engine,
    cfg: Settings,
    doc: Doc,
    opt: Options,
    mode: Mode,
    settings: bool,
    editing: bool,
    focus: FocusHandle,
    field: Option<Field>,
    buf: String,
    path: Option<PathBuf>,
    status: String,
    warning: String,
    dialog: Option<std::sync::mpsc::Receiver<Option<(usize, PathBuf)>>>,
    can_stop: bool,
    start: Instant,
    dirty: bool,
    cursor: usize,
    anchor: usize,
    invalid: bool,
}
fn update_cell(doc: &mut Doc, i: usize, c: usize, v: i32) -> bool {
    let row = &mut doc.events[i];
    let old = row.clone();
    match c {
        0 if v >= 0 => row.t = v as u64,
        2 => row.x = v,
        3 => row.y = v,
        4 => row.dx = v,
        5 => row.dy = v,
        6 if (1..=5).contains(&v) => row.button = v,
        7 => row.wheel = v,
        8 if (1..255).contains(&v) => {
            row.vk = v as u16;
            row.key = Some(key_name(v as u32));
            row.scan_code = 0;
            row.extended = None;
        }
        _ => return false,
    }
    if !doc.valid() {
        doc.events[i] = old;
        return false;
    }
    true
}
impl Relay {
    fn new(cfg: Settings, w: &mut Window, cx: &mut Context<Self>) -> Self {
        let focus = cx.focus_handle();
        focus.focus(w, cx);
        let weak = cx.weak_entity();
        w.on_window_should_close(cx, move |_, cx| {
            weak.update(cx, |s, cx| {
                cx.notify();
                s.allow_close()
            })
            .unwrap_or(true)
        });
        let timer = cx.background_executor().clone();
        cx.spawn(async move |this, cx| {
            loop {
                timer.timer(Duration::from_millis(16)).await;
                if this
                    .update(cx, |s, cx| {
                        while let Ok(n) = s.engine.rx.try_recv() {
                            match n {
                                Notice::Hot(i) => {
                                    if !matches!(s.field, Some(Field::Bind(_))) {
                                        s.action(i)
                                    }
                                }
                                Notice::Recorded(d) if d.events.is_empty() => {
                                    s.mode = Mode::Idle;
                                    s.status = "No input recorded".into();
                                }
                                Notice::Recorded(d) => {
                                    s.dirty = true;
                                    s.doc = d;
                                    s.mode = Mode::Idle;
                                    s.path = None;
                                    s.status = "Recording stopped".into()
                                }
                                Notice::Finished => s.mode = Mode::Idle,
                                Notice::Bindings(ready, msg) => {
                                    s.can_stop = ready;
                                    s.warning = msg
                                }
                                Notice::Status(msg) => s.status = msg,
                            }
                            cx.notify()
                        }
                        if let Some(rx) = &s.dialog {
                            match rx.try_recv() {
                                Ok(path) => {
                                    s.dialog = None;
                                    if let Some((i, p)) = path {
                                        s.finish_dialog(i, p)
                                    }
                                    cx.notify()
                                }
                                Err(std::sync::mpsc::TryRecvError::Disconnected) => {
                                    s.dialog = None;
                                    s.status = "Dialog failed".into();
                                    cx.notify()
                                }
                                _ => {}
                            }
                        }
                        if s.mode == Mode::Recording {
                            cx.notify()
                        }
                    })
                    .is_err()
                {
                    break;
                }
            }
        })
        .detach();
        let mut app = Self {
            engine: Engine::new(cfg.clone()),
            cfg,
            doc: Doc::default(),
            opt: Options {
                relative: true,
                restore: true,
                looping: false,
                speed: 1.,
                scale: 1.,
            },
            settings: false,
            editing: false,
            focus,
            field: None,
            buf: String::new(),
            path: None,
            status: String::new(),
            warning: String::new(),
            dialog: None,
            can_stop: false,
            start: Instant::now(),
            dirty: false,
            pending: None,
            cursor: 0,
            anchor: 0,
            invalid: false,
            mode: Mode::Idle,
        };
        if let Some(path) = std::env::args_os().nth(1) {
            app.load_macro(path.into());
        }
        app
    }
    fn load_macro(&mut self, p: PathBuf) {
        match fs::read(&p).and_then(|b| {
            serde_json::from_slice::<Doc>(b.strip_prefix(&[239, 187, 191]).unwrap_or(&b))
                .map_err(std::io::Error::other)
        }) {
            Ok(d) if d.valid() && !d.events.is_empty() => {
                if self.dirty {
                    self.pending = Some(Pending::Load(p, d))
                } else {
                    self.install(p, d)
                }
            }
            Ok(_) => self.status = "Invalid event, format or timing".into(),
            Err(e) => self.status = e.to_string(),
        }
    }
    fn persist(&mut self) {
        if let Err(e) = self.cfg.save() {
            self.status = e.to_string()
        }
    }
    fn finish_dialog(&mut self, i: usize, p: PathBuf) {
        if i == 5 {
            self.load_macro(p);
            return;
        }
        match serde_json::to_vec(&self.doc)
            .map_err(std::io::Error::other)
            .and_then(|data| atomic_write(&p, data))
        {
            Ok(()) => {
                self.dirty = false;
                self.path = Some(p);
                self.status = "Macro saved".into()
            }
            Err(e) => self.status = e.to_string(),
        }
    }
    fn install(&mut self, p: PathBuf, d: Doc) {
        self.dirty = false;
        self.path = Some(p);
        self.field = None;
        self.editing = false;
        self.doc = d;
        self.status = "Macro loaded".into();
    }
    fn confirm(&mut self, w: &mut Window) {
        match self.pending.take() {
            Some(Pending::Close) => w.remove_window(),
            Some(Pending::Record) => self.start_recording(),
            Some(Pending::Load(p, d)) => self.install(p, d),
            None => {}
        }
    }
    fn allow_close(&mut self) -> bool {
        if self.mode == Mode::Recording {
            self.action(2);
            return false;
        }
        if self.pending.is_some()
            || self.dialog.is_some()
            || self.mode == Mode::Stopping
            || !self.commit()
        {
            return false;
        }
        if self.dirty {
            if self.mode != Mode::Idle {
                self.action(2);
                return false;
            }
            self.pending = Some(Pending::Close);
            return false;
        }
        true
    }
    fn start_recording(&mut self) {
        self.editing = false;
        self.status.clear();
        self.start = Instant::now();
        self.mode = Mode::Recording;
        if self.engine.tx.send(Command::Record).is_err() {
            self.mode = Mode::Idle;
            self.status = "Recording unavailable".into()
        }
    }
    fn action(&mut self, i: usize) {
        if self.dialog.is_some() || self.pending.is_some() {
            return;
        }
        if self.mode != Mode::Idle {
            if i == 2
                || (i == 0 && self.mode == Mode::Recording)
                || (i == 3 && self.mode == Mode::Clicking)
            {
                if self.mode == Mode::Recording {
                    let _ = self.engine.tx.send(Command::Stop);
                } else {
                    self.engine.cancel.store(true, Ordering::Release);
                }
                self.mode = Mode::Stopping;
            }
            return;
        }
        if !self.commit() {
            return;
        }
        if i == 0 && self.dirty {
            self.pending = Some(Pending::Record);
            return;
        }
        if matches!(i, 1 | 3) && !self.can_stop {
            self.status =
                "Stop shortcut unavailable. Close the other Relay or rebind Stop all.".into();
            return;
        }
        self.status.clear();
        self.field = None;
        self.editing = false;
        match i {
            0 => self.start_recording(),
            1 if !self.doc.events.is_empty() => {
                self.mode = Mode::Playing;
                self.engine.run(self.doc.clone(), self.opt, false);
            }
            3 => {
                self.mode = Mode::Clicking;
                let d = Doc {
                    events: ["mouse_down", "mouse_up"]
                        .map(|k| Event {
                            kind: k.into(),
                            button: self.cfg.click_button,
                            ..Default::default()
                        })
                        .to_vec(),
                    recording_ms: self.cfg.click_interval_ms,
                    ..Default::default()
                };
                self.engine.run(d, Options::CLICKER, true);
            }
            4 | 5 if i == 5 || !self.doc.events.is_empty() => {
                let (tx, rx) = std::sync::mpsc::channel();
                self.dialog = Some(rx);
                std::thread::spawn(move || {
                    let dialog = rfd::FileDialog::new().add_filter("Relay macro", &["json"]);
                    let path = if i == 4 {
                        dialog.set_file_name("macro.relay.json").save_file()
                    } else {
                        dialog.pick_file()
                    };
                    let _ = tx.send(path.map(|p| (i, p)));
                });
            }
            _ => {}
        }
    }
    fn edit(&mut self, f: Field) {
        if self.mode != Mode::Idle || self.dialog.is_some() {
            return;
        }
        if !self.commit() {
            return;
        }
        self.buf = self.value(f);
        self.cursor = self.buf.len();
        self.anchor = 0;
        self.field = Some(f);
        self.status = if matches!(f, Field::Cell(_, 6)) {
            "1 Left · 2 Right · 3 Middle · 4/5 Side".into()
        } else if matches!(f, Field::Cell(_, 8)) {
            "Enter a Windows virtual-key number (1-254), then press Enter".into()
        } else {
            "Type a value, then Enter to apply or Esc to cancel".into()
        };
    }
    fn value(&self, f: Field) -> String {
        match f {
            Field::Speed => self.opt.speed.to_string(),
            Field::Scale => self.opt.scale.to_string(),
            Field::Interval => self.cfg.click_interval_ms.to_string(),
            Field::Cell(i, c) => {
                let e = &self.doc.events[i];
                [
                    e.t as i64,
                    0,
                    e.x as i64,
                    e.y as i64,
                    e.dx as i64,
                    e.dy as i64,
                    e.button as i64,
                    e.wheel as i64,
                    e.vk as i64,
                ][c]
                    .to_string()
            }
            Field::Bind(_) => String::new(),
        }
    }
    fn cancel_edit(&mut self) {
        self.field = None;
        self.invalid = false;
        self.status.clear();
    }
    fn commit(&mut self) -> bool {
        let Some(f) = self.field else { return true };
        if self.buf == self.value(f) || matches!(f, Field::Bind(_)) {
            self.cancel_edit();
            return true;
        }
        let b = &self.buf;
        let ok = match f {
            Field::Speed | Field::Scale => b
                .parse::<f64>()
                .ok()
                .filter(|v| (0.01..=100.).contains(v))
                .map(|v| {
                    if f == Field::Speed {
                        self.opt.speed = v
                    } else {
                        self.opt.scale = v
                    }
                })
                .is_some(),
            Field::Interval => {
                if let Ok(v @ 1..=60000) = b.parse() {
                    self.cfg.click_interval_ms = v;
                    true
                } else {
                    false
                }
            }
            Field::Cell(i, c) => b.parse::<i32>().is_ok_and(|v| {
                if !update_cell(&mut self.doc, i, c, v) {
                    return false;
                }
                self.dirty = true;
                true
            }),
            _ => false,
        };
        if ok {
            self.cancel_edit();
            if f == Field::Interval {
                self.persist()
            }
        } else {
            self.invalid = true;
            self.status = match f {
                Field::Cell(_, 8) => "Key must be 1–254",
                Field::Cell(_, 6) => "Button must be 1–5",
                Field::Cell(_, 0) => "Check event time and order",
                Field::Interval => "Interval must be 1–60000 ms",
                Field::Scale | Field::Speed => "Enter a multiplier from 0.01 to 100",
                _ => "Enter a valid integer",
            }
            .into();
        }
        ok
    }
    fn selection(&self) -> std::ops::Range<usize> {
        self.cursor.min(self.anchor)..self.cursor.max(self.anchor)
    }
    fn key(&mut self, e: &KeyDownEvent, w: &mut Window, cx: &mut Context<Self>) {
        let k = &e.keystroke;
        let key = k.key.as_str();
        if self.pending.is_some() && key == "escape" {
            self.pending = None;
            self.focus.focus(w, cx);
            cx.notify();
            return;
        }
        if key == "tab" && !matches!(self.field, Some(Field::Bind(_))) {
            w.prevent_default();
            cx.stop_propagation();
            cx.notify();
            if self.commit() {
                if k.modifiers.shift {
                    w.focus_prev(cx)
                } else {
                    w.focus_next(cx)
                }
            }
            return;
        }
        if key == "escape" && self.mode != Mode::Idle {
            self.action(2);
            cx.notify();
            return;
        }
        let Some(f) = self.field else { return };
        w.prevent_default();
        cx.stop_propagation();
        cx.notify();
        if key == "escape" {
            self.cancel_edit();
            return;
        }
        if let Field::Bind(i) = f {
            let code = match key {
                "backspace" => 8,
                "tab" => 9,
                "left" => 37,
                "up" => 38,
                "right" => 39,
                "down" => 40,
                "home" => 36,
                "end" => 35,
                "delete" => 46,
                "insert" => 45,
                "pageup" => 33,
                "pagedown" => 34,
                "space" => 32,
                "enter" => 13,
                "=" | "+" => 187,
                "-" => 189,
                _ if key.len() == 1 && key.as_bytes()[0].is_ascii_alphanumeric() => {
                    key.as_bytes()[0].to_ascii_uppercase() as u32
                }
                _ => match key.strip_prefix('f').and_then(|v| v.parse::<u32>().ok()) {
                    Some(n @ 1..=24) => 111 + n,
                    _ => return,
                },
            };
            let m = &k.modifiers;
            if m.platform {
                self.status = "Windows key combinations are unsupported".into();
                return;
            }
            let h = Hot {
                key: code,
                native_modifiers: m.alt as u32 + 2 * m.control as u32 + 4 * m.shift as u32,
            };
            if self.cfg.hotkeys.iter().any(|(a, v)| {
                a != ACTIONS[i] && (*v == h || (v.key == h.key && (i == 2 || a == "stop")))
            }) {
                self.status = "Shortcut already assigned or overlaps Stop all".into();
                return;
            }
            self.can_stop = false;
            self.cfg.hotkeys.insert(ACTIONS[i].into(), h);
            self.status.clear();
            self.persist();
            let _ = self.engine.tx.send(Command::Bind(self.cfg.clone()));
            self.field = None;
            return;
        }
        let mut range = self.selection();
        let mut insert = String::new();
        match key {
            "enter" => {
                self.commit();
                return;
            }
            "a" if k.modifiers.control => {
                self.anchor = 0;
                self.cursor = self.buf.len();
                return;
            }
            "left" | "right" | "home" | "end" => {
                self.cursor = match key {
                    "home" => 0,
                    "end" => self.buf.len(),
                    "left" if !range.is_empty() && !k.modifiers.shift => range.start,
                    "right" if !range.is_empty() && !k.modifiers.shift => range.end,
                    "left" => self.cursor.saturating_sub(1),
                    _ => (self.cursor + 1).min(self.buf.len()),
                };
                if !k.modifiers.shift {
                    self.anchor = self.cursor
                }
                return;
            }
            "backspace" => {
                if range.is_empty() {
                    range.start = range.start.saturating_sub(1)
                }
            }
            "delete" => {
                if range.is_empty() {
                    range.end = (range.end + 1).min(self.buf.len())
                }
            }
            "v" if k.modifiers.control => {
                let Some(t) = cx.read_from_clipboard().and_then(|v| v.text()) else {
                    return;
                };
                insert = t.trim().into();
                if insert.is_empty() {
                    return;
                }
            }
            _ if key.len() == 1 && "0123456789.-".contains(key) => insert = key.to_string(),
            _ => return,
        }
        if !insert.bytes().all(|b| b"0123456789.-".contains(&b))
            || self.buf.len() - range.len() + insert.len() > 24
        {
            return;
        }
        self.cursor = range.start + insert.len();
        self.anchor = self.cursor;
        self.buf.replace_range(range, &insert);
        if self.invalid {
            self.invalid = false;
            self.status.clear();
        }
    }
}
fn main() {
    gpui_platform::application().run(|cx: &mut App| {
        cx.set_text_rendering_mode(gpui::TextRenderingMode::Grayscale);
        cx.text_system()
            .add_fonts(vec![
                include_bytes!("../fonts/Geist-Regular.ttf")
                    .as_slice()
                    .into(),
                include_bytes!("../fonts/Geist-Medium.ttf")
                    .as_slice()
                    .into(),
                include_bytes!("../fonts/Geist-SemiBold.ttf")
                    .as_slice()
                    .into(),
                include_bytes!("../fonts/GeistMono-Regular.ttf")
                    .as_slice()
                    .into(),
            ])
            .expect("load bundled Geist fonts");
        cx.on_window_closed(|cx, _| {
            if cx.windows().is_empty() {
                cx.quit()
            }
        })
        .detach();
        let cfg = Settings::load();
        let b = Bounds::centered(
            None,
            size(
                px(if cfg.compact_mode { 440. } else { 960. }),
                px(cfg.window_height()),
            ),
            cx,
        );
        cx.open_window(
            WindowOptions {
                window_bounds: Some(WindowBounds::Windowed(b)),
                titlebar: Some(TitlebarOptions {
                    title: Some("Relay".into()),
                    appears_transparent: true,
                    ..Default::default()
                }),
                window_min_size: Some(size(px(400.), px(480.))),
                ..Default::default()
            },
            move |w, cx| cx.new(|cx| Relay::new(cfg, w, cx)),
        )
        .detach_and_log_err(cx);
        cx.activate(true);
    })
}

#[cfg(test)]
mod editing_tests {
    use super::*;
    fn sample() -> Doc {
        Doc {
            events: ["key_down", "key_up"]
                .into_iter()
                .enumerate()
                .map(|(i, kind)| Event {
                    kind: kind.into(),
                    t: i as u64 * 100,
                    vk: 65,
                    scan_code: 30,
                    ..Default::default()
                })
                .collect(),
            ..Default::default()
        }
    }
    #[test]
    fn invalid_time_does_not_modify_event() {
        let mut doc = sample();
        for time in [-1, 101] {
            assert!(!update_cell(&mut doc, 0, 0, time));
            assert_eq!(doc.events[0].t, 0);
        }
        assert!(update_cell(&mut doc, 0, 0, 100));
    }
    #[test]
    fn virtual_key_edits_validate_before_replacing_metadata() {
        let mut doc = sample();
        for vk in [0, 255, -1] {
            assert!(!update_cell(&mut doc, 0, 8, vk));
            assert_eq!(doc.events[0].vk, 65);
            assert_eq!(doc.events[0].scan_code, 30);
        }
        assert!(update_cell(&mut doc, 0, 8, 66));
        assert_eq!(doc.events[0].key.as_deref(), Some("B"));
        assert_eq!(doc.events[0].scan_code, 0);
    }
}
