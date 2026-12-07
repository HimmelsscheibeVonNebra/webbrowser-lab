//! CSS 토크나이저 — cssparser `src/tokenizer.rs` (`Tokenizer`, `Token`) 의 축소판.
//!
//! CSS Syntax Level 3 의 토큰화 알고리즘을 따른다. cssparser 와 같이 주석·`<!--`·`-->` 는
//! 토큰을 만들지 않고 건너뛴다. 없는 것: URL 토큰, 유니코드 범위, `<an+b>`.

/// CSS 의 공백 (LF, TAB, FF, CR, U+0020)
fn is_ws(c: char) -> bool {
    matches!(c, ' ' | '\t' | '\n' | '\x0C' | '\r')
}

/// 이름 identifier 에 들어갈 수 있는 글자
fn is_name(c: char) -> bool {
    c.is_ascii_alphanumeric() || c == '-' || c == '_' || c as u32 >= 0x80
}

/// cssparser `Token` 열거형. 여기서는 토큰의 줄 번호를 토큰이 아니라 토크나이저가 들고 있다.
#[derive(Debug, Clone, PartialEq)]
pub enum Token {
    WhiteSpace,
    Ident(String),
    /// `ident(` — 함수 토큰. 여는 괄호까지가 한 토큰이다.
    Function(String),
    AtKeyword(String),
    /// `#` 뒤의 이름 (id 셀렉터와 색 `#ff0000` 둘 다 이것이다)
    Hash(String),
    Str(String),
    Delim(char),
    Number(f32),
    Percentage(f32),
    /// 숫자와 단위 (`16px`)
    Dimension(f32, String),
    Colon,
    Semicolon,
    Comma,
    /// `{`
    BlockOpen,
    /// `}`
    BlockClose,
    ParenOpen,
    ParenClose,
    BracketOpen,
    BracketClose,
    /// 줄바꿈을 만나 끝난 문자열 (CSS 의 "bad string": 선언 하나가 버려진다)
    BadString,
    Eof,
}

pub fn show(t: &Token) -> String {
    match t {
        Token::WhiteSpace => "whitespace".to_string(),
        Token::Ident(s) => format!("ident {}", s),
        Token::Function(s) => format!("function {}(", s),
        Token::AtKeyword(s) => format!("at-keyword @{}", s),
        Token::Hash(s) => format!("hash #{}", s),
        Token::Str(s) => format!("string {:?}", s),
        Token::Delim(c) => format!("delim {:?}", c),
        Token::Number(n) => format!("number {}", n),
        Token::Percentage(n) => format!("percentage {}%", n),
        Token::Dimension(n, u) => format!("dimension {}{}", n, u),
        Token::Colon => "colon".to_string(),
        Token::Semicolon => "semicolon".to_string(),
        Token::Comma => "comma".to_string(),
        Token::BlockOpen => "{".to_string(),
        Token::BlockClose => "}".to_string(),
        Token::ParenOpen => "(".to_string(),
        Token::ParenClose => ")".to_string(),
        Token::BracketOpen => "[".to_string(),
        Token::BracketClose => "]".to_string(),
        Token::BadString => "bad-string".to_string(),
        Token::Eof => "EOF".to_string(),
    }
}

pub struct Tokenizer {
    src: Vec<char>,
    pos: usize,
    /// 다음에 읽을 글자의 줄 (1 기준)
    line: usize,
    /// 방금 나온 토큰이 시작하는 줄
    pub last_line: usize,
    pub errors: Vec<(usize, String)>,
}

impl Tokenizer {
    /// 전처리: CRLF·CR·FF 는 LF 로, NUL 은 U+FFFD 로 바꾼다.
    pub fn new(text: &str) -> Tokenizer {
        let mut src = Vec::with_capacity(text.len());
        let mut chars = text.chars().peekable();
        while let Some(c) = chars.next() {
            match c {
                '\r' => {
                    if chars.peek() == Some(&'\n') {
                        chars.next();
                    }
                    src.push('\n');
                }
                '\x0C' => src.push('\n'),
                '\0' => src.push('\u{FFFD}'),
                _ => src.push(c),
            }
        }
        Tokenizer { src, pos: 0, line: 1, last_line: 1, errors: Vec::new() }
    }

    fn peek_at(&self, k: usize) -> Option<char> {
        self.src.get(self.pos + k).copied()
    }

    fn bump(&mut self) -> Option<char> {
        let c = self.peek_at(0)?;
        self.pos += 1;
        if c == '\n' {
            self.line += 1;
        }
        Some(c)
    }

    fn starts_with(&self, s: &str) -> bool {
        s.chars().enumerate().all(|(k, c)| self.peek_at(k) == Some(c))
    }

    /// 다음 글자들이 identifier 를 시작하는가 (`-foo`, `--x`, `\61 bc`, `foo`)
    fn starts_ident(&self) -> bool {
        match (self.peek_at(0), self.peek_at(1)) {
            (Some('-'), Some(c2)) if is_name(c2) => true,
            (Some('-'), Some('\\')) => true,
            (Some(c), _) => c.is_ascii_alphabetic() || c == '_' || c as u32 >= 0x80,
            _ => false,
        }
    }

    fn starts_number(&self) -> bool {
        match (self.peek_at(0), self.peek_at(1)) {
            (Some(c), _) if c.is_ascii_digit() => true,
            (Some('.'), Some(c2)) => c2.is_ascii_digit(),
            _ => false,
        }
    }

