//! 문자 참조: `&amp;`, `&#60;`, `&#x3C;` — html5ever `src/tokenizer/char_ref/mod.rs` 의 축소판.
//!
//! '&' 를 만난 토크나이저가 잠시 호출하는 작은 상태 기계다. 상태 이름은 html5ever 와 같다.
//! 이름 참조는 html5ever 가 글자를 하나씩 먹으며 표에서 접두를 찾지만(`do_named`), 여기서는
//! 남은 입력 전체에서 가장 긴 접두를 한 번에 찾는다.

use super::tokenizer::{TokenSink, Tokenizer};

/// 참조 하나의 결과. 글자는 최대 두 개다 (`&NotEqualTilde;` 처럼).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CharRef {
    pub chars: [char; 2],
    /// `chars` 중 유효한 개수. 0 이면 아무것도 바꾸지 않았다.
    pub num_chars: u8,
}

impl CharRef {
    pub const EMPTY: CharRef = CharRef {
        chars: ['\0', '\0'],
        num_chars: 0,
    };
}

/// 상태 기계 한 걸음의 결과 (`Status`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Status {
    /// 입력이 더 있어야 결정할 수 있다.
    Stuck,
    /// 한 걸음 나아갔다. 다시 부르라.
    Progress,
    /// 참조가 끝났다.
    Done(CharRef),
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum State {
    /// '&' 바로 뒤.
    Begin,
    /// '#' 바로 뒤.
    Octothorpe,
    /// 숫자를 읽는 중. 값은 진법.
    Numeric(u32),
    /// 숫자를 다 읽고 ';' 을 기다린다.
    NumericSemicolon,
    /// 이름을 읽는 중.
    Named,
}

/// 이름 있는 문자 참조 표: (이름, 글자, 세미콜론이 꼭 필요한가).
/// 스펙 표 2,235 항목 중 강의에 쓰는 것만 담았다(web_atoms `entities.rs` 가 전체다).
/// 가장 긴 접두를 찾으므로 긴 이름이 먼저 와야 한다. `false` 인 이름은 `&copy` 처럼
/// 세미콜론 없이도 쓰는 옛 표기다.
const NAMED: &[(&str, [u32; 2], bool)] = &[
    // 6 글자
    ("hellip", [0x2026, 0], true),
    ("brvbar", [0x00A6, 0], true),
    ("plusmn", [0x00B1, 0], true),
    ("middot", [0x00B7, 0], true),
    ("divide", [0x00F7, 0], true),
    ("iquest", [0x00BF, 0], false),
    ("curren", [0x00A4, 0], false),
    ("frac12", [0x00BD, 0], true),
    ("frac14", [0x00BC, 0], true),
    ("frac34", [0x00BE, 0], true),
    // 5 글자
    ("ndash", [0x2013, 0], true),
    ("mdash", [0x2014, 0], true),
    ("laquo", [0x00AB, 0], false),
    ("raquo", [0x00BB, 0], false),
    ("times", [0x00D7, 0], false),
    ("notin", [0x2209, 0], true),
    ("trade", [0x2122, 0], true),
    ("szlig", [0x00DF, 0], false),
    ("micro", [0x00B5, 0], false),
    ("iexcl", [0x00A1, 0], false),
    ("pound", [0x00A3, 0], false),
    // 4 글자
    ("euro", [0x20AC, 0], true),
    ("nbsp", [0x00A0, 0], false),
    ("copy", [0x00A9, 0], false),
    ("COPY", [0x00A9, 0], false),
    ("quot", [0x0022, 0], false),
    ("QUOT", [0x0022, 0], false),
    ("apos", [0x0027, 0], true),
    ("para", [0x00B6, 0], false),
    ("sect", [0x00A7, 0], false),
    ("cent", [0x00A2, 0], false),
    ("ordf", [0x00AA, 0], true),
    ("ordm", [0x00BA, 0], true),
    ("sup1", [0x00B9, 0], true),
    ("sup2", [0x00B2, 0], false),
    ("sup3", [0x00B3, 0], false),
    // 3 글자
    ("amp", [0x0026, 0], false),
    ("AMP", [0x0026, 0], false),
    ("reg", [0x00AE, 0], false),
    ("REG", [0x00AE, 0], false),
    ("not", [0x00AC, 0], false),
    ("NOT", [0x00AC, 0], false),
    ("deg", [0x00B0, 0], false),
    ("yen", [0x00A5, 0], false),
    ("uml", [0x00A8, 0], false),
    ("eth", [0x00F0, 0], false),
    ("shy", [0x00AD, 0], false),
    // 2 글자
    ("lt", [0x003C, 0], false),
    ("LT", [0x003C, 0], false),
    ("gt", [0x003E, 0], false),
    ("GT", [0x003E, 0], false),
];

