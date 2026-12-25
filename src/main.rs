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
struct Relay {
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
    can_stop: bool,
    start: Instant,
    guide: bool,
}
impl Relay {
    fn new(cfg: Settings, w: &mut Window, cx: &mut Context<Self>) -> Self {
        let focus = cx.focus_handle();
        focus.focus(w, cx);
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
                                Notice::Recorded(d) => {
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
            can_stop: false,
            start: Instant::now(),
            guide: false,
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
            Ok(d) if d.valid() => {
                self.path = Some(p);
                self.doc = d;
                self.status = "Macro loaded".into()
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
    fn action(&mut self, i: usize) {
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
        if matches!(i, 1 | 3) && !self.can_stop {
            self.status =
                "Stop shortcut unavailable. Close the other Relay or rebind Stop all.".into();
            return;
        }
        self.status.clear();
        self.field = None;
        self.editing = false;
        match i {
            0 => {
                self.start = Instant::now();
                self.mode = Mode::Recording;
                if self.engine.tx.send(Command::Record).is_err() {
                    self.mode = Mode::Idle;
                    self.status = "Recording unavailable".into()
                }
            }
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
                self.engine.run(
                    d,
                    Options {
                        looping: true,
                        speed: 1.,
                        restore: false,
                        ..self.opt
                    },
                    true,
                );
            }
            4 if !self.doc.events.is_empty() => {
                if let Some(p) = rfd::FileDialog::new()
                    .add_filter("Relay macro", &["json"])
                    .set_file_name("macro.relay.json")
                    .save_file()
                {
                    match serde_json::to_vec(&self.doc)
                        .map_err(std::io::Error::other)
                        .and_then(|data| fs::write(&p, data))
                    {
                        Ok(()) => {
                            self.path = Some(p);
                            self.status = "Macro saved".into()
                        }
                        Err(e) => self.status = e.to_string(),
                    }
                }
            }
            5 => {
                if let Some(p) = rfd::FileDialog::new()
                    .add_filter("Relay macro", &["json"])
                    .pick_file()
                {
                    self.load_macro(p);
                }
            }
            _ => {}
        }
    }
    fn edit(&mut self, f: Field) {
        if self.mode != Mode::Idle {
            return;
        }
        self.field = Some(f);
        self.buf.clear();
        self.status = if matches!(f, Field::Cell(_, 8)) {
            "Enter a Windows virtual-key number (1-254), then press Enter".into()
        } else {
            "Type a value, then Enter to apply or Esc to cancel".into()
        };
    }
    fn key(&mut self, e: &KeyDownEvent, _: &mut Window, cx: &mut Context<Self>) {
        if self.mode != Mode::Idle && e.keystroke.key == "escape" {
            self.action(2);
            cx.notify();
            return;
        }
        let Some(f) = self.field else { return };
        cx.notify();
        let k = &e.keystroke;
        let key = k.key.as_str();
        if key == "escape" {
            self.field = None;
            self.status.clear();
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
            let h = Hot {
                key: code,
                native_modifiers: m.alt as u32 + 2 * m.control as u32 + 4 * m.shift as u32,
            };
            if self
                .cfg
                .hotkeys
                .iter()
                .any(|(a, v)| a != ACTIONS[i] && *v == h)
            {
                self.status = "Shortcut already assigned".into();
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
        match key {
            "backspace" => {
                self.buf.pop();
            }
            "enter" => {
                let b = &self.buf;
                let mut ok = false;
                match f {
                    Field::Speed | Field::Scale => {
                        if let Ok(v) = b.parse::<f64>()
                            && (0.01..=100.).contains(&v)
                        {
                            if f == Field::Speed {
                                self.opt.speed = v
                            } else {
                                self.opt.scale = v
                            }
                            ok = true
                        }
                    }
                    Field::Interval => {
                        if let Ok(v) = b.parse()
                            && (1..=60000).contains(&v)
                        {
                            self.cfg.click_interval_ms = v;
                            self.persist();
                            ok = true
                        }
                    }
                    Field::Cell(i, c) => {
                        if let Ok(v) = b.parse::<i32>() {
                            let old = self.doc.events[i].clone();
                            let row = &mut self.doc.events[i];
                            match c {
                                0 => row.t = v as u64,
                                2 => row.x = v,
                                3 => row.y = v,
                                4 => row.dx = v,
                                5 => row.dy = v,
                                6 => row.button = v,
                                7 => row.wheel = v,
                                8 if (1..255).contains(&v) => {
                                    row.vk = v as u16;
                                    row.key = Some(key_name(v as u32));
                                    row.scan_code = 0;
                                }
                                _ => return,
                            }
                            if self.doc.valid() {
                                ok = true
                            } else {
                                self.doc.events[i] = old
                            }
                        }
                    }
                    _ => {}
                }
                if ok {
                    self.field = None;
                    self.status.clear()
                } else {
                    self.status = "Check the value and event order".into()
                }
            }
            _ if self.buf.len() < 12 && key.len() == 1 && "0123456789.-".contains(key) => {
                self.buf.push_str(key)
            }
            _ => {}
        }
    }
}
fn main() {
    gpui_platform::application().run(|cx: &mut App| {
        cx.on_window_closed(|cx, _| {
            if cx.windows().is_empty() {
                cx.quit()
            }
        })
        .detach();
        let cfg = Settings::load();
        let b = Bounds::centered(
            None,
            size(px(if cfg.compact_mode { 440. } else { 960. }), px(580.)),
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
