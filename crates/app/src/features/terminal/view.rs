//! The pane view of one core terminal: paints `Pane.screen` with the palette
//! and the terminal font, and sends keys to core. Standalone: the window frame
//! places it in a pane box and passes the theme and font size (#4 PR 4b).

use std::path::Path;

use aval_desktop_core::settings::Theme;
use aval_desktop_protocol::client::ClientError;
use futures::StreamExt;
use gpui::{
    App, Bounds, Context, Entity, FocusHandle, Font, FontWeight, KeyDownEvent, MouseDownEvent,
    Pixels, Rgba, ShapedLine, TextAlign, TextRun, Window, canvas, div, fill, font, point,
    prelude::*, px, size,
};

use super::paint::{self, Row};
use super::resize::ResizeGate;
use super::screen::Size;
use super::wire::{self, Wired};
use crate::theme::ansi::{Resolver, TermColor};
use crate::theme::palette;

const MONO: &str = "JetBrains Mono";

pub struct TerminalView {
    pub wired: Wired,
    theme: Theme,
    font_size: u8,
    focus: FocusHandle,
    size: Option<Size>,
    /// What core was last told: it does not keep the size.
    gate: ResizeGate,
    /// The text of each row as of the last paint.
    shown: Vec<String>,
    /// The shaped line of each row, kept while its content does not change.
    cache: Vec<Option<(Row, ShapedLine)>>,
}

/// What `prepaint` computed for `paint`.
struct Frame {
    lines: Vec<ShapedLine>,
    bgs: Vec<(Bounds<Pixels>, Rgba)>,
    cursor: Option<Bounds<Pixels>>,
    cursor_colour: Rgba,
    cell_h: Pixels,
}

impl TerminalView {
    pub fn new(wired: Wired, theme: Theme, font_size: u8, cx: &mut Context<Self>) -> Self {
        TerminalView {
            wired,
            theme,
            font_size,
            focus: cx.focus_handle(),
            size: None,
            gate: ResizeGate::default(),
            shown: Vec::new(),
            cache: Vec::new(),
        }
    }

    /// Opens core terminal `id` over the socket at `socket`. Events wake the view
    /// through a channel: one `cx.notify` per frame, as `Wired` coalesces them.
    pub fn open(
        socket: &Path,
        id: &str,
        theme: Theme,
        font_size: u8,
        cx: &mut Context<Self>,
    ) -> Result<Self, ClientError> {
        let (wired, woken) = Self::connect(socket, id)?;
        Ok(Self::attach(wired, woken, theme, font_size, cx))
    }

    /// Like `open`, but makes the entity itself: an open that fails is an
    /// `Err`, which `cx.new` cannot return.
    pub fn spawn(
        socket: &Path,
        id: &str,
        theme: Theme,
        font_size: u8,
        cx: &mut App,
    ) -> Result<Entity<Self>, ClientError> {
        let (wired, woken) = Self::connect(socket, id)?;
        Ok(cx.new(|cx| Self::attach(wired, woken, theme, font_size, cx)))
    }

    fn connect(
        socket: &Path,
        id: &str,
    ) -> Result<(Wired, futures::channel::mpsc::UnboundedReceiver<()>), ClientError> {
        let (wake, woken) = futures::channel::mpsc::unbounded::<()>();
        let wired = wire::open(socket, id, Size { cols: 80, rows: 24 }, move || {
            let _ = wake.unbounded_send(());
        })?;
        Ok((wired, woken))
    }

    fn attach(
        wired: Wired,
        mut woken: futures::channel::mpsc::UnboundedReceiver<()>,
        theme: Theme,
        font_size: u8,
        cx: &mut Context<Self>,
    ) -> Self {
        cx.spawn(async move |this, cx| {
            while woken.next().await.is_some() {
                if this.update(cx, |_, cx| cx.notify()).is_err() {
                    break;
                }
            }
        })
        .detach();
        Self::new(wired, theme, font_size, cx)
    }

    pub fn focus_handle(&self) -> FocusHandle {
        self.focus.clone()
    }

    /// The cells the pane shows now, for a terminal that starts as big; none
    /// before the first paint.
    pub fn cells(&self) -> Option<aval_desktop_protocol::types::CellSize> {
        self.size.map(super::resize::cells)
    }

    /// The frame passes the new setting when `terminal.font_size` changes.
    pub fn set_font_size(&mut self, font_size: u8, cx: &mut Context<Self>) {
        self.font_size = font_size;
        self.size = None;
        self.cache.clear();
        cx.notify();
    }

    /// The row texts of the last paint.
    pub fn shown_rows(&self) -> &[String] {
        &self.shown
    }

    fn on_key(&mut self, ev: &KeyDownEvent, _: &mut Window, cx: &mut Context<Self>) {
        let app_cursor = self
            .wired
            .pane
            .lock()
            .map(|p| p.screen.app_cursor())
            .unwrap_or(false);
        if let Some(bytes) = super::keys::encode(&ev.keystroke, app_cursor) {
            self.wired.send(bytes);
            cx.stop_propagation();
        }
    }