/// 표에서 가장 긴 이름의 글자 수. 입력이 이보다 짧으면 더 기다린다.
const LONGEST_NAME: usize = 6;

pub struct CharRefTokenizer {
    state: State,
    /// 속성 값 안에서 읽고 있나. 옛 표기의 취급이 달라진다.
    in_attr: bool,

    /// 지금까지 읽은 숫자.
    num: u32,
    seen_digit: bool,
    /// '#' 다음에 'x' 나 'X' 가 있었나. 숫자가 없었을 때 도로 내놓기 위해 남긴다.
    hex_marker: Option<char>,
}

impl CharRefTokenizer {
    pub fn new(in_attr: bool) -> CharRefTokenizer {
        CharRefTokenizer {
            state: State::Begin,
            in_attr,
            num: 0,
            seen_digit: false,
            hex_marker: None,
        }
    }

    fn finish_one(&mut self, c: char) -> Status {
        Status::Done(CharRef {
            chars: [c, '\0'],
            num_chars: 1,
        })
    }

    pub fn step<S: TokenSink>(&mut self, t: &mut Tokenizer<S>) -> Status {
        match self.state {
            State::Begin => self.do_begin(t),
            State::Octothorpe => self.do_octothorpe(t),
            State::Numeric(base) => self.do_numeric(t, base),
            State::NumericSemicolon => self.do_numeric_semicolon(t),
            State::Named => self.do_named(t),
        }
    }

    fn do_begin<S: TokenSink>(&mut self, t: &mut Tokenizer<S>) -> Status {
        match t.peek() {
            Some(c) if c.is_ascii_alphanumeric() => {
                self.state = State::Named;
                Status::Progress
            }
            Some('#') => {
                t.discard_char();
                self.state = State::Octothorpe;
                Status::Progress
            }
            Some(_) => Status::Done(CharRef::EMPTY),
            None => Status::Stuck,
        }
    }

    fn do_octothorpe<S: TokenSink>(&mut self, t: &mut Tokenizer<S>) -> Status {
        match t.peek() {
            Some(c @ ('x' | 'X')) => {
                t.discard_char();
                self.hex_marker = Some(c);
                self.state = State::Numeric(16);
                Status::Progress
            }
            Some(_) => {
                self.hex_marker = None;
                self.state = State::Numeric(10);
                Status::Progress
            }
            None => Status::Stuck,
        }
    }

    fn do_numeric<S: TokenSink>(&mut self, t: &mut Tokenizer<S>, base: u32) -> Status {
        let Some(c) = t.peek() else {
            return Status::Stuck;
        };
        match c.to_digit(base) {
            Some(n) => {
                t.discard_char();
                self.num = self.num.wrapping_mul(base);
                if self.num > 0x10FFFF {
                    // 너무 크다. 자리는 끝까지 읽지만 값은 쓰지 않는다.
                    self.num = 0x110000;
                }
                self.num = self.num.wrapping_add(n);
                self.seen_digit = true;
                Status::Progress
            }
            None if !self.seen_digit => self.unconsume_numeric(t),
            None => {
                self.state = State::NumericSemicolon;
                Status::Progress
            }
        }
    }

    fn do_numeric_semicolon<S: TokenSink>(&mut self, t: &mut Tokenizer<S>) -> Status {
        match t.peek() {
            Some(';') => t.discard_char(),
            Some(_) => t.emit_error("semicolon-missing-after-numeric-character-reference"),
            None => return Status::Stuck,
        };
        self.finish_numeric(t)
    }

    /// 숫자가 하나도 없었다: "#" 과 진법 표시를 입력으로 도로 놓는다.
    fn unconsume_numeric<S: TokenSink>(&mut self, t: &mut Tokenizer<S>) -> Status {
        let mut unconsume = String::from("#");
        if let Some(c) = self.hex_marker {
            unconsume.push(c);
        }
        t.unconsume(&unconsume);
        t.emit_error("numeric-character-reference-without-digits");
        Status::Done(CharRef::EMPTY)
    }

