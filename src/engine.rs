//the incident was avoidable
use crate::model::*;
use std::{
    ptr::null_mut,
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering::*},
        mpsc::*,
    },
    thread,
    time::{Duration, Instant},
};
use windows_sys::Win32::{
    Foundation::*,
    UI::{
        Input::{KeyboardAndMouse::*, *},
        WindowsAndMessaging::*,
    },
};
pub enum Command {
    Bind(Settings),
    Watch(Arc<AtomicBool>, Sender<bool>),
    Unwatch,
    Record,
    Stop,
    Quit,
}
pub enum Notice {
    Hot(usize),
    Bindings(bool, String),
    Recorded(Doc),
    Status(String),
    Finished,
}
pub struct Engine {
    pub tx: Sender<Command>,
    pub rx: Receiver<Notice>,
    pub cancel: Arc<AtomicBool>,
    output: Sender<Notice>,
    job: Option<thread::JoinHandle<()>>,
    listener: Option<thread::JoinHandle<()>>,
}
impl Drop for Engine {
    fn drop(&mut self) {
        self.cancel.store(true, Release);
        let _ = self.tx.send(Command::Quit);
        if let Some(j) = self.listener.take() {
            let _ = j.join();
        }
        if let Some(j) = self.job.take() {
            let _ = j.join();
        }
    }
}
impl Engine {
    pub fn new(cfg: Settings) -> Self {
        let (tx, cmd) = channel();
        let (output, rx) = channel();
        let sender = output.clone();
        let listener = Some(thread::spawn(move || pump(cmd, sender)));
        let _ = tx.send(Command::Bind(cfg));
        Self {
            tx,
            rx,
            output,
            cancel: Arc::default(),
            listener,
            job: None,
        }
    }
    pub fn run(&mut self, doc: Doc, opt: Options, clicker: bool) {
        self.cancel = Arc::default();
        let stop = self.cancel.clone();
        let out = self.output.clone();
        let tx = self.tx.clone();
        self.job = Some(thread::spawn(move || {
            let (ack, ready) = channel();
            if tx.send(Command::Watch(stop.clone(), ack)).is_err()
                || ready.recv_timeout(Duration::from_secs(1)) != Ok(true)
            {
                let _ = tx.send(Command::Unwatch);
                let _ = out.send(Notice::Status("Stop monitoring unavailable".into()));
                let _ = out.send(Notice::Finished);
                return;
            }
            if let Err(e) = play(&doc, opt, &stop, clicker) {
                let _ = out.send(Notice::Status(e));
            }
            let _ = tx.send(Command::Unwatch);
            let _ = out.send(Notice::Finished);
        }));
    }
}
fn cursor() -> Pos {
    let mut pt = POINT::default();
    unsafe { GetCursorPos(&mut pt) };
    Pos { x: pt.x, y: pt.y }
}
fn capture() -> Doc {
    unsafe {
        Doc {
            format: "clear-macro v1".into(),
            app: "relay".into(),
            created_utc: chrono::Utc::now().to_rfc3339(),
            start_mouse: Some(cursor()),
            recording_screen: serde_json::json!({"width":GetSystemMetrics(SM_CXVIRTUALSCREEN),"height":GetSystemMetrics(SM_CYVIRTUALSCREEN),"left":GetSystemMetrics(SM_XVIRTUALSCREEN),"top":GetSystemMetrics(SM_YVIRTUALSCREEN)}),
            ..Default::default()
        }
    }
}
fn devices(hwnd: HWND, enable: bool) -> bool {
    let d = [2, 6].map(|usage| RAWINPUTDEVICE {
        usUsagePage: 1,
        usUsage: usage,
        dwFlags: if enable {
            RIDEV_INPUTSINK
        } else {
            RIDEV_REMOVE
        },
        hwndTarget: if enable { hwnd } else { null_mut() },
    });
    unsafe { RegisterRawInputDevices(d.as_ptr(), 2, size_of::<RAWINPUTDEVICE>() as u32) != 0 }
}
fn pump(cmd: Receiver<Command>, out: Sender<Notice>) {
    unsafe {
        let h = CreateWindowExW(
            0,
            windows_sys::w!("STATIC"),
            null_mut(),
            0,
            0,
            0,
            0,
            0,
            HWND_MESSAGE,
            null_mut(),
            null_mut(),
            null_mut(),
        );
        if h.is_null() {
            let _ = out.send(Notice::Status("Input window unavailable".into()));
            return;
        }
        let mut buttons = [false; 5];
        let mut keys = std::collections::HashMap::new();
        let mut watching: Option<Arc<AtomicBool>> = None;
        let mut physical = PhysicalModifiers::default();
        let mut previous = Pos::default();
        let mut active: Option<(Instant, Doc)> = None;
        let mut cfg = Settings::default();
        let mut msg = MSG::default();
        let mut missing = Vec::<usize>::new();
        let mut retry = Instant::now();
        let mut changed = false;
        loop {
            while let Ok(c) = cmd.try_recv() {
                match c {
                    Command::Quit => {
                        DestroyWindow(h);
                        return;
                    }
                    Command::Bind(next) => {
                        cfg = next;
                        for i in 0..6 {
                            UnregisterHotKey(h, i);
                        }
                        missing = (0..6).collect();
                        retry = Instant::now();
                        changed = true;
                    }
                    Command::Watch(stop, ack) => {
                        let ok = watch_keyboard(h, true);
                        if ok {
                            physical = PhysicalModifiers::snapshot();
                            watching = Some(stop)
                        }
                        let _ = ack.send(ok);
                    }
                    Command::Unwatch => {
                        if watching.take().is_some() {
                            watch_keyboard(h, false);
                        }
                    }
                    Command::Record => {
                        if devices(h, true) {
                            buttons.fill(false);
                            keys.clear();
                            previous = cursor();
                            active = Some((Instant::now(), capture()))
                        } else {
                            let _ = out.send(Notice::Status("Raw input unavailable".into()));
                            let _ = out.send(Notice::Finished);
                        }
                    }
                    Command::Stop => {
                        if let Some((start, mut d)) = active.take() {
                            devices(h, false);
                            d.recording_ms = start.elapsed().as_millis() as u64;
                            let _ = out.send(Notice::Recorded(d));
                        }
                    }
                }
            }
            // Retry only unavailable bindings, keeping Stop registered continuously.
            if !missing.is_empty() && Instant::now() >= retry {
                let before = missing.len();
                missing.retain(|&i| {
                    let hot = cfg.hotkeys[ACTIONS[i]];
                    RegisterHotKey(h, i as i32, hot.native_modifiers | MOD_NOREPEAT, hot.key) == 0
                });
                if changed || before != missing.len() {
                    let keys = missing
                        .iter()
                        .map(|&i| cfg.hotkeys[ACTIONS[i]].label())
                        .collect::<Vec<_>>();
                    let warning = if keys.is_empty() {
                        String::new()
                    } else {
                        format!(
                            "Shortcuts in use: {}. Close the other app or rebind in Settings.",
                            keys.join(", ")
                        )
                    };
                    let _ = out.send(Notice::Bindings(!missing.contains(&2), warning));
                    changed = false;
                }
                retry = Instant::now() + Duration::from_secs(2);
            }
            for _ in 0..256 {
                if PeekMessageW(&mut msg, null_mut(), 0, 0, PM_REMOVE) == 0 {
                    break;
                }
                if msg.message == WM_HOTKEY && !(watching.is_some() && msg.wParam == 2) {
                    let _ = out.send(Notice::Hot(msg.wParam));
                }
                if msg.message == WM_INPUT && (active.is_some() || watching.is_some()) {
                    let mut raw = RAWINPUT::default();
                    let mut n = size_of::<RAWINPUT>() as u32;
                    if GetRawInputData(
                        msg.lParam as _,
                        RID_INPUT,
                        (&raw mut raw).cast(),
                        &mut n,
                        size_of::<RAWINPUTHEADER>() as u32,
                    ) != u32::MAX
                    {
                        // During playback only physical keyboard make events can request Stop.
                        if let Some(stop) = &watching {
                            if raw.header.dwType == RIM_TYPEKEYBOARD
                                && !raw.header.hDevice.is_null()
                            {
                                let key = raw.data.keyboard;
                                let hot = cfg.hotkeys["stop"];
                                let down = key.Flags & 1 == 0;
                                physical.update(key.VKey, key.MakeCode, key.Flags & 2 != 0, down);
                                let mut pid = 0;
                                if key.VKey == VK_ESCAPE && down {
                                    GetWindowThreadProcessId(GetForegroundWindow(), &mut pid);
                                }
                                if down
                                    && (physical.matches(key.VKey, hot)
                                        || pid == std::process::id())
                                {
                                    stop.store(true, Release);
                                }
                            }
                            DispatchMessageW(&msg);
                            continue;
                        }
                        let Some((start, d)) = &mut active else {
                            DispatchMessageW(&msg);
                            continue;
                        };
                        let t = start.elapsed().as_millis() as u64;
                        let p = cursor();
                        if raw.header.dwType == RIM_TYPEKEYBOARD {
                            let k = raw.data.keyboard;
                            let vk = k.VKey;
                            if vk == 0 || vk >= 255 {
                                DispatchMessageW(&msg);
                                continue;
                            }
                            let down = k.Flags & 1 == 0;
                            let id = (vk, k.MakeCode, k.Flags & 2 != 0);
                            let record = if down {
                                *keys.entry(id).or_insert_with(|| {
                                    !cfg.hotkeys.values().any(|v| {
                                        v.key == vk as u32 && modifiers() == v.native_modifiers
                                    })
                                })
                            } else {
                                keys.remove(&id).unwrap_or(false)
                            };
                            if record {
                                d.events.push(Event {
                                    t,
                                    kind: if k.Flags & 1 == 0 {
                                        "key_down"
                                    } else {
                                        "key_up"
                                    }
                                    .into(),
                                    vk,
                                    scan_code: k.MakeCode,
                                    extended: Some(k.Flags & 2 != 0),
                                    key: Some(key_name(vk as u32)),
                                    ..Default::default()
                                })
                            }
                        } else if raw.header.dwType == RIM_TYPEMOUSE {
                            let mut m = raw.data.mouse;
                            if m.usFlags & 1 != 0 {
                                m.lLastX = p.x - previous.x;
                                m.lLastY = p.y - previous.y;
                            }
                            previous = Pos { x: p.x, y: p.y };
                            let b = m.Anonymous.Anonymous;
                            let mut pid = 0;
                            GetWindowThreadProcessId(
                                WindowFromPoint(POINT { x: p.x, y: p.y }),
                                &mut pid,
                            );
                            let base = Event {
                                t,
                                x: p.x,
                                y: p.y,
                                ..Default::default()
                            };
                            if m.lLastX != 0 || m.lLastY != 0 {
                                if let Some(last) = d
                                    .events
                                    .last_mut()
                                    .filter(|e| e.kind == "mouse_move" && t - e.t < 10)
                                {
                                    last.dx = last.dx.saturating_add(m.lLastX);
                                    last.dy = last.dy.saturating_add(m.lLastY);
                                    last.x = p.x;
                                    last.y = p.y;
                                } else {
                                    d.events.push(Event {
                                        kind: "mouse_move".into(),
                                        dx: m.lLastX,
                                        dy: m.lLastY,
                                        ..base.clone()
                                    });
                                }
                            }
                            {
                                for i in 0..10 {
                                    if b.usButtonFlags & (1 << i) != 0 {
                                        let held = &mut buttons[(i / 2) as usize];
                                        if i % 2 == 0 {
                                            *held = pid != std::process::id();
                                        }
                                        if !*held {
                                            continue;
                                        }
                                        if i % 2 == 1 {
                                            *held = false
                                        }
                                        d.events.push(Event {
                                            kind: if i % 2 == 0 {
                                                "mouse_down"
                                            } else {
                                                "mouse_up"
                                            }
                                            .into(),
                                            button: 1 + i / 2,
                                            ..base.clone()
                                        });
                                    }
                                }
                                if pid != std::process::id() && b.usButtonFlags & 1024 != 0 {
                                    d.events.push(Event {
                                        kind: "mouse_wheel".into(),
                                        wheel: b.usButtonData as i16 as i32,
                                        ..base
                                    });
                                }
                            }
                        }
                    }
                }
                DispatchMessageW(&msg);
            }
            thread::sleep(Duration::from_millis(if active.is_some() { 1 } else { 8 }));
        }
    }
}
fn watch_keyboard(h: HWND, enable: bool) -> bool {
    let keyboard = RAWINPUTDEVICE {
        usUsagePage: 1,
        usUsage: 6,
        dwFlags: if enable {
            RIDEV_INPUTSINK
        } else {
            RIDEV_REMOVE
        },
        hwndTarget: if enable { h } else { null_mut() },
    };
    unsafe { RegisterRawInputDevices(&keyboard, 1, size_of::<RAWINPUTDEVICE>() as u32) != 0 }
}
// Seed once before injection, then follow make/break order even if the pump is delayed.
#[derive(Default)]
struct PhysicalModifiers([bool; 6]);
impl PhysicalModifiers {
    fn snapshot() -> Self {
        Self(
            [
                VK_LMENU,
                VK_RMENU,
                VK_LCONTROL,
                VK_RCONTROL,
                VK_LSHIFT,
                VK_RSHIFT,
            ]
            .map(|k| unsafe { GetAsyncKeyState(k as i32) < 0 }),
        )
    }
    fn update(&mut self, vk: u16, scan: u16, e0: bool, down: bool) {
        let index = match vk {
            VK_MENU => e0 as usize,
            VK_CONTROL => 2 + e0 as usize,
            VK_SHIFT => 4 + usize::from(scan == 0x36),
            VK_LMENU => 0,
            VK_RMENU => 1,
            VK_LCONTROL => 2,
            VK_RCONTROL => 3,
            VK_LSHIFT => 4,
            VK_RSHIFT => 5,
            _ => return,
        };
        self.0[index] = down;
    }
    fn matches(&self, vk: u16, hot: Hot) -> bool {
        hot.key == vk as u32
            && self
                .0
                .chunks_exact(2)
                .enumerate()
                .all(|(i, pair)| hot.native_modifiers & (1 << i) == 0 || pair[0] || pair[1])
    }
}
fn modifiers() -> u32 {
    unsafe {
        [(VK_MENU, 1), (VK_CONTROL, 2), (VK_SHIFT, 4)]
            .into_iter()
            .filter(|(v, _)| GetAsyncKeyState(*v as i32) < 0)
            .map(|(_, m)| m)
            .sum()
    }
}
#[derive(Clone, Copy)]
pub struct Options {
    pub relative: bool,
    pub restore: bool,
    pub looping: bool,
    pub speed: f64,
    pub scale: f64,
}
impl Options {
    pub const CLICKER: Self = Self {
        relative: true,
        restore: false,
        looping: true,
        speed: 1.,
        scale: 1.,
    };
}
fn scaled(delta: i32, factor: f64, carry: &mut f64) -> i32 {
    if delta == 0 {
        return 0;
    }
    let exact = f64::from(delta) * factor + *carry;
    *carry = exact - exact.round();
    exact.round() as i32
}
fn input(e: &Event, opt: Options, carry: &mut [f64; 2]) -> INPUT {
    let mut i = INPUT::default();
    if e.kind.starts_with("key") {
        i.r#type = INPUT_KEYBOARD;
        let mut f = if e.kind == "key_up" {
            KEYEVENTF_KEYUP
        } else {
            0
        };
        if e.extended.unwrap_or(matches!(
            e.vk,
            33..=40 | 45 | 46 | 91 | 92 | 111 | 163 | 165
        )) {
            f |= KEYEVENTF_EXTENDEDKEY;
        }
        // New captures distinguish E0 keys from their keypad counterparts.
        let physical = e.extended.is_some() && (1..=127).contains(&e.scan_code) && e.vk != 19;
        if physical {
            f |= KEYEVENTF_SCANCODE;
        }
        i.Anonymous.ki = KEYBDINPUT {
            wVk: if physical { 0 } else { e.vk },
            wScan: e.scan_code,
            dwFlags: f,
            ..Default::default()
        };
    } else {
        let mut m = MOUSEINPUT::default();
        match e.kind.as_str() {
            "mouse_move" => {
                m.dwFlags = MOUSEEVENTF_MOVE;
                m.dx = scaled(e.dx, opt.scale, &mut carry[0]);
                m.dy = scaled(e.dy, opt.scale, &mut carry[1]);
            }
            "mouse_wheel" => {
                m.dwFlags = MOUSEEVENTF_WHEEL;
                m.mouseData = e.wheel as u32;
            }
            _ => {
                m.dwFlags = match e.button {
                    1 => MOUSEEVENTF_LEFTDOWN,
                    2 => MOUSEEVENTF_RIGHTDOWN,
                    3 => MOUSEEVENTF_MIDDLEDOWN,
                    _ => {
                        m.mouseData = (e.button - 3) as u32;
                        MOUSEEVENTF_XDOWN
                    }
                };
                if e.kind == "mouse_up" {
                    m.dwFlags *= 2;
                }
            }
        }
        i.Anonymous.mi = m;
    }
    i
}
fn send(i: INPUT) -> bool {
    unsafe { SendInput(1, &i, size_of::<INPUT>() as i32) == 1 }
}
// Limit the higher timer resolution to playback, including early cancellation.
#[link(name = "winmm")]
unsafe extern "system" {
    fn timeBeginPeriod(period: u32) -> u32;
    fn timeEndPeriod(period: u32) -> u32;
}
struct PlaybackTimer(bool);
impl Drop for PlaybackTimer {
    fn drop(&mut self) {
        if self.0 {
            unsafe {
                timeEndPeriod(1);
            }
        }
    }
}
fn play(d: &Doc, opt: Options, stop: &AtomicBool, clicker: bool) -> Result<(), String> {
    let _timer = PlaybackTimer(unsafe { timeBeginPeriod(1) == 0 });
    // Decide once per pair so a cursor move cannot swallow the matching release.
    let mut skip = false;
    play_with(
        d,
        opt,
        stop,
        |i| {
            if clicker {
                let flags = unsafe { i.Anonymous.mi.dwFlags };
                if flags & (MOUSEEVENTF_LEFTDOWN | MOUSEEVENTF_RIGHTDOWN | MOUSEEVENTF_MIDDLEDOWN)
                    != 0
                {
                    let mut pid = 0;
                    let p = cursor();
                    unsafe {
                        GetWindowThreadProcessId(
                            WindowFromPoint(POINT { x: p.x, y: p.y }),
                            &mut pid,
                        );
                    }
                    skip = pid == std::process::id();
                }
                if skip {
                    return true;
                }
            }
            send(i)
        },
        |x, y| unsafe { SetCursorPos(x, y) != 0 },
    )
}
fn play_with(
    d: &Doc,
    opt: Options,
    stop: &AtomicBool,
    mut emit: impl FnMut(INPUT) -> bool,
    mut position: impl FnMut(i32, i32) -> bool,
) -> Result<(), String> {
    if !d.valid() || d.events.is_empty() {
        return Err("Invalid macro".into());
    }
    let mut held = Vec::<Event>::new();
    let mut failed = false;
    loop {
        if stop.load(Acquire) {
            break;
        }
        if opt.restore
            && let Some(p) = &d.start_mouse
        {
            if !position(p.x, p.y) {
                return Err("Could not restore cursor".into());
            }
        }
        let mut carry = [0.; 2];
        let start = Instant::now();
        let wait = |ms: u64| {
            let target = Duration::from_secs_f64(ms as f64 / 1000. / opt.speed);
            while start.elapsed() < target && !stop.load(Acquire) {
                thread::sleep(
                    target
                        .saturating_sub(start.elapsed())
                        .min(Duration::from_millis(3)),
                );
            }
        };
        for e in &d.events {
            wait(e.t);
            if stop.load(Acquire) {
                break;
            }
            if !opt.relative && e.kind.starts_with("mouse_") {
                if !position(e.x, e.y) {
                    failed = true;
                    break;
                }
                if e.kind == "mouse_move" {
                    continue;
                }
            }
            if !emit(input(e, opt, &mut carry)) {
                failed = true;
                break;
            }
            if e.kind.ends_with("_up") || e.kind.ends_with("_down") {
                held.retain(|a| {
                    (a.vk, a.scan_code, a.extended, a.button)
                        != (e.vk, e.scan_code, e.extended, e.button)
                });
                if e.kind.ends_with("_down") {
                    held.push(e.clone())
                }
            }
        }
        if !failed {
            wait(d.duration().max(1));
        }
        for mut e in held.drain(..).rev() {
            e.kind = e.kind.replace("_down", "_up");
            failed |= !emit(input(&e, opt, &mut carry));
        }
        if !opt.looping || failed {
            break;
        }
    }
    if failed {
        Err("Windows blocked playback".into())
    } else {
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn options() -> Options {
        Options {
            relative: true,
            restore: true,
            looping: false,
            speed: 1.,
            scale: 2.,
        }
    }
    #[test]
    fn cancelled_playback_releases_keys() {
        let d = Doc {
            events: vec![
                Event {
                    kind: "key_down".into(),
                    vk: 65,
                    ..Default::default()
                },
                Event {
                    kind: "mouse_down".into(),
                    button: 1,
                    t: 5000,
                    ..Default::default()
                },
            ],
            ..Default::default()
        };
        let stop = AtomicBool::new(false);
        let mut flags = vec![];
        play_with(
            &d,
            options(),
            &stop,
            |i| {
                assert_eq!(i.r#type, INPUT_KEYBOARD);
                flags.push(unsafe { i.Anonymous.ki.dwFlags });
                stop.store(true, Release);
                true
            },
            |_, _| false,
        )
        .unwrap();
        assert_eq!(flags, [0, KEYEVENTF_KEYUP]);
    }
    #[test]
    fn overlapping_shift_cleanup() {
        let d = Doc {
            events: [("key_down", 42), ("key_down", 54), ("key_up", 42)]
                .map(|(k, sc)| Event {
                    kind: k.into(),
                    vk: 16,
                    scan_code: sc,
                    extended: Some(false),
                    ..Default::default()
                })
                .to_vec(),
            ..Default::default()
        };
        let mut sent = vec![];
        play_with(
            &d,
            options(),
            &AtomicBool::new(false),
            |i| {
                let k = unsafe { i.Anonymous.ki };
                sent.push((k.wScan, k.dwFlags & KEYEVENTF_KEYUP != 0));
                true
            },
            |_, _| false,
        )
        .unwrap();
        assert_eq!(sent, [(42, false), (54, false), (42, true), (54, true)]);
    }
    #[test]
    fn queued_stop_preserves_modifier_order() {
        let mut state = PhysicalModifiers::default();
        let stop = Hot {
            key: 121,
            native_modifiers: 2,
        };
        state.update(VK_CONTROL, 29, false, true);
        let matched = state.matches(121, stop);
        state.update(VK_CONTROL, 29, false, false);
        assert!(matched);
        assert!(!state.matches(121, stop));
        state.update(VK_CONTROL, 29, true, true);
        state.update(VK_CONTROL, 29, false, true);
        state.update(VK_CONTROL, 29, false, false);
        assert!(state.matches(121, stop));
    }
    #[test]
    fn fractional_motion() {
        let mut carry = 0.;
        assert_eq!(
            [1, 0, 0, 0, 1].map(|v| scaled(v, 0.5, &mut carry)),
            [1, 0, 0, 0, 0]
        );
        let mut r = 0.;
        assert_eq!((0..10).map(|_| scaled(1, 0.4, &mut r)).sum::<i32>(), 4);
        assert_eq!((0..10).map(|_| scaled(-1, 0.4, &mut r)).sum::<i32>(), -4);
    }
    #[test]
    fn keypad_enter() {
        for ext in [true, false] {
            let e = Event {
                kind: "key_down".into(),
                vk: 13,
                scan_code: 28,
                extended: Some(ext),
                ..Default::default()
            };
            let k = unsafe { input(&e, options(), &mut [0.; 2]).Anonymous.ki };
            assert_eq!(k.dwFlags & KEYEVENTF_EXTENDEDKEY != 0, ext);
            assert_ne!(k.dwFlags & KEYEVENTF_SCANCODE, 0);
        }
    }
    #[test]
    fn absolute_click_and_wheel() {
        let mut positions = vec![];
        let d = Doc {
            events: ["mouse_down", "mouse_up", "mouse_wheel"]
                .into_iter()
                .enumerate()
                .map(|(i, k)| Event {
                    kind: k.into(),
                    x: i as i32,
                    y: -1,
                    button: 1,
                    ..Default::default()
                })
                .collect(),
            ..Default::default()
        };
        play_with(
            &d,
            Options {
                relative: false,
                ..options()
            },
            &AtomicBool::new(false),
            |_| true,
            |x, y| {
                positions.push((x, y));
                true
            },
        )
        .unwrap();
        assert_eq!(positions, [(0, -1), (1, -1), (2, -1)]);
    }
    #[test]
    fn mouse_modes() {
        let d = Doc {
            start_mouse: Some(Pos { x: 10, y: 20 }),
            events: vec![Event {
                kind: "mouse_move".into(),
                dx: -3,
                dy: 4,
                x: 7,
                y: 24,
                ..Default::default()
            }],
            ..Default::default()
        };
        let mut positions = vec![];
        play_with(
            &d,
            Options {
                relative: false,
                ..options()
            },
            &AtomicBool::new(false),
            |_| panic!(),
            |x, y| {
                positions.push((x, y));
                true
            },
        )
        .unwrap();
        assert_eq!(positions, [(10, 20), (7, 24)]);
        let m = unsafe { input(&d.events[0], options(), &mut [0.; 2]).Anonymous.mi };
        assert_eq!((m.dx, m.dy), (-6, 8));
    }
    #[test]
    fn click_loop_stops_with_balanced_buttons() {
        let d = Doc {
            events: ["mouse_down", "mouse_up"]
                .map(|k| Event {
                    kind: k.into(),
                    button: 2,
                    ..Default::default()
                })
                .to_vec(),
            ..Default::default()
        };
        let mut flags = vec![];
        let stop = AtomicBool::new(false);
        play_with(
            &d,
            Options::CLICKER,
            &stop,
            |i| {
                flags.push(unsafe { i.Anonymous.mi.dwFlags });
                if flags.len() == 3 {
                    stop.store(true, Release)
                }
                true
            },
            |_, _| panic!("Autoclicker must not reposition the cursor"),
        )
        .unwrap();
        assert_eq!(
            flags,
            [MOUSEEVENTF_RIGHTDOWN, MOUSEEVENTF_RIGHTUP].repeat(2)
        );
    }
    #[test]
    fn raw_input_registration_and_stop() {
        let e = Engine::new(Settings::default());
        e.tx.send(Command::Record).unwrap();
        e.tx.send(Command::Stop).unwrap();
        loop {
            match e.rx.recv_timeout(Duration::from_secs(3)).unwrap() {
                Notice::Recorded(d) => {
                    assert!(d.valid());
                    assert!(d.start_mouse.is_some());
                    break;
                }
                Notice::Bindings(..) => {}
                _ => panic!("Could not start recorder"),
            }
        }
    }
}
