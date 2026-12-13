//! The pane view of one core terminal: paints `Pane.screen` with the palette
//! and the terminal font, and sends keys to core. Standalone: the window frame
//! places it in a pane box and passes the theme and font size (#4 PR 4b).

use std::path::Path;

use aval_desktop_core::i18n::{t, t_with};
use aval_desktop_core::settings::Theme;
use aval_desktop_core::terminal::paste;
use aval_desktop_core::terminal::search::Finder;
use aval_desktop_core::terminal::select::{Mode, Pos, Selection};
use aval_desktop_protocol::client::ClientError;
use futures::StreamExt;
use gpui::{
    App, Bounds, ClipboardItem, Context, Entity, FocusHandle, Font, FontWeight, KeyDownEvent,
    MouseButton, MouseDownEvent, MouseMoveEvent, MouseUpEvent, Pixels, Point, Rgba, ScrollDelta,
    ScrollEvent, ShapedLine, TextAlign, TextRun, Window, canvas, div, fill, font, point,
    prelude::*, px, size,
};

use super::paint::{self, Row};
use super::resize::ResizeGate;
use super::screen::Size;
use super::wire::{self, Wired};
use crate::theme::ansi::{Resolver, TermColor};
use crate::theme::colors::faded;
use crate::theme::motion::{Clock, Prefs, caret_on};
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
    selection: Option<Selection>,
    /// The button is down: the pointer extends the selection.
    dragging: bool,
    /// Where the cells were drawn at the last paint, to turn a pointer into a cell.
    geom: Option<Geom>,
    find: Option<FindBar>,
    /// Pixels of wheel not yet worth a line.
    wheel: f32,
}

#[derive(Clone, Copy)]
struct Geom {
    origin: Point<Pixels>,
    cell_w: Pixels,
    cell_h: Pixels,
}

/// The find bar over the pane: the query and what it found.
struct FindBar {
    query: String,
    finder: Finder,
}

/// What `prepaint` computed for `paint`.
struct Frame {
    lines: Vec<ShapedLine>,
    bgs: Vec<(Bounds<Pixels>, Rgba)>,
    /// The selection and the find matches, under the text.
    marks: Vec<(Bounds<Pixels>, Rgba)>,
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
            selection: None,
            dragging: false,
            geom: None,
            find: None,
            wheel: 0.0,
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

    pub fn font_size(&self) -> u8 {
        self.font_size
    }

    /// The row texts of the last paint.
    pub fn shown_rows(&self) -> &[String] {
        &self.shown
    }

    fn on_key(&mut self, ev: &KeyDownEvent, _: &mut Window, cx: &mut Context<Self>) {
        if self.find.is_some() {
            self.on_find_key(ev, cx);
            return;
        }
        let app_cursor = self
            .wired
            .pane
            .lock()
            .map(|p| p.screen.app_cursor())
            .unwrap_or(false);
        if let Some(bytes) = super::keys::encode(&ev.keystroke, app_cursor) {
            self.send(bytes, cx);
            cx.stop_propagation();
        }
    }

    /// Typing goes to the shell: the selection is gone and the view follows the output.
    fn send(&mut self, bytes: Vec<u8>, cx: &mut Context<Self>) {
        self.selection = None;
        if let Ok(mut pane) = self.wired.pane.lock() {
            let back = pane.screen.display_offset() as i32;
            pane.screen.scroll(-back);
        }
        self.wired.send(bytes);
        cx.notify();
    }

    fn on_mouse_down(&mut self, ev: &MouseDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        window.focus(&self.focus, cx);
        let Some(at) = self.cell_at(ev.position) else {
            return;
        };
        let mode = match ev.click_count {
            0 | 1 => Mode::Cells,
            2 => Mode::Word,
            _ => Mode::Line,
        };
        self.selection = Some(Selection::new(at, mode));
        self.dragging = true;
        cx.notify();
    }

    fn on_mouse_move(&mut self, ev: &MouseMoveEvent, _: &mut Window, cx: &mut Context<Self>) {
        if !self.dragging || ev.pressed_button != Some(MouseButton::Left) {
            return;
        }
        if let (Some(at), Some(sel)) = (self.cell_at(ev.position), self.selection.as_mut()) {
            sel.drag(at);
            cx.notify();
        }
    }

    fn on_mouse_up(&mut self, _: &MouseUpEvent, _: &mut Window, _: &mut Context<Self>) {
        self.dragging = false;
    }

    fn on_wheel(&mut self, ev: &ScrollEvent, _: &mut Window, cx: &mut Context<Self>) {
        let cell_h = self.geom.map_or(px(16.0), |g| g.cell_h);
        let lines = match ev.delta {
            ScrollDelta::Lines(l) => l.y,
            ScrollDelta::Pixels(p) => p.y / cell_h,
        };
        self.wheel += lines;
        let whole = self.wheel.trunc();
        if whole != 0.0 {
            self.wheel -= whole;
            if let Ok(mut pane) = self.wired.pane.lock() {
                pane.screen.scroll(whole as i32);
            }
            cx.notify();
        }
        cx.stop_propagation();
    }

