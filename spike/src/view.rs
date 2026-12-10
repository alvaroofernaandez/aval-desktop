//! One core terminal in a GPUI view. The emulator is fed on a reader thread; the view
//! re-shapes only the rows whose content changed since the last frame.

use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::mpsc::Sender;
use std::sync::{Arc, Mutex};
use std::time::Instant;

use alacritty_terminal::grid::{Dimensions, Scroll};
use alacritty_terminal::index::{Column, Line};
use alacritty_terminal::term::TermMode;
use alacritty_terminal::term::cell::Flags;
use alacritty_terminal::vte::ansi::{Color, NamedColor};
use gpui::{
    App, Bounds, Context, FocusHandle, Font, FontWeight, Hsla, KeyDownEvent, Pixels, ScrollEvent,
    ShapedLine, TextAlign, TextRun, Window, canvas, div, fill, font, point, prelude::*, px, rgb,
    size,
};

use crate::keys;
use crate::screen::{Screen, Size};

// Spike-only colours; production colours come from design/tokens.json (#21).
const BG: u32 = 0x0b0b0c;
const FG: u32 = 0xe6e6e6;
const ANSI: [u32; 16] = [
    0x1d1f21, 0xcc6666, 0xb5bd68, 0xf0c674, 0x81a2be, 0xb294bb, 0x8abeb7, 0xc5c8c6, 0x666666,
    0xd54e53, 0xb9ca4a, 0xe7c547, 0x7aa6da, 0xc397d8, 0x70c0b1, 0xeaeaea,
];
const FONT_FAMILY: &str = "Menlo";
const FONT_SIZE: f32 = 13.0;

/// Shared between the reader thread and the view.
pub struct Shared {
    pub screen: Mutex<Screen>,
    /// Set by the reader after a feed, cleared by the view when it paints.
    pub dirty: AtomicBool,
    pub bytes_in: AtomicU64,
    /// When the reader last fed the emulator.
    pub fed_at: Mutex<Option<Instant>>,
}

/// Counters the bench reads. All times are taken on the UI thread.
#[derive(Default)]
pub struct Stats {
    pub frames: Vec<FrameSample>,
    /// Keys not yet matched by a painted echo: when typed, and `bytes_in` at that moment.
    pub pending_keys: Vec<(Instant, u64)>,
    pub key_to_paint_ms: Vec<f64>,
    /// Key to the reader feeding its echo: socket and core time.
    pub key_to_fed_ms: Vec<f64>,
    pub notified: Vec<Instant>,
    pub fed_to_notify_ms: Vec<f64>,
    pub notify_to_paint_ms: Vec<f64>,
    pub rows_shaped: u64,
}

pub struct FrameSample {
    pub at: Instant,
    pub layout_ms: f64,
}

#[derive(PartialEq)]
struct RowKey {
    text: String,
    runs: Vec<(usize, Hsla, bool)>,
}

struct Layout {
    lines: Vec<ShapedLine>,
    bgs: Vec<(Bounds<Pixels>, Hsla)>,
    cursor: Option<Bounds<Pixels>>,
    cell: (Pixels, Pixels),
    /// `bytes_in` when the grid was read.
    fed: u64,
}

pub struct TerminalView {
    shared: Arc<Shared>,
    input: Sender<Vec<u8>>,
    focus: FocusHandle,
    cache: Vec<Option<(RowKey, ShapedLine)>>,
    size: Option<Size>,
    scroll_acc: f32,
    pub stats: Stats,
    /// Called with the new size; the spike resizes the pty through the shell.
    on_resize: Box<dyn Fn(Size)>,
}

impl TerminalView {
    pub fn new(
        shared: Arc<Shared>,
        input: Sender<Vec<u8>>,
        on_resize: Box<dyn Fn(Size)>,
        cx: &mut Context<Self>,
    ) -> Self {
        TerminalView {
            shared,
            input,
            focus: cx.focus_handle(),
            cache: Vec::new(),
            size: None,
            scroll_acc: 0.0,
            stats: Stats::default(),
            on_resize,
        }
    }

    /// Shows another terminal in this view. The bench uses it to switch scenarios.
    pub fn attach(
        &mut self,
        shared: Arc<Shared>,
        input: Sender<Vec<u8>>,
        on_resize: Box<dyn Fn(Size)>,
    ) {
        self.shared = shared;
        self.input = input;
        self.on_resize = on_resize;
        self.cache.clear();
        self.size = None;
        self.stats = Stats::default();
    }

    pub fn focus_handle(&self) -> FocusHandle {
        self.focus.clone()
    }

    /// Sends bytes as if typed. The bench uses it to time key-to-paint.
    pub fn type_bytes(&mut self, bytes: Vec<u8>) {
        let mark = self.shared.bytes_in.load(Ordering::Acquire);
        self.stats.pending_keys.push((Instant::now(), mark));
        self.shared
            .screen
            .lock()
            .map(|mut s| s.term.scroll_display(Scroll::Bottom))
            .ok();
        let _ = self.input.send(bytes);
    }