    fn on_click(&mut self, _: &MouseDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        window.focus(&self.focus, cx);
    }

    fn line_height(&self) -> Pixels {
        px((f32::from(self.font_size) * 1.3).round())
    }

    fn prepaint(&mut self, bounds: Bounds<Pixels>, window: &mut Window) -> Frame {
        let pal = palette(self.theme, window.appearance());
        let resolver = Resolver::new(&pal);
        let ts = window.text_system().clone();
        let regular = font(MONO);
        let font_size = px(f32::from(self.font_size));
        let cell_w = ts
            .advance(ts.resolve_font(&regular), font_size, 'm')
            .map(|s| s.width)
            .unwrap_or(px(8.0));
        let cell_h = self.line_height();
        let new = Size {
            cols: ((bounds.size.width / cell_w).floor() as usize).max(2),
            rows: ((bounds.size.height / cell_h).floor() as usize).max(1),
        };
        let mut frame = Frame {
            lines: Vec::new(),
            bgs: Vec::new(),
            cursor: None,
            cursor_colour: resolver.resolve(TermColor::Cursor),
            cell_h,
        };
        let Ok(mut pane) = self.wired.pane.lock() else {
            return frame;
        };
        // The paint takes the flag: the next change wakes the view again.
        self.wired.take_dirty();
        if self.size != Some(new) {
            pane.screen.resize(new);
            self.size = Some(new);
            self.cache.clear();
        }
        // One paint is one frame: at most one `resize` per frame.
        if let Some(cells) = self.gate.next(new, pane.take_resend()) {
            self.wired.resize(cells);
        }
        let mut rows = paint::rows(&pane.screen, &resolver);
        let cursor = paint::cursor(&pane.screen);
        if let (Some(line), Some(c)) = (pane.exit_line(), cursor) {
            // The exit line goes under the cursor, over the last row when it is at the bottom.
            let row = &mut rows[(c.row + 1).min(new.rows - 1)];
            row.text = line;
            row.runs = vec![paint::Run {
                len: row.text.len(),
                fg: pal.ansi.dim,
                bold: false,
            }];
            row.bgs.clear();
        }
        drop(pane);
        let origin = bounds.origin;
        frame.cursor = cursor.map(|c| {
            Bounds::new(
                point(
                    origin.x + cell_w * c.col as f32,
                    origin.y + cell_h * c.row as f32,
                ),
                size(cell_w, cell_h),
            )
        });
        self.cache.resize_with(rows.len(), || None);
        self.shown = rows.iter().map(|r| r.text.clone()).collect();
        for (n, row) in rows.into_iter().enumerate() {
            for bg in &row.bgs {
                let at = point(
                    origin.x + cell_w * bg.col as f32,
                    origin.y + cell_h * n as f32,
                );
                frame.bgs.push((
                    Bounds::new(at, size(cell_w * bg.cols as f32, cell_h)),
                    bg.color,
                ));
            }
            let line = match &self.cache[n] {
                Some((old, line)) if *old == row => line.clone(),
                _ => {
                    let runs: Vec<TextRun> = row
                        .runs
                        .iter()
                        .map(|run| TextRun {
                            len: run.len,
                            font: Font {
                                weight: if run.bold {
                                    FontWeight::BOLD
                                } else {
                                    FontWeight::NORMAL
                                },
                                ..regular.clone()
                            },
                            color: run.fg.into(),
                            background_color: None,
                            underline: None,
                            strikethrough: None,
                        })
                        .collect();
                    let line =
                        ts.shape_line(row.text.clone().into(), font_size, &runs, Some(cell_w));
                    self.cache[n] = Some((row, line.clone()));
                    line
                }
            };
            frame.lines.push(line);
        }
        frame
    }
}

impl Render for TerminalView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let this = cx.entity();
        let bg =
            Resolver::new(&palette(self.theme, window.appearance())).resolve(TermColor::Background);
        div()
            .size_full()
            .bg(bg)
            .track_focus(&self.focus)
            .on_key_down(cx.listener(Self::on_key))
            .on_mouse_down(gpui::MouseButton::Left, cx.listener(Self::on_click))
            .child(
                canvas(
                    move |bounds, window, cx: &mut App| {
                        this.update(cx, |view, _| view.prepaint(bounds, window))
                    },
                    move |bounds, frame: Frame, window, cx: &mut App| {
                        for (b, c) in &frame.bgs {
                            window.paint_quad(fill(*b, *c));
                        }
                        if let Some(c) = frame.cursor {
                            window.paint_quad(fill(c, frame.cursor_colour));
                        }
                        for (n, line) in frame.lines.iter().enumerate() {
                            let at =
                                point(bounds.origin.x, bounds.origin.y + frame.cell_h * n as f32);
                            let _ = line.paint(at, frame.cell_h, TextAlign::Left, None, window, cx);
                        }
                    },
                )
                .size_full(),
            )
    }
}