    /// The cell under `p`, `None` before the first paint.
    fn cell_at(&self, p: Point<Pixels>) -> Option<Pos> {
        let (g, size) = (self.geom?, self.size?);
        let cell = |d: Pixels, step: Pixels, max: usize| {
            (((d / step).floor().max(0.0)) as usize).min(max.saturating_sub(1))
        };
        let (col, row) = (
            cell(p.x - g.origin.x, g.cell_w, size.cols),
            cell(p.y - g.origin.y, g.cell_h, size.rows),
        );
        let pane = self.wired.pane.lock().ok()?;
        let top = pane.screen.history_size() - pane.screen.display_offset();
        Some(Pos {
            line: top + row,
            col,
        })
    }

    /// The text under the selection; `None` when nothing is selected.
    pub fn selected_text(&self) -> Option<String> {
        let sel = self.selection?;
        let pane = self.wired.pane.lock().ok()?;
        sel.text(&pane.screen.lines())
    }

    /// Cmd-C: the selection goes to the clipboard; with none, nothing happens
    /// (Ctrl-C is what interrupts).
    pub fn copy(&self, cx: &mut Context<Self>) {
        if let Some(text) = self.selected_text() {
            cx.write_to_clipboard(ClipboardItem::new_string(text));
        }
    }

    /// Cmd-V: the clipboard text goes to the shell.
    pub fn paste(&mut self, cx: &mut Context<Self>) {
        if let Some(text) = cx.read_from_clipboard().and_then(|c| c.text()) {
            self.paste_text(&text, cx);
        }
    }

    /// Bracketed when the program asked for that; into the query while the find bar is open.
    pub fn paste_text(&mut self, text: &str, cx: &mut Context<Self>) {
        if let Some(bar) = &mut self.find {
            bar.query.push_str(text.lines().next().unwrap_or_default());
            self.search(cx);
            return;
        }
        let bracketed = self
            .wired
            .pane
            .lock()
            .map(|p| p.screen.bracketed_paste())
            .unwrap_or(false);
        let bytes = paste::frame(text, bracketed);
        if !bytes.is_empty() {
            self.send(bytes, cx);
        }
    }

    /// The middle of the cell at screen `row`, `col` as of the last paint.
    pub fn cell_point(&self, row: usize, col: usize) -> Option<Point<Pixels>> {
        let g = self.geom?;
        Some(point(
            g.origin.x + g.cell_w * (col as f32 + 0.5),
            g.origin.y + g.cell_h * (row as f32 + 0.5),
        ))
    }

    /// Cmd-F: the find bar opens, with the query it had.
    pub fn open_find(&mut self, cx: &mut Context<Self>) {
        self.find.get_or_insert_with(|| FindBar {
            query: String::new(),
            finder: Finder::default(),
        });
        self.search(cx);
    }

    pub fn find_open(&self) -> bool {
        self.find.is_some()
    }

    /// The query as typed.
    pub fn find_query(&self) -> Option<&str> {
        self.find.as_ref().map(|b| b.query.as_str())
    }

    /// Looks for the query again and shows the current match.
    fn search(&mut self, cx: &mut Context<Self>) {
        let (Some(bar), Ok(mut pane)) = (self.find.as_mut(), self.wired.pane.lock()) else {
            return;
        };
        bar.finder.set(&pane.screen.lines(), &bar.query);
        if let Some(m) = bar.finder.current() {
            pane.screen.reveal(m.line);
        }
        drop(pane);
        cx.notify();
    }

    fn step_find(&mut self, back: bool, cx: &mut Context<Self>) {
        let (Some(bar), Ok(mut pane)) = (self.find.as_mut(), self.wired.pane.lock()) else {
            return;
        };
        if back {
            bar.finder.prev();
        } else {
            bar.finder.next();
        }
        if let Some(m) = bar.finder.current() {
            pane.screen.reveal(m.line);
        }
        drop(pane);
        cx.notify();
    }

    /// While the bar is open every key is the bar's; the terminal keeps the focus.
    fn on_find_key(&mut self, ev: &KeyDownEvent, cx: &mut Context<Self>) {
        let ks = &ev.keystroke;
        match ks.key.as_str() {
            "escape" => self.find = None,
            "enter" => self.step_find(ks.modifiers.shift, cx),
            "backspace" => {
                if let Some(bar) = &mut self.find {
                    bar.query.pop();
                }
                self.search(cx);
            }
            _ => {
                let typed = (!ks.modifiers.control && !ks.modifiers.platform)
                    .then_some(ks.key_char.as_deref())
                    .flatten()
                    .filter(|c| !c.chars().any(char::is_control));
                if let (Some(c), Some(bar)) = (typed, &mut self.find) {
                    bar.query.push_str(c);
                    self.search(cx);
                }
            }
        }
        cx.stop_propagation();
        cx.notify();
    }

    fn line_height(&self) -> Pixels {
        px((f32::from(self.font_size) * 1.3).round())
    }

