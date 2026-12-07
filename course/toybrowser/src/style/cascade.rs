//! 캐스케이드와 계산된 값 — Stylo `style/properties/cascade.rs`(`cascade`, `apply_declarations`)와
//! `style/properties/longhands.mako.rs`(계산된 구조체)의 축소판.
//!
//! 계산된 스타일은 프로퍼티 하나에 필드 하나다. Servo 는 이 구조체를 `longhands.toml` 에서 생성한다.

use crate::css::stylesheet::Declaration;
use crate::css::tokenizer::Token;
use super::selector::Specificity;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Color {
    pub r: u8,
    pub g: u8,
    pub b: u8,
    /// 0 이면 투명
    pub a: u8,
}

impl Color {
    pub const fn rgb(r: u8, g: u8, b: u8) -> Color {
        Color { r, g, b, a: 255 }
    }

    pub const BLACK: Color = Color::rgb(0, 0, 0);
    pub const TRANSPARENT: Color = Color { r: 0, g: 0, b: 0, a: 0 };

    /// 밝기 (0–255). 페인트가 글자를 고르는 데 쓴다.
    pub fn luminance(&self) -> u32 {
        (u32::from(self.r) * 299 + u32::from(self.g) * 587 + u32::from(self.b) * 114) / 1000
    }
}

impl std::fmt::Display for Color {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        if self.a == 0 {
            write!(f, "transparent")
        } else if self.a == 255 {
            write!(f, "#{:02x}{:02x}{:02x}", self.r, self.g, self.b)
        } else {
            write!(f, "#{:02x}{:02x}{:02x}{:02x}", self.r, self.g, self.b, self.a)
        }
    }
}

/// `display` 프로퍼티
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Display {
    Inline,
    Block,
    None,
}

impl std::fmt::Display for Display {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let s = match self {
            Display::Inline => "inline",
            Display::Block => "block",
            Display::None => "none",
        };
        f.write_str(s)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TextAlign {
    Start,
    Center,
    End,
}

impl std::fmt::Display for TextAlign {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let s = match self {
            TextAlign::Start => "start",
            TextAlign::Center => "center",
            TextAlign::End => "end",
        };
        f.write_str(s)
    }
}

/// 계산된 값. 위에서부터: 상속되지 않는 것(display, background, margin), 상속되는 것(color, font, text-align).
#[derive(Debug, Clone, PartialEq)]
pub struct ComputedValues {
    pub display: Display,
    pub color: Color,
    pub background_color: Color,
    pub font_size: f32,
    pub font_weight: u16,
    pub margin_top: f32,
    pub margin_bottom: f32,
    pub text_align: TextAlign,
}

impl ComputedValues {
    /// 초기값 (`longhands.toml` 의 `initial_value`). `color` 의 초기값은 검정(canvastext)이다.
    pub fn initial() -> ComputedValues {
        ComputedValues {
            display: Display::Inline,
            color: Color::BLACK,
            background_color: Color::TRANSPARENT,
            font_size: 16.0,
            font_weight: 400,
            margin_top: 0.0,
            margin_bottom: 0.0,
            text_align: TextAlign::Start,
        }
    }

    /// 부모에서 시작한다. 상속되는 프로퍼티만 복사하고 나머지는 초기값이다
    /// (`longhands.toml` 의 `inherited: true`).
    pub fn inherit_from(parent: &ComputedValues) -> ComputedValues {
        ComputedValues {
            display: Display::Inline,
            background_color: Color::TRANSPARENT,
            margin_top: 0.0,
            margin_bottom: 0.0,
            color: parent.color,
            font_size: parent.font_size,
            font_weight: parent.font_weight,
            text_align: parent.text_align,
        }
    }

    pub fn to_css(&self) -> String {
        format!(
            "display: {}; color: {}; background-color: {}; font-size: {}px; font-weight: {}; \
             margin-top: {}px; margin-bottom: {}px; text-align: {}",
            self.display,
            self.color,
            self.background_color,
            self.font_size,
            self.font_weight,
            self.margin_top,
            self.margin_bottom,
            self.text_align
        )
    }

    /// 선언 하나를 이 값에 적용한다. 모르는 프로퍼티나 못 쓰는 값이면 false (그 선언만 무시된다).
    pub fn apply(&mut self, name: &str, value: &[Token]) -> bool {
        match name {
            "display" => {
                self.display = match keyword(value).as_deref() {
                    Some("block") => Display::Block,
                    Some("none") => Display::None,
                    Some("inline") => Display::Inline,
                    _ => return false,
                };
            }
            "color" | "background-color" => {
                let Some(c) = parse_color(value) else { return false };
                if name == "color" {
                    self.color = c;
                } else {
                    self.background_color = c;
                }
            }
            "font-size" => {
                let Some(n) = length_px(value) else { return false };
                self.font_size = n.max(1.0);
            }
            "font-weight" => {
                self.font_weight = match value.first() {
                    Some(Token::Number(n)) => *n as u16,
                    _ => match keyword(value).as_deref() {
                        Some("normal") => 400,
                        Some("bold") => 700,
                        _ => return false,
                    },
                };
            }
            "margin-top" | "margin-bottom" => {
                let Some(n) = length_px(value) else { return false };
                if name == "margin-top" {
                    self.margin_top = n.max(0.0);
                } else {
                    self.margin_bottom = n.max(0.0);
                }
            }
            "text-align" => {
                self.text_align = match keyword(value).as_deref() {
                    Some("center") => TextAlign::Center,
                    Some("end") | Some("right") => TextAlign::End,
                    Some("start") | Some("left") => TextAlign::Start,
                    _ => return false,
                };
            }
            _ => return false,
        }
        true
    }
}

