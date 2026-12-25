//the compiler yearns for the semicolon
use super::*;
mod classic;
use gpui::{Div, FontWeight, WindowControlArea, div, rgb, uniform_list};
const BG: u32 = 0x000000;
const LINE: u32 = 0x242426;
const MUTED: u32 = 0x9c9ca6;
const ACCENT: u32 = 0xe7e7e7;
fn column(c: usize) -> Div {
    let width = [0.15, 0.19, 0.083, 0.083, 0.073, 0.073, 0.115, 0.103, 0.13][c];
    div()
        .w(gpui::relative(width))
        .px_1()
        .truncate()
        .text_size(px(12.))
        .text_color(rgb(MUTED))
        .when(!matches!(c, 1 | 8), |b| {
            b.text_right().font_family("Geist Mono")
        })
}
fn ring(s: gpui::StyleRefinement) -> gpui::StyleRefinement {
    s.border_1().border_color(gpui::rgba(0xffffff66))
}
fn icon(path: &'static str) -> impl IntoElement {
    gpui::svg()
        .text_color(rgb(0xdadade))
        .size(px(15.))
        .flex_none()
        .data(path.as_bytes())
}
macro_rules! glyph {
    ($path:literal) => {
        icon(concat!(r#"<svg xmlns="http://www.w3.org/2000/svg" width="20" height="20" viewBox="0 0 20 20" fill="none" stroke="black" stroke-width="1.65" stroke-linecap="round" stroke-linejoin="round"><path d=""#, $path, r#""/></svg>"#))
    };
}
fn gloss(top: u32, bottom: u32) -> gpui::Background {
    gpui::linear_gradient(
        180.,
        gpui::linear_color_stop(rgb(top), 0.),
        gpui::linear_color_stop(rgb(bottom), 1.),
    )
}
fn top_edge(radius: f32, alpha: u8) -> Div {
    // Clip the rounded inner surface to its first pixel for a straight lower edge.
    div()
        .absolute()
        .top_0()
        .left_0()
        .right_0()
        .h(px(1.))
        .overflow_hidden()
        .child(
            div()
                .absolute()
                .top_0()
                .left_0()
                .right_0()
                .h(px(radius * 2.))
                .rounded(px(radius))
                .bg(gpui::rgba(0xffffff00 | u32::from(alpha))),
        )
}
fn panel() -> Div {
    col()
        .flex_none()
        .rounded(px(10.))
        .border_1()
        .border_color(rgb(0x232325))
        .bg(gpui::linear_gradient(
            180.,
            gpui::linear_color_stop(gpui::rgba(0x141416bf), 0.),
            gpui::linear_color_stop(gpui::rgba(0x0d0d0ebf), 1.),
        ))
        .relative()
        .child(top_edge(9., 18))
        .p_4()
}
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
fn button_glass(hovered: bool) -> gpui::Background {
    let (light, shade) = if hovered {
        (0xffffff13, 0xffffff09)
    } else {
        (0xffffff09, 0xffffff03)
    };
    gpui::linear_gradient(
        180.,
        gpui::linear_color_stop(gpui::rgba(light), 0.),
        gpui::linear_color_stop(gpui::rgba(shade), 1.),
    )
}
// An 8.6% border plus a 5.9% overlay gives the top edge 14% opacity.
fn button(enabled: bool) -> Div {
    row()
        .justify_center()
        .h(px(39.))
        .rounded(px(6.))
        .border_1()
        .text_size(px(13.))
        .when(enabled, |b| {
            b.relative()
                .border_color(gpui::rgba(0xffffff16))
                .bg(button_glass(false))
                .child(top_edge(6., 15).top(px(-1.)).left(px(-1.)).right(px(-1.)))
                .cursor_pointer()
                .hover(|b| b.bg(button_glass(true)))
        })
        .when(!enabled, |b| {
            b.border_color(gpui::rgba(0xffffff12))
                .opacity(0.48)
                .cursor_default()
        })
}
impl Relay {
    fn header(&self, w: &Window, cx: &Context<Self>) -> Div {
        let tiny = w.viewport_size().width < px(530.);
        let mut bar = row()
            .h(px(50.))
            .flex_none()
            .pl(px(10.))
            .bg(gloss(0x18181b, 0x080809))
            .child(
                row().group("traffic").children(
                    [
                        (0xff5f57, 0xe0443e, 0x650000),
                        (0xfebc2e, 0xdea123, 0x805500),
                        (0x28c840, 0x1aab29, 0x006500),
                    ]
                    .into_iter()
                    .enumerate()
                    .map(|(i, (fill, rim, ink))| {
                        let mask: [u8; 6] = match i {
                            0 => [33, 18, 12, 12, 18, 33],
                            1 => [0, 0, 63, 63, 0, 0],
                            _ => [60, 56, 48, 3, 7, 15],
                        };
                        let symbol = col()
                            .opacity(0.)
                            .group_hover("traffic", |b| b.opacity(1.))
                            .children(mask.map(|bits| {
                                row().children((0..6).map(|bit| {
                                    div()
                                        .size(px(1.))
                                        .when(bits & (32 >> bit) != 0, |d| d.bg(rgb(ink)))
                                }))
                            }));
                        row()
                            .id(("caption", i))
                            .w(px(20.))
                            .h(px(24.))
                            .justify_center()
                            .cursor_pointer()
                            .child(
                                row()
                                    .justify_center()
                                    .size(px(12.))
                                    .rounded_full()
                                    .bg(rgb(fill))
                                    .border_1()
                                    .border_color(rgb(rim))
                                    .child(symbol),
                            )
                            .on_click(cx.listener(move |s, _, w, cx| match i {
                                0 => {
                                    cx.notify();
                                    if s.allow_close() {
                                        w.remove_window()
                                    }
                                }
                                1 => w.minimize_window(),
                                _ => w.zoom_window(),
                            }))
                    }),
                ),
            )
            .border_b_1()
            .border_color(rgb(LINE))
            .child(
                div()
                    .ml(px(if tiny { 20. } else { 26. }))
                    .text_size(px(17.))
                    .text_color(rgb(0xf0f0f3))
                    .font_weight(FontWeight::SEMIBOLD)
                    .mr(px(if tiny { 10. } else { 28. }))
                    .window_control_area(WindowControlArea::Drag)
                    .child("Relay"),
            );
        for (i, text) in ["Macro", "Settings"].into_iter().enumerate() {
            let active = self.settings == (i == 1);
            bar = bar.child(
                row()
                    .id(text).tab_index(0).focus_visible(ring)
                    .h(px(34.))
                    .rounded(px(6.))
                    .mr_1()
                    .text_size(px(13.))
                    .px(px(if tiny { 5. } else { 13. }))
                    .when(active, |b| {
                        b.relative()
                            .child(top_edge(5., 32))
                            .bg(gloss(0x2b2b2e, 0x1b1b1d))
                            .border_1()
                            .border_color(rgb(0x38383b))
                    })
                    .cursor_pointer()
                    .text_color(rgb(if active { 0xffffff } else { MUTED }))
                    .hover(|b| b.text_color(rgb(0xffffff)))
                    .gap_2().font_weight(FontWeight::MEDIUM).child(if i==0 {glyph!("M2 10h2m3-5v10m3-13v16m3-12v8m3-4h2")} else {glyph!("M2 6h4m4 0h8M2 14h8m4 0h4M6 6a2 2 0 1 0 4 0a2 2 0 1 0 -4 0M10 14a2 2 0 1 0 4 0a2 2 0 1 0 -4 0")}).child(text)
                    .on_click(cx.listener(move |s, _, _, cx| {
                        if !s.commit(){cx.notify();return;} s.settings = i == 1;
                        s.field = None;
                        s.status.clear();
                        cx.notify()
                    })),
            );
        }
        bar.child(
            div()
                .h_full()
                .flex_1()
                .window_control_area(WindowControlArea::Drag),
        )
    }
    fn action_enabled(&self, i: usize) -> bool {
        let active = self.mode == Mode::Idle;
        match i {
            0 => active || self.mode == Mode::Recording,
            1 | 4 => active && !self.doc.events.is_empty(),
            2 => !active && self.mode != Mode::Stopping,
            3 => active || self.mode == Mode::Clicking,
            _ => active,
        }
    }
    fn action_button(&self, i: usize, cx: &Context<Self>) -> impl IntoElement {
        let active = self.mode == Mode::Idle;
        let enabled = self.action_enabled(i);
        let name = match i {
            0 if self.mode == Mode::Recording => "Stop",
            0 => "Record",
            1 => "Play",
            2 => "Stop all",
            3 if self.mode == Mode::Clicking => "Stop",
            3 => "Autoclicker",
            4 => "Save macro",
            _ => "Load macro",
        };
        let key = self.cfg.hotkeys[ACTIONS[i]].label();
        let mut content = row().gap(px(6.)).font_weight(FontWeight::MEDIUM);
        content = match i {
            0 => content.child(
                div()
                    .size(px(8.))
                    .bg(rgb(0xff4949))
                    .when(self.mode != Mode::Recording, |d| d.rounded_full()),
            ),
            1 => content.child(glyph!("M5 3L16 10L5 17Z")),
            2 => content.child(glyph!("M4 4H16V16H4Z")),
            3 => content.child(glyph!("M3 2L17 10L11 11L14 16L11 18L8 12L4 16Z")),
            4 => content.child(glyph!("M10 2v10m-4-4 4 4 4-4M3 12v4h14v-4")),
            5 => content.child(glyph!("M2 16V4h6l2 2h7v3M2 16l3-7h13l-3 7Z")),
            _ => content,
        };
        content = content.child(name);
        if i < 2 && key.len() <= 5 {
            content = content.child(
                row()
                    .h(px(19.))
                    .min_w(px(24.))
                    .justify_center()
                    .px(px(5.))
                    .font_family("Geist Mono")
                    .text_size(px(11.))
                    .rounded(px(4.))
                    .text_color(rgb(0xcdcdd1))
                    .bg(gpui::rgba(0xffffff12))
                    .child(key.clone()),
            );
        }
        button(enabled)
            .id(ACTIONS[i])
            .when(enabled, |b| b.tab_index(0).focus_visible(ring))
            .flex_1()
            .when(i < 4, |b| b.h(px(50.)))
            .when(i == 2 || i == 3, |b| b.h(px(54.)))
            .when(
                enabled
                    && ((i == 0 && (active || self.mode == Mode::Recording))
                        || (i == 2 && matches!(self.mode, Mode::Playing | Mode::Clicking))),
                |b| b.bg(gloss(0x303033, 0x202023)).border_color(rgb(0x404044)),
            )
            .child(
                col()
                    .items_center()
                    .child(content)
                    .when(i == 2 || (i < 2 && key.len() > 5), |b| {
                        b.child(
                            label(key.clone())
                                .font_family("Geist Mono")
                                .text_size(px(if key.len() > 20 { 8. } else { 11. })),
                        )
                    })
                    .when(i == 3, |b| {
                        b.child(
                            label(format!(
                                "{} · {} ms  {}",
                                self.mouse(),
                                self.cfg.click_interval_ms,
                                if key.len() <= 5 { &key } else { "" }
                            ))
                            .text_size(px(11.)),
                        )
                    }),
            )
            .when(enabled, |b| {
                b.on_click(cx.listener(move |s, _, _, cx| {
                    s.action(i);
                    cx.notify()
                }))
            })
    }
    fn toggle_option(&mut self, i: usize, value: bool, w: &mut Window, cx: &mut Context<Self>) {
        cx.notify();
        if !self.commit() {
            return;
        }
        match i {
            0 => self.opt.relative = !value,
            1 => self.opt.restore = !value,
            2 => self.opt.looping = !value,
            3 => {
                self.cfg.compact_mode = !value;
                w.resize(size(
                    px(if value { 960. } else { 440. }),
                    px(self.cfg.window_height()),
                ));
            }
            4 => self.cfg.show_events_table = !value,
            5 => {
                let old_height = px(self.cfg.window_height());
                self.cfg.experimental_design = !value;
                let bounds = w.viewport_size();
                if !w.is_maximized() && bounds.height == old_height {
                    w.resize(size(bounds.width, px(self.cfg.window_height())));
                }
                self.focus.focus(w, cx);
            }
            _ => return,
        }
        if i >= 3 {
            self.persist()
        }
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
            .tab_index(0)
            .focus_visible(ring)
            .h(px(34.))
            .justify_between()
            .text_size(px(13.))
            .cursor_pointer()
            .child(text)
            .child(
                row()
                    .w(px(29.))
                    .h(px(16.))
                    .px(px(3.))
                    .rounded_full()
                    .bg(if value {
                        gloss(0xe5e5e5, 0xd1d1d1)
                    } else {
                        gloss(0x303034, 0x36363b)
                    })
                    .when(value, |b| b.justify_end())
                    .child(div().size(px(10.)).rounded_full().bg(rgb(if value {
                        0x151515
                    } else {
                        0xd0d0d0
                    }))),
            )
            .on_click(cx.listener(move |s, _, w, cx| {
                s.toggle_option(i, value, w, cx);
            }))
    }
    fn entry(&self) -> Div {
        let r = self.selection();
        row()
            .overflow_hidden()
            .child(self.buf[..r.start].to_owned())
            .child(
                div()
                    .bg(rgb(0x495163))
                    .child(self.buf[r.clone()].to_owned()),
            )
            .when(r.is_empty(), |b| {
                b.child(div().w(px(1.)).h(px(14.)).bg(rgb(ACCENT)))
            })
            .child(self.buf[r.end..].to_owned())
    }
    fn blur(&mut self, _: &gpui::MouseDownEvent, _: &mut Window, cx: &mut Context<Self>) {
        self.commit();
        cx.notify();
    }
    fn field(&self, name: &'static str, f: Field, v: String, cx: &Context<Self>) -> Div {
        let active = self.field == Some(f);
        col().flex_1().gap_1().child(label(name)).child(
            row()
                .id(name)
                .text_size(px(13.))
                .when(self.mode == Mode::Idle, |b| {
                    b.tab_index(0).focus_visible(ring).cursor_pointer()
                })
                .when(self.mode != Mode::Idle, |b| b.opacity(0.45))
                .px_2()
                .h(px(32.))
                .rounded(px(6.))
                .border_1()
                .border_color(rgb(if active && self.invalid {
                    0xfd6868
                } else if active {
                    ACCENT
                } else {
                    0x303034
                }))
                .bg(button_glass(false))
                .when(active, |b| {
                    b.on_mouse_down_out(cx.listener(Self::blur))
                        .child(self.entry())
                })
                .when(!active, |b| b.child(v))
                .on_click(cx.listener(move |s, _, _, cx| {
                    s.edit(f);
                    cx.notify()
                })),
        )
    }
    fn side(&self, cx: &Context<Self>) -> impl IntoElement {
        let recording = self.mode == Mode::Recording;
        col()
            .id("sidebar")
            .overflow_y_scroll()
            .size_full()
            .bg(gloss(0x0c0c0d, 0x020203))
            .p(px(16.))
            .gap_3()
            .child(
                panel()
                    .p_3()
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
                    ),
            )
            .child(
                panel()
                    .gap_2()
                    .child(title("Playback"))
                    .child(
                        col()
                            .child(self.check(0, "Relative mouse movement", self.opt.relative, cx))
                            .child(self.check(1, "Restore cursor position", self.opt.restore, cx))
                            .child(self.check(2, "Loop playback", self.opt.looping, cx)),
                    )
                    .child(
                        row()
                            .gap_3()
                            .child(self.field(
                                "Speed",
                                Field::Speed,
                                format!("{:.2}×", self.opt.speed),
                                cx,
                            ))
                            .child(self.field(
                                "Mouse distance",
                                Field::Scale,
                                format!("{:.2}×", self.opt.scale),
                                cx,
                            )),
                    ),
            )
            .child(
                panel()
                    .gap_3()
                    .child(title("Macro file"))
                    .child(
                        row()
                            .gap_3()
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
                                .map(|n| {
                                    if self.dirty {
                                        format!("{n} · Edited")
                                    } else {
                                        n
                                    }
                                })
                                .unwrap_or_else(|| {
                                    if self.dirty {
                                        "Unsaved recording".into()
                                    } else {
                                        "No file loaded".into()
                                    }
                                })
                        })
                        .truncate(),
                    ),
            )
    }
    fn mouse(&self) -> &'static str {
        ["", "Left", "Right", "Middle"][self.cfg.click_button as usize]
    }
    fn preferences(&self, w: &Window, cx: &Context<Self>) -> impl IntoElement {
        let stacked = w.viewport_size().width < px(740.);
        let left = col()
            .when(!stacked, |b| b.flex_1())
            .gap_4()
            .child(
                panel()
                    .gap_4()
                    .child(title("Layout"))
                    .child(self.check(5, "Experimental design", self.cfg.experimental_design, cx))
                    .child(
                        col()
                            .gap_1()
                            .child(self.check(3, "Compact mode", self.cfg.compact_mode, cx))
                            .child(label("Keep controls visible and hide the event table.")),
                    )
                    .child(
                        col()
                            .gap_1()
                            .child(self.check(
                                4,
                                "Show events table",
                                self.cfg.show_events_table,
                                cx,
                            ))
                            .child(label("Review and edit events in the standard window.")),
                    ),
            )
            .child(
                panel()
                    .gap_3()
                    .child(title("Autoclicker"))
                    .child(self.field(
                        "Click interval (ms)",
                        Field::Interval,
                        self.cfg.click_interval_ms.to_string(),
                        cx,
                    ))
                    .child(
                        col().gap_1().child(label("Mouse button")).child(
                            row().gap_1().children(
                                ["Left", "Right", "Middle"].into_iter().enumerate().map(
                                    |(i, name)| {
                                        let which = i as i32 + 1;
                                        button(true)
                                            .id(("mouse", i))
                                            .tab_index(0)
                                            .focus_visible(ring)
                                            .flex_1()
                                            .h(px(32.))
                                            .when(self.cfg.click_button == which, |b| {
                                                b.bg(gloss(0x39393d, 0x242428))
                                                    .border_color(rgb(0x55555b))
                                            })
                                            .when(self.cfg.click_button != which, |b| {
                                                b.text_color(rgb(MUTED))
                                            })
                                            .child(name)
                                            .on_click(cx.listener(move |s, _, _, cx| {
                                                if s.commit() {
                                                    s.cfg.click_button = which;
                                                    s.persist();
                                                }
                                                cx.notify()
                                            }))
                                    },
                                ),
                            ),
                        ),
                    )
                    .child(label("Changes apply the next time you start clicking.")),
            );
        let mut right = panel()
            .when(!stacked, |b| b.flex_1())
            .gap_3()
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
                    .h(px(42.))
                    .text_size(px(13.))
                    .justify_between()
                    .border_t_1()
                    .border_color(rgb(LINE))
                    .child(name)
                    .child(
                        button(self.mode == Mode::Idle)
                            .id(("hot", i))
                            .h(px(28.))
                            .min_w(px(64.))
                            .px_3()
                            .when(self.mode == Mode::Idle, |b| {
                                b.tab_index(0).focus_visible(ring)
                            })
                            .when(self.field == Some(f), |b| {
                                b.on_mouse_down_out(cx.listener(Self::blur))
                            })
                            .font_family("Geist Mono")
                            .child(if self.field == Some(f) {
                                "Press shortcut…".into()
                            } else {
                                self.cfg.hotkeys[ACTIONS[i]].label()
                            })
                            .on_click(cx.listener(move |s, _, _, cx| {
                                if s.mode == Mode::Idle && s.commit() {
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
            .p(px(22.))
            .gap_4()
            .child(title("Settings").text_size(px(19.)))
            .child(
                div()
                    .flex()
                    .flex_none()
                    .when(stacked, |b| b.flex_col())
                    .gap(px(20.))
                    .child(left)
                    .child(right),
            )
    }
    fn events(&self, cx: &Context<Self>) -> Div {
        let n = self.doc.events.len();
        let pane = col()
            .flex_1()
            .h_full()
            .px_5()
            .border_l_1()
            .border_color(rgb(LINE))
            .child(
                row()
                    .h(px(60.))
                    .flex_none()
                    .border_b_1()
                    .border_color(rgb(LINE))
                    .justify_between()
                    .child(row().gap_2().child(title("Recorded events")).when(
                        n > 0 && self.mode != Mode::Recording,
                        |b| {
                            b.child(
                                label(n.to_string())
                                    .px_2()
                                    .rounded_full()
                                    .bg(rgb(0x202020))
                                    .text_color(rgb(ACCENT)),
                            )
                        },
                    ))
                    .when(n > 0 && self.mode == Mode::Idle, |b| {
                        b.child(
                            button(true)
                                .id("edit")
                                .tab_index(0)
                                .focus_visible(ring)
                                .h(px(28.))
                                .px_2()
                                .child(if self.editing {
                                    "Done editing"
                                } else {
                                    "Edit events"
                                })
                                .on_click(cx.listener(|s, _, _, cx| {
                                    if s.mode == Mode::Idle && s.commit() {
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
                    .child(
                        row()
                            .gap_1()
                            .justify_center()
                            .size(px(56.))
                            .children([7., 15., 29., 18., 36., 22., 12., 6.].map(|h| {
                                div().w(px(2.)).h(px(h)).rounded_full().bg(rgb(0x8a8a92))
                            })),
                    )
                    .child(
                        title(if self.mode == Mode::Recording {
                            "Recording…"
                        } else {
                            "No events recorded"
                        })
                        .text_size(px(17.)),
                    )
                    .child(label(if self.mode == Mode::Recording {
                        "Stop recording to review your events."
                    } else {
                        "Record a macro or load a file to review its events."
                    })),
            );
        }
        pane.child(
            row().bg(rgb(0x111113)).h(px(34.)).children(
                [
                    "Time (ms)",
                    "Event",
                    "X",
                    "Y",
                    "dX",
                    "dY",
                    "Button",
                    "Wheel",
                    "Key",
                ]
                .into_iter()
                .enumerate()
                .map(|(c, name)| column(c).child(name)),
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
                                .border_color(rgb(0x18181a));
                            for (c, v) in [
                                e.t.to_string(),
                                match e.kind.as_str() {
                                    "mouse_move" => "Move",
                                    "mouse_down" => "Mouse down",
                                    "mouse_up" => "Mouse up",
                                    "mouse_wheel" => "Wheel",
                                    "key_down" => "Key down",
                                    _ => "Key up",
                                }
                                .into(),
                                e.x.to_string(),
                                e.y.to_string(),
                                e.dx.to_string(),
                                e.dy.to_string(),
                                match e.button {
                                    1 => "Left".into(),
                                    2 => "Right".into(),
                                    3 => "Middle".into(),
                                    v => v.to_string(),
                                },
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
                                    column(c)
                                        .id(("cell", i * 9 + c))
                                        .when(!relevant, |b| b.text_color(rgb(0x4a4a50)))
                                        .when(s.field == Some(f), |b| {
                                            b.on_mouse_down_out(cx.listener(Self::blur))
                                                .border_1()
                                                .border_color(rgb(if s.invalid {
                                                    0xfd6868
                                                } else {
                                                    ACCENT
                                                }))
                                                .child(s.entry())
                                        })
                                        .when(s.field != Some(f), |b| {
                                            b.child(if relevant { v } else { "–".into() })
                                        })
                                        .when(s.editing && relevant && c != 1, |b| {
                                            b.tab_index(0)
                                                .focus_visible(ring)
                                                .cursor_pointer()
                                                .text_color(rgb(ACCENT))
                                                .on_click(cx.listener(move |s, _, _, cx| {
                                                    s.edit(f);
                                                    cx.notify()
                                                }))
                                        }),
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
        if let Some(pending) = &self.pending {
            let action = match pending {
                Pending::Close => "Discard and close",
                Pending::Record => "Discard and record",
                Pending::Load(_, _) => "Discard and load",
            };
            if w.focused(cx).is_none() {
                self.focus.focus(w, cx);
            }
            return col()
                .size_full()
                .bg(rgb(BG))
                .font_family("Geist")
                .text_color(rgb(ACCENT))
                .track_focus(&self.focus)
                .capture_key_down(cx.listener(Self::key))
                .items_center()
                .justify_center()
                .child(
                    panel()
                        .w(px(364.))
                        .gap_3()
                        .child(title("Discard unsaved changes?"))
                        .child(label("Cancel to keep this macro and save it first."))
                        .child(
                            row()
                                .gap_2()
                                .child(
                                    button(true)
                                        .id("cancel")
                                        .tab_index(0)
                                        .focus_visible(ring)
                                        .px_3()
                                        .child("Cancel")
                                        .on_click(cx.listener(|s, _, w, cx| {
                                            s.pending = None;
                                            s.focus.focus(w, cx);
                                            cx.notify()
                                        })),
                                )
                                .child(
                                    button(true)
                                        .id("discard")
                                        .tab_index(0)
                                        .focus_visible(ring)
                                        .px_3()
                                        .child(action)
                                        .on_click(cx.listener(|s, _, w, cx| {
                                            s.focus.focus(w, cx);
                                            s.confirm(w);
                                            cx.notify()
                                        })),
                                ),
                        ),
                )
                .into_any_element();
        }
        if w.focused(cx).is_none() {
            self.focus.focus(w, cx);
        }
        if !self.cfg.experimental_design {
            return self.classic_view(w, cx).into_any_element();
        }
        let state = match self.mode {
            Mode::Idle => "Idle",
            Mode::Recording => "Recording",
            Mode::Playing => "Playing",
            Mode::Clicking => "Clicking",
            Mode::Stopping => "Stopping",
        };
        let recording = self.mode == Mode::Recording;
        let duration = if recording {
            self.start.elapsed().as_secs_f64()
        } else {
            self.doc.duration() as f64 / 1000.
        };
        let show = self.cfg.show_events_table
            && !self.cfg.compact_mode
            && w.viewport_size().width >= px(760.);
        let body = if self.settings {
            self.preferences(w, cx).into_any_element()
        } else {
            row()
                .size_full()
                .child(
                    div()
                        .h_full()
                        .when(show, |b| b.w(px(348.)).flex_none())
                        .when(!show, |b| b.flex_1())
                        .child(self.side(cx)),
                )
                .when(show, |b| b.child(self.events(cx)))
                .into_any_element()
        };
        col()
            .size_full()
            .track_focus(&self.focus)
            .capture_key_down(cx.listener(Self::key))
            .bg(gloss(0x09090a, BG))
            .text_color(rgb(0xededf3))
            .font_family("Geist")
            .text_size(px(14.))
            .child(self.header(w, cx))
            .child(div().flex_1().min_h_0().child(body))
            .child(
                row()
                    .h(px(34.))
                    .flex_none()
                    .border_t_1()
                    .border_color(rgb(LINE))
                    .px_4()
                    .gap_2()
                    .child(div().size(px(6.)).rounded_full().bg(rgb(match self.mode {
                        Mode::Idle => 0x888e99,
                        Mode::Recording => 0xff4949,
                        Mode::Playing | Mode::Clicking => 0x91dcb2,
                        _ => ACCENT,
                    })))
                    .child(label(state).text_size(px(12.)))
                    .child(
                        label(if self.status.is_empty() {
                            self.warning.clone()
                        } else {
                            self.status.clone()
                        })
                        .text_size(px(12.))
                        .flex_1()
                        .min_w_0()
                        .truncate(),
                    )
                    .when(
                        w.viewport_size().width >= px(600.)
                            || (self.status.is_empty() && self.warning.is_empty()),
                        |b| {
                            b.child(
                                label(if recording {
                                    format!("{duration:.2} s elapsed")
                                } else {
                                    let n = self.doc.events.len();
                                    format!(
                                        "{n} {}  /  {duration:.2} s",
                                        if n == 1 { "event" } else { "events" }
                                    )
                                })
                                .text_size(px(12.))
                                .font_family("Geist Mono"),
                            )
                        },
                    ),
            )
            .into_any_element()
    }
}