    /// 숫자를 글자로 바꾼다. 스펙의 "숫자 문자 참조 끝내기".
    fn finish_numeric<S: TokenSink>(&mut self, t: &mut Tokenizer<S>) -> Status {
        let (c, error) = match self.num {
            // 범위 밖, NULL, 서러게이트: 대체 글자
            n if n > 0x10FFFF || (0xD800..=0xDFFF).contains(&n) => ('\u{fffd}', true),
            // Windows-1252 의 제어 문자 위치에 있던 글자들
            0x80..=0x9F => match C1_REPLACEMENTS[(self.num - 0x80) as usize] {
                Some(c) => (c, true),
                None => (char::from_u32(self.num).unwrap(), true),
            },
            // 제어 문자는 그대로 두지만 오류로 적는다
            0x01..=0x08 | 0x0B | 0x0D..=0x1F | 0x7F | 0xFDD0..=0xFDEF => {
                (char::from_u32(self.num).unwrap(), true)
            }
            n if (n & 0xFFFE) == 0xFFFE => (char::from_u32(n).unwrap(), true),
            n => (char::from_u32(n).unwrap(), false),
        };
        if error {
            t.emit_error("invalid-numeric-character-reference");
        }
        self.finish_one(c)
    }

    fn do_named<S: TokenSink>(&mut self, t: &mut Tokenizer<S>) -> Status {
        let rest = t.rest();
        // 이름이 아직 더 올 수 있으면 기다린다. (입력 끝에서는 바로 결정한다.)
        if !t.at_eof && rest.chars().count() < LONGEST_NAME + 1 {
            return Status::Stuck;
        }
        for (name, chars, needs_semicolon) in NAMED {
            let Some(after) = rest.strip_prefix(name) else {
                continue;
            };
            let next = after.chars().next();
            let semicolon = next == Some(';');
            if !semicolon {
                if *needs_semicolon {
                    continue;
                }
                // 속성 값 안에서, 세미콜론 없는 이름 뒤에 '=' 나 영숫자가 오면 참조가 아니다.
                if self.in_attr && next.is_some_and(|c| c == '=' || c.is_ascii_alphanumeric()) {
                    break;
                }
                t.emit_error("missing-semicolon-after-character-reference");
            }
            t.discard_chars(name.chars().count() + usize::from(semicolon));
            return Status::Done(CharRef {
                chars: [char::from_u32(chars[0]).unwrap(), char::from_u32(chars[1]).unwrap()],
                num_chars: if chars[1] == 0 { 1 } else { 2 },
            });
        }
        Status::Done(CharRef::EMPTY)
    }

    /// 입력이 여기서 끝났다 (`end_of_file`).
    pub fn end_of_file<S: TokenSink>(&mut self, t: &mut Tokenizer<S>) -> CharRef {
        match self.state {
            State::Begin => CharRef::EMPTY,
            State::Numeric(_) if !self.seen_digit => match self.unconsume_numeric(t) {
                Status::Done(r) => r,
                _ => unreachable!(),
            },
            State::Numeric(_) | State::NumericSemicolon => {
                t.emit_error("eof-in-numeric-character-reference");
                match self.finish_numeric(t) {
                    Status::Done(r) => r,
                    _ => unreachable!(),
                }
            }
            State::Named => match self.do_named(t) {
                Status::Done(r) => r,
                _ => unreachable!(),
            },
            State::Octothorpe => {
                t.unconsume("#");
                t.emit_error("eof-after-#-in-character-reference");
                CharRef::EMPTY
            }
        }
    }
}

/// 0x80..=0x9F 자리에 있던 Windows-1252 글자 (`data.rs` 의 `C1_REPLACEMENTS`).
#[rustfmt::skip]
const C1_REPLACEMENTS: [Option<char>; 32] = [
    Some('\u{20AC}'), None,            Some('\u{201A}'), Some('\u{0192}'),
    Some('\u{201E}'), Some('\u{2026}'), Some('\u{2020}'), Some('\u{2021}'),
    Some('\u{02C6}'), Some('\u{2030}'), Some('\u{0160}'), Some('\u{2039}'),
    Some('\u{0152}'), None,            Some('\u{017D}'), None,
    None,            Some('\u{2018}'), Some('\u{2019}'), Some('\u{201C}'),
    Some('\u{201D}'), Some('\u{2022}'), Some('\u{2013}'), Some('\u{2014}'),
    Some('\u{02DC}'), Some('\u{2122}'), Some('\u{0161}'), Some('\u{203A}'),
    Some('\u{0153}'), None,            Some('\u{017E}'), Some('\u{0178}'),
];
