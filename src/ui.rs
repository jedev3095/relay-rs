//the compiler yearns for the semicolon
use super::*;
use gpui::{Div, FontWeight, WindowControlArea, div, rgb, uniform_list};
const BG: u32 = 0x191b1e;
const LINE: u32 = 0x36393f;
const MUTED: u32 = 0xbac0ca;
const BLUE: u32 = 0x98bcef;
fn row() -> Div {
    div().flex().flex_row().items_center()
}
fn col() -> Div {
    div().flex().flex_col()
}
fn label(s: impl Into<String>) -> Div {
    div()
        .text_size(px(13.))
        .text_color(rgb(MUTED))
        .child(s.into())
}
fn title(s: &'static str) -> Div {
    div().font_weight(FontWeight::SEMIBOLD).child(s)
}
fn button() -> Div {
    row()
        .justify_center()
        .h(px(35.))
        .rounded(px(4.))
        .border_1()
        .border_color(rgb(0x42464e))
        .bg(rgb(0x292c31))
        .text_size(px(13.))
        .cursor_pointer()
        .hover(|b| b.bg(rgb(0x393d44)))
}
impl Relay {
    fn header(&self, w: &Window, cx: &Context<Self>) -> Div {
        let tiny = w.viewport_size().width < px(530.);
        let mut bar = row()
            .h(px(54.))
            .flex_none()
            .pl(px(18.))
            .bg(rgb(0x202226))
            .border_b_1()
            .border_color(rgb(LINE))
            .child(
                div()
                    .text_size(px(19.))
                    .font_weight(FontWeight::SEMIBOLD)
                    .mr(px(if tiny { 10. } else { 28. }))
                    .child("relay"),
            );
        for (i, text) in ["Macro", "Settings"].into_iter().enumerate() {
            let active = self.settings == (i == 1);
            bar = bar.child(
                row()
                    .id(text)
                    .h_full()
                    .px(px(if tiny { 6. } else { 13. }))
                    .border_b_2()
                    .border_color(rgb(if active { BLUE } else { 0x202226 }))
                    .cursor_pointer()
                    .text_color(rgb(if active { 0xffffff } else { MUTED }))
                    .hover(|b| b.text_color(rgb(0xffffff)))
                    .child(text)
                    .on_click(cx.listener(move |s, _, _, cx| {
                        s.settings = i == 1;
                        s.field = None;
                        s.status.clear();
                        cx.notify()
                    })),
            );
        }
        let state = match self.mode {
            Mode::Idle => "Idle",
            Mode::Recording => "Recording",
            Mode::Playing => "Playing",
            Mode::Clicking => "Clicking",
            Mode::Stopping => "Stopping",
        };
        bar = bar
            .child(
                div()
                    .h_full()
                    .flex_1()
                    .window_control_area(WindowControlArea::Drag),
            )
            .when(!tiny || self.mode != Mode::Idle, |b| {
                b.child(
                    row()
                        .gap_1()
                        .mr_2()
                        .child(div().size(px(6.)).rounded_full().bg(rgb(match self.mode {
                            Mode::Idle => 0x888e99,
                            Mode::Recording => 0xef757d,
                            _ => BLUE,
                        })))
                        .child(label(state)),
                )
            });
        for (i, text) in ["−", if w.is_maximized() { "❐" } else { "□" }, "×"]
            .into_iter()
            .enumerate()
        {
            bar = bar.child(
                row()
                    .id(("caption", i))
                    .h_full()
                    .w(px(if tiny { 32. } else { 46. }))
                    .justify_center()
                    .text_size(px(18.))
                    .hover(move |b| b.bg(rgb(if i == 2 { 0xc42b1c } else { 0x35383e })))
                    .child(text)
                    .on_click(cx.listener(move |_, _, w, _| match i {
                        0 => w.minimize_window(),
                        1 => w.zoom_window(),
                        _ => w.remove_window(),
                    })),
            );
        }
        bar
    }
    fn action_button(&self, i: usize, cx: &Context<Self>) -> impl IntoElement {
        let active = self.mode == Mode::Idle;
        let enabled = match i {
            0 => active || self.mode == Mode::Recording,
            1 | 4 => active && !self.doc.events.is_empty(),
            2 => !active,
            3 => active || self.mode == Mode::Clicking,
            _ => active,
        };
        let name = match i {
            0 if self.mode == Mode::Recording => "■  Finish",
            0 => "●  Record",
            1 => "▶  Play",
            2 => "■  Stop all",
            3 if self.mode == Mode::Clicking => "Stop clicking",
            3 => "Autoclicker",
            4 => "Save macro",
            _ => "Load macro",
        };
        let key = self.cfg.hotkeys[ACTIONS[i]].label();
        button()
            .id(ACTIONS[i])
            .flex_1()
            .gap_1()
            .when(i == 0, |b| {
                b.bg(rgb(if active { 0x993b47 } else { 0x702331 }))
                    .border_color(rgb(0xc65a69))
            })
            .child(name)
            .when(i < 4 && key.len() <= 5, |b| {
                b.child(div().text_size(px(12.)).opacity(0.82).child(key))
            })
            .when(!enabled, |b| b.opacity(0.48).cursor_default())
            .when(enabled, |b| {
                b.on_click(cx.listener(move |s, _, _, cx| {
                    s.action(i);
                    cx.notify()
                }))
            })
    }
    fn check(
        &self,
        i: usize,
        text: &'static str,
        value: bool,
        cx: &Context<Self>,
    ) -> impl IntoElement {
        row()
            .id(("check", i))
            .h(px(29.))
            .gap_2()
            .cursor_pointer()
            .child(
                row()
                    .justify_center()
                    .size(px(14.))
                    .rounded(px(2.))
                    .border_1()
                    .border_color(rgb(if value { BLUE } else { 0x70757e }))
                    .bg(rgb(if value { BLUE } else { 0x24262a }))
                    .text_color(rgb(BG))
                    .text_size(px(12.))
                    .child(if value { "✔" } else { "" }),
            )
            .child(text)
            .on_click(cx.listener(move |s, _, w, cx| {
                match i {
                    0 => s.opt.relative = !value,
                    1 => s.opt.restore = !value,
                    2 => s.opt.looping = !value,
                    3 => {
                        s.cfg.compact_mode = !value;
                        w.resize(size(px(if value { 960. } else { 440. }), px(580.)));
                    }
                    _ => s.cfg.show_events_table = !value,
                }
                if i >= 3 {
                    s.persist()
                }
                cx.notify()
            }))
    }
    fn field(&self, name: &'static str, f: Field, v: String, cx: &Context<Self>) -> Div {
        let active = self.field == Some(f);
        col().flex_1().gap_1().child(label(name)).child(
            row()
                .id(name)
                .px_2()
                .h(px(32.))
                .rounded(px(4.))
                .border_1()
                .border_color(rgb(if active { BLUE } else { 0x474c54 }))
                .bg(rgb(0x1c1e22))
                .cursor_pointer()
                .child(if active {
                    format!("{}│", self.buf)
                } else {
                    v
                })
                .on_click(cx.listener(move |s, _, _, cx| {
                    s.edit(f);
                    cx.notify()
                })),
        )
    }
    fn side(&self, cx: &Context<Self>) -> impl IntoElement {
        let recording = self.mode == Mode::Recording;
        let duration = if recording {
            self.start.elapsed().as_secs_f64()
        } else {
            self.doc.duration() as f64 / 1000.
        };
        col()
            .id("sidebar")
            .overflow_y_scroll()
            .size_full()
            .p(px(16.))
            .gap_2()
            .child(
                row()
                    .gap_2()
                    .child(self.action_button(0, cx))
                    .child(self.action_button(1, cx)),
            )
            .child(
                row()
                    .gap_2()
                    .child(self.action_button(2, cx))
                    .child(self.action_button(3, cx)),
            )
            .child(
                label(format!(
                    "{} click every {} ms",
                    self.mouse(),
                    self.cfg.click_interval_ms
                ))
                .text_right(),
            )
            .child(title("Playback").mt_1())
            .child(
                col()
                    .child(self.check(0, "Relative mouse movement", self.opt.relative, cx))
                    .child(self.check(1, "Restore cursor position", self.opt.restore, cx))
                    .child(self.check(2, "Loop playback", self.opt.looping, cx)),
            )
            .child(
                row()
                    .gap_3()
                    .child(self.field("Speed", Field::Speed, format!("{:.2}×", self.opt.speed), cx))
                    .child(self.field(
                        "Mouse distance",
                        Field::Scale,
                        format!("{:.2}×", self.opt.scale),
                        cx,
                    )),
            )
            .child(
                title("Macro file")
                    .mt_2()
                    .pt_3()
                    .border_t_1()
                    .border_color(rgb(LINE)),
            )
            .child(
                row()
                    .gap_2()
                    .child(self.action_button(5, cx))
                    .child(self.action_button(4, cx)),
            )
            .child(
                label(if recording {
                    "Recording…".into()
                } else {
                    self.path
                        .as_ref()
                        .and_then(|p| p.file_name())
                        .map(|s| s.to_string_lossy().into_owned())
                        .unwrap_or("No file loaded".into())
                })
                .truncate(),
            )
            .child(label(if recording {
                format!("{duration:.2}s elapsed")
            } else {
                format!(
                    "{} events      {duration:.2}s duration",
                    self.doc.events.len()
                )
            }))
    }
    fn mouse(&self) -> &'static str {
        ["", "Left", "Right", "Middle"][self.cfg.click_button as usize]
    }
    fn preferences(&self, w: &Window, cx: &Context<Self>) -> impl IntoElement {
        let left = col()
            .flex_1()
            .gap_2()
            .child(title("Layout"))
            .child(label("Adjust how much of Relay stays on screen."))
            .child(self.check(3, "Compact mode", self.cfg.compact_mode, cx))
            .child(label("Smaller window with the main controls. Hides the events table.").pl_6())
            .child(self.check(4, "Show events table", self.cfg.show_events_table, cx))
            .child(label("Show recorded events and the editor in the standard window.").pl_6())
            .child(
                title("Autoclicker")
                    .mt_4()
                    .pt_4()
                    .border_t_1()
                    .border_color(rgb(LINE)),
            )
            .child(label("Applies the next time the autoclicker starts."))
            .child(
                row()
                    .gap_3()
                    .mt_2()
                    .child(self.field(
                        "Click interval (ms)",
                        Field::Interval,
                        self.cfg.click_interval_ms.to_string(),
                        cx,
                    ))
                    .child(
                        col().flex_1().gap_1().child(label("Mouse button")).child(
                            button()
                                .id("mouse")
                                .h(px(32.))
                                .child(format!("{}   ▾", self.mouse()))
                                .on_click(cx.listener(|s, _, _, cx| {
                                    s.cfg.click_button = s.cfg.click_button % 3 + 1;
                                    s.persist();
                                    cx.notify()
                                })),
                        ),
                    ),
            );
        let mut right = col()
            .flex_1()
            .gap_2()
            .child(title("Global hotkeys"))
            .child(label("Click a shortcut, then press your keys. Esc cancels.").mb_2());
        for (i, name) in [
            "Record / stop",
            "Play",
            "Stop all",
            "Autoclicker",
            "Save macro",
            "Load macro",
        ]
        .into_iter()
        .enumerate()
        {
            let f = Field::Bind(i);
            right = right.child(
                row()
                    .h(px(40.))
                    .justify_between()
                    .border_t_1()
                    .border_color(rgb(LINE))
                    .child(name)
                    .child(
                        button()
                            .id(("hot", i))
                            .h(px(30.))
                            .w(px(172.))
                            .font_family("Consolas")
                            .child(if self.field == Some(f) {
                                "Press shortcut…".into()
                            } else {
                                self.cfg.hotkeys[ACTIONS[i]].label()
                            })
                            .on_click(cx.listener(move |s, _, _, cx| {
                                if s.mode == Mode::Idle {
                                    s.field = Some(f);
                                    s.status = "Press shortcut or Esc".into();
                                    cx.notify()
                                }
                            })),
                    ),
            );
        }
        col()
            .id("settings")
            .size_full()
            .overflow_y_scroll()
            .p(px(26.))
            .child(
                div()
                    .flex()
                    .when(w.viewport_size().width < px(700.), |b| b.flex_col())
                    .gap(px(38.))
                    .child(left)
                    .child(right),
            )
    }
    fn events(&self, cx: &Context<Self>) -> Div {
        let n = self.doc.events.len();
        let mut pane = col()
            .flex_1()
            .h_full()
            .px_4()
            .border_l_1()
            .border_color(rgb(LINE))
            .child(
                row()
                    .h(px(52.))
                    .flex_none()
                    .border_b_1()
                    .border_color(rgb(LINE))
                    .justify_between()
                    .child(title("Recorded events"))
                    .when(n > 0, |b| {
                        b.child(
                            button()
                                .id("edit")
                                .h(px(28.))
                                .px_2()
                                .child(if self.editing {
                                    "Done editing"
                                } else {
                                    "Edit events"
                                })
                                .on_click(cx.listener(|s, _, _, cx| {
                                    if s.mode == Mode::Idle {
                                        s.editing = !s.editing;
                                        s.field = None;
                                        s.status.clear();
                                        cx.notify()
                                    }
                                })),
                        )
                    }),
            );
        if n == 0 || self.mode == Mode::Recording {
            return pane.child(
                col()
                    .flex_1()
                    .items_center()
                    .justify_center()
                    .pb_8()
                    .gap_2()
                    .child(label("▤").text_size(px(32.)))
                    .child(title(if self.mode == Mode::Recording {
                        "Recording…"
                    } else {
                        "No events recorded"
                    }))
                    .child(label(if self.mode == Mode::Recording {
                        "Stop recording to review your events."
                    } else {
                        "Record a macro or load a saved file to see its events."
                    })),
            );
        }
        pane = pane.child(
            label(if self.guide {
                "Time in ms · X/Y position · Δ movement · Buttons 1 left, 2 right, 3 middle"
            } else {
                "▸ Column guide"
            })
            .id("guide")
            .py_2()
            .cursor_pointer()
            .on_click(cx.listener(|s, _, _, cx| {
                s.guide = !s.guide;
                cx.notify()
            })),
        );
        pane.child(
            row().bg(rgb(0x23262b)).h(px(32.)).children(
                [
                    "Time", "Event", "X", "Y", "Δ X", "Δ Y", "Button", "Wheel", "Key",
                ]
                .map(|s| label(s).flex_1().text_center()),
            ),
        )
        .child(
            uniform_list(
                "events",
                n,
                cx.processor(|s, range: std::ops::Range<usize>, _, cx| {
                    range
                        .map(|i| {
                            let e = &s.doc.events[i];
                            let mouse = e.kind.starts_with("mouse");
                            let movement = e.kind == "mouse_move";
                            let mut r = row()
                                .w_full()
                                .h(px(30.))
                                .border_b_1()
                                .border_color(rgb(LINE));
                            for (c, v) in [
                                e.t.to_string(),
                                e.kind.replace("mouse_", "").replace("key_", "Key "),
                                e.x.to_string(),
                                e.y.to_string(),
                                e.dx.to_string(),
                                e.dy.to_string(),
                                e.button.to_string(),
                                e.wheel.to_string(),
                                key_name(e.vk as u32),
                            ]
                            .into_iter()
                            .enumerate()
                            {
                                let relevant = match c {
                                    2 | 3 => mouse,
                                    4 | 5 => movement,
                                    6 => e.button != 0,
                                    7 => e.kind == "mouse_wheel",
                                    8 => !mouse,
                                    _ => true,
                                };
                                let f = Field::Cell(i, c);
                                r = r.child(
                                    label(if s.field == Some(f) {
                                        format!("{}│", s.buf)
                                    } else if relevant {
                                        v
                                    } else {
                                        "–".into()
                                    })
                                    .id(("cell", i * 9 + c))
                                    .flex_1()
                                    .truncate()
                                    .text_center()
                                    .when(
                                        s.editing && relevant && c != 1,
                                        |b| {
                                            b.cursor_pointer().text_color(rgb(BLUE)).on_click(
                                                cx.listener(move |s, _, _, cx| {
                                                    s.edit(f);
                                                    cx.notify()
                                                }),
                                            )
                                        },
                                    ),
                                );
                            }
                            r
                        })
                        .collect()
                }),
            )
            .flex_1()
            .size_full(),
        )
    }
}
impl Render for Relay {
    fn render(&mut self, w: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let show = self.cfg.show_events_table
            && !self.cfg.compact_mode
            && w.viewport_size().width >= px(720.);
        let body = if self.settings {
            self.preferences(w, cx).into_any_element()
        } else {
            row()
                .size_full()
                .child(
                    div()
                        .h_full()
                        .when(show, |b| b.w(px(278.)).flex_none())
                        .when(!show, |b| b.flex_1())
                        .child(self.side(cx)),
                )
                .when(show, |b| b.child(self.events(cx)))
                .into_any_element()
        };
        col()
            .size_full()
            .track_focus(&self.focus)
            .on_key_down(cx.listener(Self::key))
            .bg(rgb(BG))
            .text_color(rgb(0xe5e7eb))
            .font_family("Segoe UI")
            .text_size(px(14.))
            .child(self.header(w, cx))
            .child(div().flex_1().min_h_0().child(body))
            .child(
                row()
                    .h(px(28.))
                    .flex_none()
                    .border_t_1()
                    .border_color(rgb(LINE))
                    .px_4()
                    .child(
                        label(if self.status.is_empty() {
                            self.warning.clone()
                        } else {
                            self.status.clone()
                        })
                        .truncate(),
                    ),
            )
    }
}
