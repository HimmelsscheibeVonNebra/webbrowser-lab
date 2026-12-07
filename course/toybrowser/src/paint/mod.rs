//! 페인트 — Servo `components/layout/display_list/`(디스플레이 리스트)와 WebRender `src/scene_building.rs`의 축소판.
//!
//! 여기서 "프레임 버퍼"는 터미널 글자 격자다. 한 글자가 8×14 px 을 덮는다. 배경은 밝기에 따라
//! `#`(어두움) `+`(중간) `.`(밝음) 로 칠하고, 글자는 텍스트 박스의 글자를 그대로 놓는다.
//! 겹침은 소스 순서대로 덮어쓴다(뒤에 그린 것이 앞에 온다) — 디스플레이 리스트의 순서 규칙이다.

use crate::layout::{BoxKind, BoxNode};

/// 한 글자 칸의 크기 (px)
pub const CELL_W: f32 = 8.0;
pub const CELL_H: f32 = 14.0;

pub struct Canvas {
    pub cells: Vec<Vec<char>>,
    pub cols: usize,
    pub rows: usize,
    /// 그린 항목의 수 (디스플레이 리스트의 항목 수에 해당)
    pub items: usize,
}

impl Canvas {
    pub fn new(width: f32, height: f32) -> Canvas {
        let cols = (width / CELL_W).ceil() as usize;
        let rows = (height / CELL_H).ceil() as usize;
        Canvas { cells: vec![vec![' '; cols]; rows], cols, rows, items: 0 }
    }

    /// 사각형을 글자로 채운다 (`DisplayList` 의 사각형 항목 + WebRender 의 사각형 그리기).
    pub fn fill_rect(&mut self, x: f32, y: f32, w: f32, h: f32, glyph: char) {
        self.items += 1;
        let r0 = ((y / CELL_H).floor().max(0.0) as usize).min(self.rows);
        let r1 = (((y + h) / CELL_H).ceil() as usize).min(self.rows);
        let c0 = ((x / CELL_W).floor().max(0.0) as usize).min(self.cols);
        let c1 = (((x + w) / CELL_W).ceil() as usize).min(self.cols);
        for row in &mut self.cells[r0..r1] {
            for cell in &mut row[c0..c1] {
                *cell = glyph;
            }
        }
    }

    /// 글자 하나를 놓는다. 격자 밖이면 무시한다.
    pub fn put(&mut self, col: usize, row: usize, ch: char, wide: bool) {
        let Some(cell) = self.cells.get_mut(row).and_then(|r| r.get_mut(col)) else { return };
        *cell = ch;
        if wide {
            if let Some(next) = self.cells.get_mut(row).and_then(|r| r.get_mut(col + 1)) {
                *next = ' ';
            }
        }
    }

    pub fn render(&self) -> String {
        self.cells.iter().map(|r| r.iter().collect::<String>()).collect::<Vec<_>>().join("\n")
    }
}

fn glyph_for(color: crate::style::cascade::Color) -> char {
    match color.luminance() {
        0..=85 => '#',
        86..=170 => '+',
        _ => '.',
    }
}

/// 박스 트리를 순회하며 화면에 그린다 (`build_display_list` → `SceneBuilder::build`).
pub fn paint(b: &BoxNode, canvas: &mut Canvas) {
    // 1) 배경
    let bg = b.style.background_color;
    if bg.a > 0 && b.width > 0.0 && b.height > 0.0 {
        canvas.fill_rect(b.x, b.y, b.width, b.height, glyph_for(bg));
    }
    // 2) 글자
    if let BoxKind::Text(text) = &b.kind {
        let x0 = (b.x / CELL_W).round() as usize;
        let right = ((b.x + b.width) / CELL_W).ceil() as usize;
        let mut row = (b.y / CELL_H).round() as usize;
        let mut col = x0;
        for ch in text.chars() {
            let wide = ch as u32 >= 0x1100;
            let w = if wide { 2 } else { 1 };
            if col + w > right {
                row += 1;
                col = x0;
            }
            if !ch.is_whitespace() {
                canvas.put(col, row, ch, wide);
                canvas.items += 1;
            }
            col += w;
        }
    }
    // 3) 자식: 소스 순서대로
    for c in &b.children {
        paint(c, canvas);
    }
}