    /// 다음 토큰. 입력이 끝나면 계속 `Eof` 다.
    pub fn next_token(&mut self) -> Token {
        let first = loop {
            match self.peek_at(0) {
                None => return Token::Eof,
                Some(c) if is_ws(c) => {
                    while self.peek_at(0).is_some_and(is_ws) {
                        self.bump();
                    }
                    return Token::WhiteSpace;
                }
                Some('/') if self.peek_at(1) == Some('*') => self.skip_comment(),
                Some('<') if self.starts_with("<!--") => self.pos += 4,
                Some('-') if self.starts_with("-->") => self.pos += 3,
                Some(_) => {
                    self.last_line = self.line;
                    break self.bump().unwrap();
                }
            }
        };
        match first {
            '"' | '\'' => self.string(first),
            '#' => {
                if self.peek_at(0).is_some_and(is_name) {
                    Token::Hash(self.name())
                } else {
                    Token::Delim('#')
                }
            }
            '(' => Token::ParenOpen,
            ')' => Token::ParenClose,
            '[' => Token::BracketOpen,
            ']' => Token::BracketClose,
            '{' => Token::BlockOpen,
            '}' => Token::BlockClose,
            ':' => Token::Colon,
            ';' => Token::Semicolon,
            ',' => Token::Comma,
            '@' => {
                if self.starts_ident() {
                    Token::AtKeyword(self.name())
                } else {
                    Token::Delim('@')
                }
            }
            '0'..='9' => self.number(),
            '.' => {
                if self.peek_at(0).is_some_and(|c| c.is_ascii_digit()) {
                    self.pos -= 1;
                    self.number()
                } else {
                    Token::Delim('.')
                }
            }
            '-' => {
                if self.starts_number() {
                    self.pos -= 1;
                    self.number()
                } else if self.starts_ident() {
                    self.ident()
                } else {
                    Token::Delim('-')
                }
            }
            c if c.is_ascii_alphabetic() || c == '_' || c == '\\' || c as u32 >= 0x80 => {
                self.pos -= 1;
                self.ident()
            }
            c => Token::Delim(c),
        }
    }

    fn skip_comment(&mut self) {
        self.pos += 2;
        loop {
            match self.peek_at(0) {
                None => {
                    self.errors.push((self.line, "unterminated-comment".to_string()));
                    return;
                }
                Some('*') if self.peek_at(1) == Some('/') => {
                    self.pos += 2;
                    return;
                }
                Some(_) => {
                    self.bump();
                }
            }
        }
    }

    fn ident(&mut self) -> Token {
        let n = self.name();
        if self.peek_at(0) == Some('(') {
            self.pos += 1;
            Token::Function(n)
        } else {
            Token::Ident(n)
        }
    }

    /// 이름을 끝까지 읽는다 (백슬래시 탈출 포함)
    fn name(&mut self) -> String {
        let mut s = String::new();
        loop {
            match self.peek_at(0) {
                Some('\\') => {
                    self.pos += 1;
                    s.push(self.escape());
                }
                Some(c) if is_name(c) => {
                    self.pos += 1;
                    s.push(c);
                }
                _ => return s,
            }
        }
    }

    /// 백슬래시 다음부터 읽어 탈출된 글자 하나를 돌려준다.
    fn escape(&mut self) -> char {
        let mut hex = String::new();
        while hex.len() < 6 && self.peek_at(0).is_some_and(|c| c.is_ascii_hexdigit()) {
            hex.push(self.bump().unwrap());
        }
        if self.peek_at(0).is_some_and(is_ws) {
            self.bump();
        }
        if let Some(c) = u32::from_str_radix(&hex, 16).ok().and_then(char::from_u32) {
            if c != '\0' {
                return c;
            }
        }
        match self.bump() {
            Some('\n') | None => '\u{FFFD}',
            Some(c) => c,
        }
    }

    /// 따옴표 `quote` 로 시작한 문자열. 여는 따옴표는 이미 읽었다.
    fn string(&mut self, quote: char) -> Token {
        let mut s = String::new();
        loop {
            match self.peek_at(0) {
                None => return Token::Str(s),
                Some('\n') => return Token::BadString,
                Some('"') | Some('\'') => {
                    let q = self.bump().unwrap();
                    if q == quote {
                        return Token::Str(s);
                    }
                    s.push(q);
                }
                Some('\\') => {
                    self.pos += 1;
                    match self.peek_at(0) {
                        None => {}
                        Some('\n') => {
                            self.bump();
                        }
                        Some(_) => s.push(self.escape()),
                    }
                }
                Some(_) => s.push(self.bump().unwrap()),
            }
        }
    }

    /// 숫자. 첫 글자는 이미 읽었다.
    fn number(&mut self) -> Token {
        let start = self.pos - 1;
        while self.peek_at(0).is_some_and(|c| c.is_ascii_digit()) {
            self.pos += 1;
        }
        if self.peek_at(0) == Some('.') && self.peek_at(1).is_some_and(|c| c.is_ascii_digit()) {
            self.pos += 1;
            while self.peek_at(0).is_some_and(|c| c.is_ascii_digit()) {
                self.pos += 1;
            }
        }
        if matches!(self.peek_at(0), Some('e') | Some('E')) {
            let sign = matches!(self.peek_at(1), Some('+') | Some('-'));
            if self.peek_at(if sign { 2 } else { 1 }).is_some_and(|c| c.is_ascii_digit()) {
                self.pos += if sign { 2 } else { 1 };
                while self.peek_at(0).is_some_and(|c| c.is_ascii_digit()) {
                    self.pos += 1;
                }
            }
        }
        let text: String = self.src[start..self.pos].iter().collect();
        let value: f32 = text.parse().unwrap_or(0.0);
        if self.peek_at(0) == Some('%') {
            self.pos += 1;
            return Token::Percentage(value);
        }
        if self.starts_ident() {
            return Token::Dimension(value, self.name());
        }
        Token::Number(value)
    }
}