    fn on_key(&mut self, ev: &KeyDownEvent, _: &mut Window, cx: &mut Context<Self>) {
        let app_cursor = self
            .shared
            .screen
            .lock()
            .map(|s| s.term.mode().contains(TermMode::APP_CURSOR))
            .unwrap_or(false);
        if let Some(bytes) = keys::encode(&ev.keystroke, app_cursor) {
            self.type_bytes(bytes);
            cx.stop_propagation();
        }
    }

    fn on_scroll(&mut self, ev: &ScrollEvent, _: &mut Window, cx: &mut Context<Self>) {
        let cell_h = line_height();
        self.scroll_acc += ev.delta.pixel_delta(cell_h).y / cell_h;
        let lines = self.scroll_acc.trunc() as i32;
        if lines != 0 {
            self.scroll_acc -= lines as f32;
            if let Ok(mut s) = self.shared.screen.lock() {
                s.term.scroll_display(Scroll::Delta(lines));
            }
            cx.notify();
        }
    }

    fn layout(&mut self, bounds: Bounds<Pixels>, window: &mut Window) -> Layout {
        let started = Instant::now();
        let ts = window.text_system().clone();
        let regular = font(FONT_FAMILY);
        let font_id = ts.resolve_font(&regular);
        let cell_w = ts
            .advance(font_id, px(FONT_SIZE), 'm')
            .map(|s| s.width)
            .unwrap_or(px(8.0));
        let cell_h = line_height();

        let cols = ((bounds.size.width / cell_w).floor() as usize).max(2);
        let rows = ((bounds.size.height / cell_h).floor() as usize).max(1);
        if self.size.is_none_or(|s| s.cols != cols || s.rows != rows) {
            let new = Size { cols, rows };
            self.size = Some(new);
            if let Ok(mut s) = self.shared.screen.lock() {
                s.resize(new);
            }
            self.cache.clear();
            (self.on_resize)(new);
        }
        self.cache.resize_with(rows, || None);

        let mut lines = Vec::with_capacity(rows);
        let mut bgs = Vec::new();
        let mut cursor = None;
        let mut keys = Vec::with_capacity(rows);
        let fed;
        {
            let Ok(screen) = self.shared.screen.lock() else {
                return Layout {
                    lines,
                    bgs,
                    cursor,
                    cell: (cell_w, cell_h),
                    fed: 0,
                };
            };
            self.shared.dirty.store(false, Ordering::Release);
            fed = self.shared.bytes_in.load(Ordering::Acquire);
            let term = &screen.term;
            let grid = term.grid();
            let offset = grid.display_offset() as i32;
            let cols = cols.min(grid.columns());
            for row in 0..rows.min(grid.screen_lines()) {
                let line = &grid[Line(row as i32 - offset)];
                let mut key = RowKey {
                    text: String::with_capacity(cols),
                    runs: Vec::new(),
                };
                let mut col = 0;
                while col < cols {
                    let cell = &line[Column(col)];
                    let (mut fg, mut bg) = (to_hsla(cell.fg, true), to_hsla(cell.bg, false));
                    if cell.flags.contains(Flags::INVERSE) {
                        std::mem::swap(&mut fg, &mut bg);
                    }
                    if bg != hsla(BG) {
                        let x = bounds.origin.x + cell_w * col as f32;
                        let y = bounds.origin.y + cell_h * row as f32;
                        bgs.push((Bounds::new(point(x, y), size(cell_w, cell_h)), bg));
                    }
                    let ch = if cell
                        .flags
                        .intersects(Flags::WIDE_CHAR_SPACER | Flags::HIDDEN)
                    {
                        ' '
                    } else {
                        cell.c
                    };
                    let bold = cell.flags.contains(Flags::BOLD);
                    let len = ch.len_utf8();
                    key.text.push(ch);
                    match key.runs.last_mut() {
                        Some((l, c, b)) if *c == fg && *b == bold => *l += len,
                        _ => key.runs.push((len, fg, bold)),
                    }
                    col += 1;
                }
                keys.push(key);
            }
            if offset == 0 && term.mode().contains(TermMode::SHOW_CURSOR) {
                let p = grid.cursor.point;
                let x = bounds.origin.x + cell_w * p.column.0 as f32;
                let y = bounds.origin.y + cell_h * p.line.0 as f32;
                cursor = Some(Bounds::new(point(x, y), size(cell_w, cell_h)));
            }
        }

        for (row, key) in keys.into_iter().enumerate() {
            let fresh = match &self.cache[row] {
                Some((old, line)) if *old == key => Some(line.clone()),
                _ => None,
            };
            let shaped = fresh.unwrap_or_else(|| {
                self.stats.rows_shaped += 1;
                let runs: Vec<TextRun> = key
                    .runs
                    .iter()
                    .map(|(len, color, bold)| TextRun {
                        len: *len,
                        font: Font {
                            weight: if *bold {
                                FontWeight::BOLD
                            } else {
                                FontWeight::NORMAL
                            },
                            ..regular.clone()
                        },
                        color: *color,
                        background_color: None,
                        underline: None,
                        strikethrough: None,
                    })
                    .collect();
                let line =
                    ts.shape_line(key.text.clone().into(), px(FONT_SIZE), &runs, Some(cell_w));
                self.cache[row] = Some((key, line.clone()));
                line
            });
            lines.push(shaped);
        }

        self.stats.frames.push(FrameSample {
            at: started,
            layout_ms: started.elapsed().as_secs_f64() * 1000.0,
        });
        Layout {
            lines,
            bgs,
            cursor,
            cell: (cell_w, cell_h),
            fed,
        }
    }