    /// The quads of the selection and of the find matches that are on screen.
    fn marks(
        &self,
        screen: &super::screen::Screen,
        size: Size,
        g: Geom,
        pal: &crate::theme::Palette,
    ) -> Vec<(Bounds<Pixels>, Rgba)> {
        let top = screen.history_size() - screen.display_offset();
        let cell = |row: usize, col: usize, cols: usize| {
            Bounds::new(
                point(
                    g.origin.x + g.cell_w * col as f32,
                    g.origin.y + g.cell_h * row as f32,
                ),
                gpui::size(g.cell_w * cols as f32, g.cell_h),
            )
        };
        let mut marks = Vec::new();
        if let Some(bar) = &self.find {
            let current = bar.finder.current();
            for m in bar.finder.matches() {
                if m.line < top || m.line >= top + size.rows {
                    continue;
                }
                let a = if Some(*m) == current { 0.75 } else { 0.35 };
                marks.push((cell(m.line - top, m.col, m.len), faded(pal.colors.warn, a)));
            }
        }
        let span = self.selection.and_then(|sel| sel.span(&screen.lines()));
        if let Some(span) = span {
            for row in 0..size.rows {
                if let Some((from, to)) = span.cols_on(top + row, size.cols) {
                    marks.push((cell(row, from, to - from), faded(pal.colors.strong, 0.45)));
                }
            }
        }
        marks
    }

    fn prepaint(&mut self, bounds: Bounds<Pixels>, window: &mut Window, cx: &mut App) -> Frame {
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
            marks: Vec::new(),
            cursor: None,
            cursor_colour: resolver.resolve(TermColor::Cursor),
            cell_h,
        };
        let Ok(mut pane) = self.wired.pane.lock() else {
            return frame;
        };
        // The paint takes the flag: the next change wakes the view again.
        let changed = self.wired.take_dirty();
        if self.size != Some(new) {
            pane.screen.resize(new);
            self.size = Some(new);
            self.cache.clear();
        }
        // One paint is one frame: at most one `resize` per frame.
        if let Some(cells) = self.gate.next(new, pane.take_resend()) {
            self.wired.resize(cells);
        }
        if let Some(bar) = self.find.as_mut().filter(|_| changed) {
            bar.finder.refresh(&pane.screen.lines(), &bar.query);
        }
        let geom = Geom {
            origin: bounds.origin,
            cell_w,
            cell_h,
        };
        self.geom = Some(geom);
        frame.marks = self.marks(&pane.screen, new, geom, &pal);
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
        // Only a focused cursor blinks, and only while it is drawn: the clock stays stopped otherwise.
        let lit =
            !(cursor.is_some() && Prefs::get(cx).caret_blinks() && self.focus.is_focused(window))
                || Clock::sample(cx).is_none_or(caret_on);
        let cursor = cursor.filter(|_| lit);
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
        let pal = palette(self.theme, window.appearance());
        let bar = self.find.as_ref().map(|b| find_bar(b, &pal));
        div()
            .size_full()
            .relative()
            .bg(bg)
            .track_focus(&self.focus)
            .on_key_down(cx.listener(Self::on_key))
            .on_mouse_down(MouseButton::Left, cx.listener(Self::on_mouse_down))
            .on_mouse_move(cx.listener(Self::on_mouse_move))
            .on_mouse_up(MouseButton::Left, cx.listener(Self::on_mouse_up))
            .on_mouse_up_out(MouseButton::Left, cx.listener(Self::on_mouse_up))
            .on_scroll(cx.listener(Self::on_wheel))
            .children(bar)
            .child(
                canvas(
                    move |bounds, window, cx: &mut App| {
                        this.update(cx, |view, cx| view.prepaint(bounds, window, cx))
                    },
                    move |bounds, frame: Frame, window, cx: &mut App| {
                        for (b, c) in frame.bgs.iter().chain(&frame.marks) {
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

/// The find bar: the query with a caret, and "2 de 5" or "Sin resultados".
fn find_bar(bar: &FindBar, pal: &crate::theme::Palette) -> impl IntoElement {
    let c = pal.colors;
    let count = match (bar.finder.index(), bar.query.is_empty()) {
        (_, true) => String::new(),
        (Some(n), _) => t_with(
            "terminal.find.count",
            &[
                ("n", &n.to_string()),
                ("total", &bar.finder.matches().len().to_string()),
            ],
        ),
        (None, _) => t("terminal.find.none"),
    };
    let query = if bar.query.is_empty() {
        div()
            .text_color(c.muted)
            .child(t("terminal.find.placeholder"))
    } else {
        div().text_color(c.fg).child(bar.query.clone())
    };
    div()
        .id("terminal-find")
        .absolute()
        .top(px(8.0))
        .right(px(12.0))
        .flex()
        .items_center()
        .gap(px(8.0))
        .px(px(10.0))
        .py(px(5.0))
        .min_w(px(220.0))
        .rounded(px(6.0))
        .border_1()
        .border_color(c.border)
        .bg(c.raised)
        .text_size(px(12.0))
        .child(query.flex_1())
        .child(div().w(px(1.0)).h(px(14.0)).bg(c.fg))
        .child(div().text_color(c.muted).child(count))
}