/// 캐스케이드에 들어가는 선언 하나: 어느 규칙에서 왔는지가 순위를 정한다.
#[derive(Debug, Clone, Copy)]
pub struct CascadeEntry<'a> {
    pub specificity: Specificity,
    /// 스타일시트 전체에서의 순서 (먼저 온 규칙이 작다)
    pub order: usize,
    pub declaration: &'a Declaration,
}

/// 캐스케이드: 이긴 선언만 남기는 대신, 낮은 순위부터 차례로 덮어쓴다.
/// 순위 = (importance, 명시성, 소스 순서). 같은 순서면 나중이 이긴다.
pub fn cascade(parent: Option<&ComputedValues>, entries: &mut [CascadeEntry<'_>]) -> ComputedValues {
    let mut values = match parent {
        Some(p) => ComputedValues::inherit_from(p),
        None => ComputedValues::initial(),
    };
    entries.sort_by_key(|e| (e.declaration.important, e.specificity, e.order));
    for e in entries.iter() {
        values.apply(&e.declaration.name, &e.declaration.value);
    }
    values
}

fn keyword(tokens: &[Token]) -> Option<String> {
    match tokens.first()? {
        Token::Ident(s) => Some(s.to_ascii_lowercase()),
        _ => None,
    }
}

fn length_px(tokens: &[Token]) -> Option<f32> {
    match tokens.first()? {
        Token::Number(n) => Some(*n),
        Token::Dimension(n, unit) if unit.eq_ignore_ascii_case("px") => Some(*n),
        _ => None,
    }
}

fn hex_pair(s: &str) -> Option<u8> {
    u8::from_str_radix(s, 16).ok()
}

/// 색: `#rgb`·`#rrggbb`·`rgb(r, g, b)`·이름. (`rgb()` 의 세 숫자는 0–255 로 본다.)
pub fn parse_color(tokens: &[Token]) -> Option<Color> {
    match tokens.first()? {
        Token::Hash(h) => match h.len() {
            3 => {
                let d = |i: usize| u8::from_str_radix(&h[i..i + 1].repeat(2), 16).ok();
                Some(Color::rgb(d(0)?, d(1)?, d(2)?))
            }
            6 => Some(Color::rgb(hex_pair(&h[0..2])?, hex_pair(&h[2..4])?, hex_pair(&h[4..6])?)),
            _ => None,
        },
        Token::Function(f) if f.eq_ignore_ascii_case("rgb") => {
            let nums: Vec<f32> = tokens[1..]
                .iter()
                .filter_map(|t| match t {
                    Token::Number(n) | Token::Percentage(n) => Some(*n),
                    _ => None,
                })
                .collect();
            if nums.len() != 3 {
                return None;
            }
            let c = |n: f32| n.clamp(0.0, 255.0) as u8;
            Some(Color::rgb(c(nums[0]), c(nums[1]), c(nums[2])))
        }
        Token::Ident(name) => named_color(&name.to_ascii_lowercase()),
        _ => None,
    }
}

fn named_color(name: &str) -> Option<Color> {
    Some(match name {
        "black" => Color::rgb(0, 0, 0),
        "white" => Color::rgb(255, 255, 255),
        "silver" => Color::rgb(192, 192, 192),
        "gray" | "grey" => Color::rgb(128, 128, 128),
        "red" => Color::rgb(255, 0, 0),
        "maroon" => Color::rgb(128, 0, 0),
        "yellow" => Color::rgb(255, 255, 0),
        "olive" => Color::rgb(128, 128, 0),
        "lime" | "green" => Color::rgb(0, 128, 0),
        "aqua" | "cyan" => Color::rgb(0, 255, 255),
        "teal" => Color::rgb(0, 128, 128),
        "blue" => Color::rgb(0, 0, 255),
        "navy" => Color::rgb(0, 0, 128),
        "fuchsia" | "magenta" => Color::rgb(255, 0, 255),
        "purple" => Color::rgb(128, 0, 128),
        "orange" => Color::rgb(255, 165, 0),
        "transparent" => Color::TRANSPARENT,
        _ => return None,
    })
}