    /// Closes every typed key whose echo was fed before this paint. The time ends when
    /// the scene is built, before the GPU presents it.
    fn after_paint(&mut self, fed: u64) {
        let now = Instant::now();
        let fed_at = self.shared.fed_at.lock().ok().and_then(|g| *g);
        let stats = &mut self.stats;
        stats.pending_keys.retain(|(t, mark)| {
            if fed > *mark {
                stats
                    .key_to_paint_ms
                    .push((now - *t).as_secs_f64() * 1000.0);
                if let Some(f) = fed_at.filter(|f| f > t) {
                    stats.key_to_fed_ms.push((f - *t).as_secs_f64() * 1000.0);
                    if let Some(n) = stats.notified.iter().find(|n| **n >= f) {
                        stats.fed_to_notify_ms.push((*n - f).as_secs_f64() * 1000.0);
                        stats
                            .notify_to_paint_ms
                            .push((now - *n).as_secs_f64() * 1000.0);
                    }
                }
                false
            } else {
                true
            }
        });
    }
}

fn line_height() -> Pixels {
    px((FONT_SIZE * 1.3).round())
}

fn hsla(hex: u32) -> Hsla {
    rgb(hex).into()
}

fn to_hsla(c: Color, is_fg: bool) -> Hsla {
    match c {
        Color::Spec(rgb_) => hsla(((rgb_.r as u32) << 16) | ((rgb_.g as u32) << 8) | rgb_.b as u32),
        Color::Indexed(i) => hsla(indexed(i)),
        Color::Named(n) => {
            let i = n as usize;
            if i < 16 {
                hsla(ANSI[i])
            } else if n == NamedColor::Background {
                hsla(BG)
            } else if n == NamedColor::Foreground || n == NamedColor::BrightForeground {
                hsla(FG)
            } else if (NamedColor::DimBlack as usize..=NamedColor::DimWhite as usize).contains(&i) {
                hsla(ANSI[i - NamedColor::DimBlack as usize]).opacity(0.7)
            } else if is_fg {
                hsla(FG)
            } else {
                hsla(BG)
            }
        }
    }
}

fn indexed(i: u8) -> u32 {
    match i {
        0..=15 => ANSI[i as usize],
        16..=231 => {
            let i = i - 16;
            let v = |n: u8| if n == 0 { 0 } else { 55 + n as u32 * 40 };
            (v(i / 36) << 16) | (v((i / 6) % 6) << 8) | v(i % 6)
        }
        _ => {
            let g = 8 + (i as u32 - 232) * 10;
            (g << 16) | (g << 8) | g
        }
    }
}

impl Render for TerminalView {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let this = cx.entity();
        let this2 = this.clone();
        div()
            .size_full()
            .bg(rgb(BG))
            .track_focus(&self.focus)
            .on_key_down(cx.listener(Self::on_key))
            .on_scroll(cx.listener(Self::on_scroll))
            .child(
                canvas(
                    move |bounds, window, cx: &mut App| {
                        this.update(cx, |view, _| view.layout(bounds, window))
                    },
                    move |bounds, layout: Layout, window, cx: &mut App| {
                        for (b, c) in &layout.bgs {
                            window.paint_quad(fill(*b, *c));
                        }
                        if let Some(c) = layout.cursor {
                            window.paint_quad(fill(c, hsla(FG).opacity(0.6)));
                        }
                        let (_, cell_h) = layout.cell;
                        for (row, line) in layout.lines.iter().enumerate() {
                            let y = cell_h * row as f32;
                            let _ = line.paint(
                                point(bounds.origin.x, bounds.origin.y + y),
                                cell_h,
                                TextAlign::Left,
                                None,
                                window,
                                cx,
                            );
                        }
                        this2.update(cx, |view, _| view.after_paint(layout.fed));
                    },
                )
                .size_full(),
            )
    }
}
