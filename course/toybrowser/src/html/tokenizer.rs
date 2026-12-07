//! 장난감 HTML 토크나이저 — html5ever `src/tokenizer/{states,interface,mod}.rs` 의 축소판.
//!
//! 같은 점: 상태는 `State` 열거형 하나, 한 걸음은 `step()` 안의 `match` 하나, 토큰은
//! `TokenSink::process_token` 로 나가고, 싱크의 답(`TokenSinkResult`)이 다음 상태를 바꾼다.
//! 다른 점: 입력이 `BufferQueue`(Tendril 조각) 대신 `String` 하나라서 글자를 더 보고 싶으면
//! 그냥 본다. html5ever 는 조각이 어디서든 끊길 수 있어 모든 상태가 "현재 글자 하나 +
//! 임시 버퍼"만으로 결정해야 한다.

use super::charref::{CharRef, CharRefTokenizer, Status};
use std::fmt;

/// 텍스트로만 보는 상태의 세 가지 (`states.rs` 의 `RawKind`).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum RawKind {
    Rcdata,
    Rawtext,
    ScriptData,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum AttrValueKind {
    Unquoted,
    SingleQuoted,
    DoubleQuoted,
}

/// 토크나이저의 상태. 스펙의 상태 이름을 그대로 썼다 (html5ever `states.rs` 의 `State`).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum State {
    Data,
    Plaintext,
    TagOpen,
    EndTagOpen,
    TagName,
    BeforeAttributeName,
    AttributeName,
    AfterAttributeName,
    BeforeAttributeValue,
    AttributeValue(AttrValueKind),
    AfterAttributeValueQuoted,
    SelfClosingStartTag,
    BogusComment,
    MarkupDeclarationOpen,
    CommentStart,
    CommentStartDash,
    Comment,
    CommentEndDash,
    CommentEnd,
    CommentEndBang,
    Doctype,
    BeforeDoctypeName,
    DoctypeName,
    BogusDoctype,
    RawData(RawKind),
    RawLessThanSign(RawKind),
    RawEndTagOpen(RawKind),
    RawEndTagName(RawKind),
}

// ---- 토큰 (html5ever `tokenizer/interface.rs`)

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Attribute {
    pub name: String,
    pub value: String,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TagKind {
    StartTag,
    EndTag,
}

/// 태그 토큰 (`interface.rs` 의 `Tag`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Tag {
    pub kind: TagKind,
    pub name: String,
    pub self_closing: bool,
    pub attrs: Vec<Attribute>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Doctype {
    pub name: Option<String>,
    pub force_quirks: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Token {
    DoctypeToken(Doctype),
    TagToken(Tag),
    CommentToken(String),
    CharacterTokens(String),
    ParseError(&'static str),
    EOFToken,
}

/// 토큰을 한 줄로. 문자 토큰의 줄바꿈은 ⏎ 로 보인다.
pub fn show(token: &Token) -> String {
    fn quote(s: &str) -> String {
        format!("\"{}\"", s.replace('\n', "⏎"))
    }
    match token {
        Token::DoctypeToken(d) => format!(
            "Doctype    name={} force_quirks={}",
            d.name.as_deref().unwrap_or("(none)"),
            d.force_quirks
        ),
        Token::TagToken(tag) => {
            let kind = match tag.kind {
                TagKind::StartTag => "StartTag",
                TagKind::EndTag => "EndTag",
            };
            let mut s = format!("{:<10} {}", kind, tag.name);
            if tag.self_closing {
                s.push_str(" /");
            }
            for a in &tag.attrs {
                s.push_str(&format!(" {}={}", a.name, quote(&a.value)));
            }
            s
        }
        Token::CommentToken(c) => format!("Comment    {}", quote(c)),
        Token::CharacterTokens(c) => format!("Chars      {}", quote(c)),
        Token::ParseError(e) => format!("ParseError {}", e),
        Token::EOFToken => "EOF".to_string(),
    }
}

// ---- 싱크 (html5ever `TokenSink`, `TokenSinkResult`)

/// 싱크가 토큰을 받은 뒤 토크나이저에 주는 답.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TokenSinkResult {
    /// 그대로 계속한다.
    Continue,
    /// 다음 텍스트를 태그로 보지 말고 글자 그대로 읽는다 (`<title>`, `<style>`, `<script>`).
    RawData(RawKind),
    /// 문서 끝까지 모두 글자로 읽는다 (`<plaintext>`).
    Plaintext,
}

/// 토큰을 받는 쪽. html5ever 에서는 트리 빌더가 이를 구현한다.
pub trait TokenSink {
    fn process_token(&mut self, token: Token) -> TokenSinkResult;
    /// 입력이 끝났다 (EOF 토큰 다음).
    fn end(&mut self) {}
}

// ---- 토크나이저 (html5ever `tokenizer/mod.rs`)

/// `step()` 한 번의 결과 (`mod.rs` 의 `ProcessResult`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ProcessResult {
    /// 곧바로 다시 `step()` 을 부른다.
    Continue,
    /// 입력이 부족하다. `feed()` 로 더 받으면 멈춘 곳에서 이어간다.
    Suspend,
}

/// 상태 추적 기록 한 줄: 어느 상태에서 어느 글자를 보아 어디로 갔나.
#[derive(Clone, Debug)]
pub struct TraceStep {
    pub state: State,
    pub ch: Option<char>,
    pub emitted: Vec<String>,
    pub next: State,
}

pub struct Tokenizer<S: TokenSink> {
    /// 토큰을 받는 곳.
    pub sink: S,

    /// 지금의 상태.
    pub state: State,

    /// `end()` 가 불렸나. 참이면 더 읽을 글자가 없을 때 기다리지 않고 끝낸다.
    pub(super) at_eof: bool,

    // 입력: 아직 소비하지 않은 글자. `feed()` 가 뒤에 이어 붙인다.
    input: String,
    pos: usize,

    // 지금의 입력 글자. 방금 소비했고, 되소비할 수 있다.
    current_char: char,
    reconsume: bool,
    // 방금 \r 을 \n 으로 바꿨나. 그러면 다음 \n 은 건너뛴다.
    ignore_lf: bool,

    // 조립 중인 토큰의 부속들.
    current_tag: Option<Tag>,
    current_attr_name: String,
    current_attr_value: String,
    current_comment: String,
    current_doctype: Doctype,
    // "알맞은 종료 태그" 검사에 쓰는 마지막 시작 태그 이름.
    last_start_tag_name: Option<String>,
    // 스펙이 말하는 "임시 버퍼".
    temp_buf: String,

    // 문자 참조를 읽는 중이면 그 작은 상태 기계.
    char_ref: Option<CharRefTokenizer>,

    // 상태 추적 (--trace): 켜 두면 한 걸음마다 기록을 쌓는다.
    pub tracing: bool,
    pub trace: Vec<TraceStep>,
    emitted: Vec<String>,
}

impl<S: TokenSink> Tokenizer<S> {
    pub fn new(sink: S) -> Tokenizer<S> {
        Tokenizer {
            sink,
            state: State::Data,
            at_eof: false,
            input: String::new(),
            pos: 0,
            current_char: '\0',
            reconsume: false,
            ignore_lf: false,
            current_tag: None,
            current_attr_name: String::new(),
            current_attr_value: String::new(),
            current_comment: String::new(),
            current_doctype: Doctype::default(),
            last_start_tag_name: None,
            temp_buf: String::new(),
            char_ref: None,
            tracing: false,
            trace: Vec::new(),
            emitted: Vec::new(),
        }
    }

    /// 입력 조각을 넣는다. 입력이 어디서 끊기든 토큰은 같게 나온다.
    pub fn feed(&mut self, chunk: &str) {
        self.input.drain(..self.pos);
        self.pos = 0;
        self.input.push_str(chunk);
        self.run();
    }

    /// 입력이 끝났다. 남은 것을 정리하고 EOF 토큰을 내보낸다.
    pub fn end(&mut self) {
        self.at_eof = true;
        self.run();
        if let Some(mut cr) = self.char_ref.take() {
            let result = cr.end_of_file(self);
            self.process_char_ref(result);
            self.run();
        }
        self.eof_step();
        self.sink.end();
    }

    /// 상태 기계를 입력이 바닥날 때까지 돌린다 (`run`).
    fn run(&mut self) {
        while self.step() == ProcessResult::Continue {}
    }

    /// 한 걸음. 문자 참조를 읽는 중이면 그쪽 먼저 (`step`).
    fn step(&mut self) -> ProcessResult {
        if self.char_ref.is_some() {
            return self.step_char_ref();
        }
        let state = self.state;
        let seen = self.peek();
        let r = self.step_state();
        if self.tracing {
            self.trace.push(TraceStep {
                state,
                ch: seen,
                emitted: std::mem::take(&mut self.emitted),
                next: self.state,
            });
        }
        r
    }

    // ---- 입력 읽기 (`get_preprocessed_char`, `get_char`, `peek`, `discard_char`)

    pub(super) fn rest(&self) -> &str {
        &self.input[self.pos..]
    }

    fn next_char(&mut self) -> Option<char> {
        let c = self.rest().chars().next()?;
        self.pos += c.len_utf8();
        Some(c)
    }

    /// 다음 입력 글자를 소비한다. \r 은 \n 으로, \r\n 은 \n 하나로 바꾼다.
    fn get_char(&mut self) -> Option<char> {
        if self.reconsume {
            self.reconsume = false;
            return Some(self.current_char);
        }
        let mut c = self.next_char()?;
        if self.ignore_lf {
            self.ignore_lf = false;
            if c == '\n' {
                c = self.next_char()?;
            }
        }
        self.ignore_lf = c == '\r';
        if c == '\r' {
            c = '\n';
        }
        self.current_char = c;
        Some(c)
    }

    /// 소비하지 않고 본다. 전처리(줄바꿈 정규화)를 하지 않은 날것의 글자다.
    pub(super) fn peek(&self) -> Option<char> {
        if self.reconsume {
            Some(self.current_char)
        } else {
            self.rest().chars().next()
        }
    }

    pub(super) fn discard_char(&mut self) {
        if self.reconsume {
            self.reconsume = false;
        } else {
            self.next_char();
        }
    }

    /// 앞으로 되돌려 다시 읽히게 한다 (문자 참조가 "#" 을 돌려놓을 때).
    pub(super) fn unconsume(&mut self, s: &str) {
        self.input.insert_str(self.pos, s);
    }

    /// 앞에서부터 글자 `n` 개를 건너뛴다 (문자 참조가 이름을 먹을 때).
    pub(super) fn discard_chars(&mut self, n: usize) {
        for _ in 0..n {
            self.next_char();
        }
    }

    // ---- 상태 전이 (`go!` 매크로가 하던 일)

    /// 다른 상태로 간다.
    fn to(&mut self, state: State) -> ProcessResult {
        self.state = state;
        ProcessResult::Continue
    }

    /// 현재 글자를 소비하지 않은 것으로 하고 다른 상태로 간다.
    fn reconsume(&mut self, state: State) -> ProcessResult {
        self.reconsume = true;
        self.to(state)
    }

    // ---- 방출 (`emit_char`, `emit_chars`, `process_token`, …)

    fn process_token(&mut self, token: Token) -> TokenSinkResult {
        if self.tracing {
            self.emitted.push(show(&token));
        }
        self.sink.process_token(token)
    }

    fn emit_char(&mut self, c: char) -> ProcessResult {
        self.process_token(Token::CharacterTokens(c.to_string()));
        ProcessResult::Continue
    }

    fn emit_chars(&mut self, s: String) -> ProcessResult {
        self.process_token(Token::CharacterTokens(s));
        ProcessResult::Continue
    }

    pub(super) fn emit_error(&mut self, msg: &'static str) {
        self.process_token(Token::ParseError(msg));
    }

    /// 스펙의 "unexpected-null-character".
    fn bad_char_error(&mut self) {
        self.emit_error("unexpected-null-character");
    }

    fn emit_current_tag(&mut self, next: State) -> ProcessResult {
        self.finish_attribute();
        let tag = self.current_tag.take().expect("no tag being built");
        if tag.kind == TagKind::StartTag {
            self.last_start_tag_name = Some(tag.name.clone());
        }
        // 보통은 `next` 상태로 가지만, 싱크가 다른 상태를 주문할 수 있다.
        self.state = next;
        match self.process_token(Token::TagToken(tag)) {
            TokenSinkResult::Continue => ProcessResult::Continue,
            TokenSinkResult::RawData(kind) => self.to(State::RawData(kind)),
            TokenSinkResult::Plaintext => self.to(State::Plaintext),
        }
    }

    fn emit_current_comment(&mut self) -> ProcessResult {
        let comment = std::mem::take(&mut self.current_comment);
        self.process_token(Token::CommentToken(comment));
        self.to(State::Data)
    }

    fn emit_current_doctype(&mut self) -> ProcessResult {
        let doctype = std::mem::take(&mut self.current_doctype);
        self.process_token(Token::DoctypeToken(doctype));
        self.to(State::Data)
    }

    fn emit_temp_buf(&mut self) -> ProcessResult {
        let buf = std::mem::take(&mut self.temp_buf);
        self.emit_chars(buf)
    }

    fn emit_eof(&mut self) {
        self.process_token(Token::EOFToken);
    }

    // ---- 태그·속성 조립 (`create_tag`, `have_appropriate_end_tag`, `finish_attribute`)

    fn create_tag(&mut self, kind: TagKind, name: char) {
        self.current_tag = Some(Tag {
            kind,
            name: name.to_string(),
            self_closing: false,
            attrs: Vec::new(),
        });
    }

    fn push_tag(&mut self, c: char) {
        self.current_tag.as_mut().unwrap().name.push(c);
    }

    fn discard_tag(&mut self) {
        self.current_tag = None;
    }

    /// 지금 만들고 있는 종료 태그가 이 원시 텍스트를 연 시작 태그와 같은 이름인가.
    fn have_appropriate_end_tag(&self) -> bool {
        match (&self.current_tag, &self.last_start_tag_name) {
            (Some(tag), Some(last)) => tag.kind == TagKind::EndTag && &tag.name == last,
            _ => false,
        }
    }

    fn finish_attribute(&mut self) {
        if self.current_attr_name.is_empty() {
            return;
        }
        let name = std::mem::take(&mut self.current_attr_name);
        let value = std::mem::take(&mut self.current_attr_value);
        let tag = self.current_tag.as_mut().expect("attribute outside a tag");
        // 중복 속성은 첫째만 남는다.
        if tag.attrs.iter().any(|a| a.name == name) {
            self.emit_error("duplicate-attribute");
        } else {
            tag.attrs.push(Attribute { name, value });
        }
    }

    // ---- 문자 참조 (`start_consuming_character_reference`, `step_char_ref_tokenizer`, `process_char_ref`)

    fn start_consuming_character_reference(&mut self) -> ProcessResult {
        let in_attr = matches!(self.state, State::AttributeValue(_));
        self.char_ref = Some(CharRefTokenizer::new(in_attr));
        ProcessResult::Continue
    }

    fn step_char_ref(&mut self) -> ProcessResult {
        let mut cr = self.char_ref.take().expect("no character reference in progress");
        match cr.step(self) {
            Status::Done(result) => self.process_char_ref(result),
            Status::Progress => {
                self.char_ref = Some(cr);
                ProcessResult::Continue
            }
            Status::Stuck => {
                self.char_ref = Some(cr);
                ProcessResult::Suspend
            }
        }
    }

    /// 참조의 결과를 놓을 곳으로: 속성 값 안이면 값에 붙이고, 아니면 글자 토큰으로.
    /// 아무것도 바뀌지 않았으면 '&' 는 글자 그대로다.
    fn process_char_ref(&mut self, result: CharRef) -> ProcessResult {
        if result.num_chars == 0 {
            return self.emit_char('&');
        }
        let s: String = result.chars[..result.num_chars as usize].iter().collect();
        if matches!(self.state, State::AttributeValue(_)) {
            self.current_attr_value.push_str(&s);
            ProcessResult::Continue
        } else {
            self.emit_chars(s)
        }
    }

    // ---- 입력 끝 (`end`, `eof_step`)

    /// 입력이 끝났을 때 각 상태가 마무리하는 일. 그 다음 항상 EOF 토큰.
    fn eof_step(&mut self) {
        use State::*;
        match self.state {
            Data | Plaintext | RawData(_) | RawLessThanSign(_) => {}
            TagOpen | EndTagOpen | TagName | BeforeAttributeName | AttributeName
            | AfterAttributeName | BeforeAttributeValue | AttributeValue(_)
            | AfterAttributeValueQuoted | SelfClosingStartTag | RawEndTagOpen(_)
            | RawEndTagName(_) => {
                self.emit_error("eof-in-tag");
            }
            CommentStart | CommentStartDash | Comment | CommentEndDash | CommentEnd
            | CommentEndBang | BogusComment => {
                self.emit_error("eof-in-comment");
                self.emit_current_comment();
            }
            MarkupDeclarationOpen => {
                self.emit_error("eof-in-comment");
                self.current_comment.clear();
                self.emit_current_comment();
            }
            Doctype | BeforeDoctypeName | DoctypeName | BogusDoctype => {
                self.emit_error("eof-in-doctype");
                self.current_doctype.force_quirks = true;
                self.emit_current_doctype();
            }
        }
        self.emit_eof();
    }

    // ---- 상태 기계 본체 (`step`): 현재 상태에 따라 한 걸음.

    /// 텍스트 구간: 특수 문자 전까지를 한 번에 읽어 토큰 하나로 보낸다
    /// (`pop_except_from`, `data_state_simd_fast_path` 가 하는 일).
    fn run_of_text(&mut self, raw: Option<RawKind>) -> ProcessResult {
        let char_refs = raw.is_none_or(|k| k == RawKind::Rcdata);
        let stop = self
            .rest()
            .find(|c: char| c == '<' || c == '\r' || (char_refs && c == '&'))
            .unwrap_or(self.rest().len());
        if stop > 0 {
            let run = self.rest()[..stop].to_string();
            self.pos += stop;
            return self.emit_chars(run);
        }
        let c = match self.get_char() {
            Some(c) => c,
            None => return ProcessResult::Suspend,
        };
        match c {
            '&' if char_refs => self.start_consuming_character_reference(),
            '<' => match raw {
                None => self.to(State::TagOpen),
                Some(kind) => self.to(State::RawLessThanSign(kind)),
            },
            '\0' => {
                self.bad_char_error();
                self.emit_char('\u{fffd}')
            }
            c => self.emit_char(c),
        }
    }

    fn step_state(&mut self) -> ProcessResult {
        use AttrValueKind::*;
        use ProcessResult::Continue;
        use State::*;
        match self.state {
            // § 13.2.5.1~5 데이터·RCDATA·RAWTEXT·스크립트 데이터·PLAINTEXT 상태
            Data => self.run_of_text(None),
            RawData(kind) => self.run_of_text(Some(kind)),
            Plaintext => {
                let c = match self.get_char() {
                    Some(c) => c,
                    None => return ProcessResult::Suspend,
                };
                match c {
                    '\0' => {
                        self.bad_char_error();
                        self.emit_char('\u{fffd}')
                    }
                    c => self.emit_char(c),
                }
            }

            // § 13.2.5.6~10 태그 열기·종료 태그 열기·태그 이름
            TagOpen => {
                let c = match self.get_char() {
                    Some(c) => c,
                    None => return ProcessResult::Suspend,
                };
                match c {
                    '!' => self.to(MarkupDeclarationOpen),
                    '/' => self.to(EndTagOpen),
                    c if c.is_ascii_alphabetic() => {
                        self.create_tag(TagKind::StartTag, c.to_ascii_lowercase());
                        self.to(TagName)
                    }
                    '?' => {
                        self.bad_char_error();
                        self.current_comment.clear();
                        self.reconsume(BogusComment)
                    }
                    _ => {
                        self.emit_error("invalid-first-character-of-tag-name");
                        self.emit_char('<');
                        self.reconsume(Data)
                    }
                }
            }
            EndTagOpen => {
                let c = match self.get_char() {
                    Some(c) => c,
                    None => return ProcessResult::Suspend,
                };
                match c {
                    c if c.is_ascii_alphabetic() => {
                        self.create_tag(TagKind::EndTag, c.to_ascii_lowercase());
                        self.to(TagName)
                    }
                    '>' => {
                        self.emit_error("missing-end-tag-name");
                        self.to(Data)
                    }
                    _ => {
                        self.emit_error("invalid-first-character-of-tag-name");
                        self.current_comment.clear();
                        self.reconsume(BogusComment)
                    }
                }
            }
            TagName => {
                let c = match self.get_char() {
                    Some(c) => c,
                    None => return ProcessResult::Suspend,
                };
                match c {
                    '\t' | '\n' | '\x0C' | ' ' => self.to(BeforeAttributeName),
                    '/' => self.to(SelfClosingStartTag),
                    '>' => self.emit_current_tag(Data),
                    c if c.is_ascii_uppercase() => {
                        self.push_tag(c.to_ascii_lowercase());
                        Continue
                    }
                    '\0' => {
                        self.bad_char_error();
                        self.push_tag('\u{fffd}');
                        Continue
                    }
                    c => {
                        self.push_tag(c);
                        Continue
                    }
                }
            }

            // § 13.2.5.32~38 속성 이름·값
            BeforeAttributeName => {
                let c = match self.get_char() {
                    Some(c) => c,
                    None => return ProcessResult::Suspend,
                };
                match c {
                    '\t' | '\n' | '\x0C' | ' ' => Continue,
                    '/' | '>' => self.reconsume(AfterAttributeName),
                    '=' => {
                        self.emit_error("unexpected-equals-sign-before-attribute-name");
                        self.finish_attribute();
                        self.current_attr_name.push('=');
                        self.to(AttributeName)
                    }
                    c if c.is_ascii_uppercase() => {
                        self.finish_attribute();
                        self.current_attr_name.push(c.to_ascii_lowercase());
                        self.to(AttributeName)
                    }
                    c => {
                        self.finish_attribute();
                        self.current_attr_name.push(c);
                        self.to(AttributeName)
                    }
                }
            }
            AttributeName => {
                let c = match self.get_char() {
                    Some(c) => c,
                    None => return ProcessResult::Suspend,
                };
                match c {
                    '\t' | '\n' | '\x0C' | ' ' | '/' | '>' => self.reconsume(AfterAttributeName),
                    '=' => self.to(BeforeAttributeValue),
                    c if c.is_ascii_uppercase() => {
                        self.current_attr_name.push(c.to_ascii_lowercase());
                        Continue
                    }
                    '\0' => {
                        self.bad_char_error();
                        self.current_attr_name.push('\u{fffd}');
                        Continue
                    }
                    '"' | '\'' | '<' => {
                        self.emit_error("unexpected-character-in-attribute-name");
                        self.current_attr_name.push(c);
                        Continue
                    }
                    c => {
                        self.current_attr_name.push(c);
                        Continue
                    }
                }
            }
            AfterAttributeName => {
                let c = match self.get_char() {
                    Some(c) => c,
                    None => return ProcessResult::Suspend,
                };
                match c {
                    '\t' | '\n' | '\x0C' | ' ' => Continue,
                    '/' => self.to(SelfClosingStartTag),
                    '=' => self.to(BeforeAttributeValue),
                    '>' => self.emit_current_tag(Data),
                    _ => {
                        // 새 속성을 시작한다.
                        self.finish_attribute();
                        self.reconsume(AttributeName)
                    }
                }
            }
            BeforeAttributeValue => {
                let c = match self.get_char() {
                    Some(c) => c,
                    None => return ProcessResult::Suspend,
                };
                match c {
                    '\t' | '\n' | '\x0C' | ' ' => Continue,
                    '"' => self.to(AttributeValue(DoubleQuoted)),
                    '\'' => self.to(AttributeValue(SingleQuoted)),
                    '>' => {
                        self.emit_error("missing-attribute-value");
                        self.emit_current_tag(Data)
                    }
                    _ => self.reconsume(AttributeValue(Unquoted)),
                }
            }
            AttributeValue(kind) => {
                let quote = match kind {
                    DoubleQuoted => '"',
                    SingleQuoted => '\'',
                    Unquoted => '\0',
                };
                let c = match self.get_char() {
                    Some(c) => c,
                    None => return ProcessResult::Suspend,
                };
                match c {
                    c if kind != Unquoted && c == quote => self.to(AfterAttributeValueQuoted),
                    '&' => self.start_consuming_character_reference(),
                    '>' if kind == Unquoted => self.emit_current_tag(Data),
                    '\t' | '\n' | '\x0C' | ' ' if kind == Unquoted => self.to(BeforeAttributeName),
                    '\0' => {
                        self.bad_char_error();
                        self.current_attr_value.push('\u{fffd}');
                        Continue
                    }
                    '"' | '\'' | '<' | '=' | '`' if kind == Unquoted => {
                        self.emit_error("unexpected-character-in-unquoted-attribute-value");
                        self.current_attr_value.push(c);
                        Continue
                    }
                    c => {
                        self.current_attr_value.push(c);
                        Continue
                    }
                }
            }
            AfterAttributeValueQuoted => {
                let c = match self.get_char() {
                    Some(c) => c,
                    None => return ProcessResult::Suspend,
                };
                match c {
                    '\t' | '\n' | '\x0C' | ' ' => self.to(BeforeAttributeName),
                    '/' => self.to(SelfClosingStartTag),
                    '>' => self.emit_current_tag(Data),
                    _ => {
                        self.emit_error("missing-whitespace-between-attributes");
                        self.reconsume(BeforeAttributeName)
                    }
                }
            }
            SelfClosingStartTag => {
                let c = match self.get_char() {
                    Some(c) => c,
                    None => return ProcessResult::Suspend,
                };
                match c {
                    '>' => {
                        self.current_tag.as_mut().unwrap().self_closing = true;
                        self.emit_current_tag(Data)
                    }
                    _ => {
                        self.emit_error("unexpected-solidus-in-tag");
                        self.reconsume(BeforeAttributeName)
                    }
                }
            }

            // § 13.2.5.39~52 주석·DOCTYPE
            BogusComment => {
                let c = match self.get_char() {
                    Some(c) => c,
                    None => return ProcessResult::Suspend,
                };
                match c {
                    '>' => self.emit_current_comment(),
                    '\0' => {
                        self.bad_char_error();
                        self.current_comment.push('\u{fffd}');
                        Continue
                    }
                    c => {
                        self.current_comment.push(c);
                        Continue
                    }
                }
            }
            MarkupDeclarationOpen => {
                // 두 글자("--") 또는 "doctype"/"[CDATA[" 를 앞을 보아 결정한다.
                // html5ever 는 `eat()` 으로 맞춰 먹는데, 조각이 짧으면 임시 버퍼에 넣어 두고 기다린다.
                let rest = self.rest();
                if !self.at_eof && rest.chars().count() < 9 {
                    return ProcessResult::Suspend;
                }
                if rest.starts_with("--") {
                    self.discard_char();
                    self.discard_char();
                    self.to(CommentStart)
                } else if rest.len() >= 7 && rest[..7].eq_ignore_ascii_case("doctype") {
                    for _ in 0..7 {
                        self.discard_char();
                    }
                    self.current_doctype = super::tokenizer::Doctype::default();
                    self.to(Doctype)
                } else if rest.starts_with("[CDATA[") {
                    for _ in 0..7 {
                        self.discard_char();
                    }
                    // 바깥 콘텐츠(svg, math) 가 아니면 주석으로 취급한다.
                    self.emit_error("incorrectly-opened-comment");
                    self.current_comment = "[CDATA[".to_string();
                    self.to(BogusComment)
                } else {
                    self.emit_error("incorrectly-opened-comment");
                    self.current_comment.clear();
                    self.to(BogusComment)
                }
            }
            CommentStart => {
                let c = match self.get_char() {
                    Some(c) => c,
                    None => return ProcessResult::Suspend,
                };
                match c {
                    '-' => self.to(CommentStartDash),
                    '>' => {
                        self.emit_error("abrupt-closing-of-empty-comment");
                        self.emit_current_comment()
                    }
                    _ => self.reconsume(Comment),
                }
            }
            CommentStartDash => {
                let c = match self.get_char() {
                    Some(c) => c,
                    None => return ProcessResult::Suspend,
                };
                match c {
                    '-' => self.to(CommentEnd),
                    '>' => {
                        self.emit_error("abrupt-closing-of-empty-comment");
                        self.emit_current_comment()
                    }
                    _ => {
                        self.current_comment.push('-');
                        self.reconsume(Comment)
                    }
                }
            }
            Comment => {
                let c = match self.get_char() {
                    Some(c) => c,
                    None => return ProcessResult::Suspend,
                };
                match c {
                    '-' => self.to(CommentEndDash),
                    '\0' => {
                        self.bad_char_error();
                        self.current_comment.push('\u{fffd}');
                        Continue
                    }
                    c => {
                        self.current_comment.push(c);
                        Continue
                    }
                }
            }
            CommentEndDash => {
                let c = match self.get_char() {
                    Some(c) => c,
                    None => return ProcessResult::Suspend,
                };
                match c {
                    '-' => self.to(CommentEnd),
                    _ => {
                        self.current_comment.push('-');
                        self.reconsume(Comment)
                    }
                }
            }
            CommentEnd => {
                let c = match self.get_char() {
                    Some(c) => c,
                    None => return ProcessResult::Suspend,
                };
                match c {
                    '>' => self.emit_current_comment(),
                    '!' => self.to(CommentEndBang),
                    '-' => {
                        self.current_comment.push('-');
                        Continue
                    }
                    _ => {
                        self.current_comment.push_str("--");
                        self.reconsume(Comment)
                    }
                }
            }
            CommentEndBang => {
                let c = match self.get_char() {
                    Some(c) => c,
                    None => return ProcessResult::Suspend,
                };
                match c {
                    '-' => {
                        self.current_comment.push_str("--!");
                        self.to(CommentEndDash)
                    }
                    '>' => {
                        self.emit_error("incorrectly-closed-comment");
                        self.emit_current_comment()
                    }
                    _ => {
                        self.current_comment.push_str("--!");
                        self.reconsume(Comment)
                    }
                }
            }
            Doctype => {
                let c = match self.get_char() {
                    Some(c) => c,
                    None => return ProcessResult::Suspend,
                };
                match c {
                    '\t' | '\n' | '\x0C' | ' ' => self.to(BeforeDoctypeName),
                    _ => self.reconsume(BeforeDoctypeName),
                }
            }
            BeforeDoctypeName => {
                let c = match self.get_char() {
                    Some(c) => c,
                    None => return ProcessResult::Suspend,
                };
                match c {
                    '\t' | '\n' | '\x0C' | ' ' => Continue,
                    '>' => {
                        self.emit_error("missing-doctype-name");
                        self.current_doctype.force_quirks = true;
                        self.emit_current_doctype()
                    }
                    c if c.is_ascii_uppercase() => {
                        self.current_doctype.name = Some(c.to_ascii_lowercase().to_string());
                        self.to(DoctypeName)
                    }
                    c => {
                        self.current_doctype.name = Some(c.to_string());
                        self.to(DoctypeName)
                    }
                }
            }
            DoctypeName => {
                let c = match self.get_char() {
                    Some(c) => c,
                    None => return ProcessResult::Suspend,
                };
                match c {
                    '\t' | '\n' | '\x0C' | ' ' => self.to(BogusDoctype),
                    '>' => {
                        if self.current_doctype.name.as_deref() != Some("html") {
                            self.current_doctype.force_quirks = true;
                        }
                        self.emit_current_doctype()
                    }
                    c if c.is_ascii_uppercase() => {
                        self.current_doctype.name.get_or_insert_with(String::new).push(c.to_ascii_lowercase());
                        Continue
                    }
                    '\0' => {
                        self.bad_char_error();
                        self.current_doctype.name.get_or_insert_with(String::new).push('\u{fffd}');
                        Continue
                    }
                    c => {
                        self.current_doctype.name.get_or_insert_with(String::new).push(c);
                        Continue
                    }
                }
            }
            // 공개·시스템 식별자는 읽지 않고 '>' 까지 건너뛴다.
            BogusDoctype => {
                let c = match self.get_char() {
                    Some(c) => c,
                    None => return ProcessResult::Suspend,
                };
                match c {
                    '>' => self.emit_current_doctype(),
                    _ => Continue,
                }
            }

            // § 13.2.5.8~9, 13.2.5.17~20 원시 텍스트 속의 '<'
            RawLessThanSign(kind) => {
                let c = match self.get_char() {
                    Some(c) => c,
                    None => return ProcessResult::Suspend,
                };
                match c {
                    '/' => {
                        self.temp_buf.clear();
                        self.to(RawEndTagOpen(kind))
                    }
                    '!' if kind == RawKind::ScriptData => {
                        self.emit_char('<');
                        self.emit_char('!');
                        self.to(RawData(kind))
                    }
                    _ => {
                        self.emit_char('<');
                        self.reconsume(RawData(kind))
                    }
                }
            }
            RawEndTagOpen(kind) => {
                let c = match self.get_char() {
                    Some(c) => c,
                    None => return ProcessResult::Suspend,
                };
                if c.is_ascii_alphabetic() {
                    self.create_tag(TagKind::EndTag, c.to_ascii_lowercase());
                    self.temp_buf.push(c);
                    self.to(RawEndTagName(kind))
                } else {
                    self.emit_char('<');
                    self.emit_char('/');
                    self.reconsume(RawData(kind))
                }
            }
            RawEndTagName(kind) => {
                let c = match self.get_char() {
                    Some(c) => c,
                    None => return ProcessResult::Suspend,
                };
                if self.have_appropriate_end_tag() {
                    match c {
                        '\t' | '\n' | '\x0C' | ' ' => {
                            self.temp_buf.clear();
                            return self.reconsume(BeforeAttributeName);
                        }
                        '/' => {
                            self.temp_buf.clear();
                            return self.reconsume(SelfClosingStartTag);
                        }
                        '>' => {
                            self.temp_buf.clear();
                            return self.emit_current_tag(Data);
                        }
                        _ => {}
                    }
                }
                if c.is_ascii_alphabetic() {
                    self.push_tag(c.to_ascii_lowercase());
                    self.temp_buf.push(c);
                    Continue
                } else {
                    // 종료 태그가 아니었다: '<', '/' 와 임시 버퍼를 글자로 도로 내보낸다.
                    self.discard_tag();
                    self.emit_char('<');
                    self.emit_char('/');
                    self.emit_temp_buf();
                    self.reconsume(RawData(kind))
                }
            }
        }
    }
}

impl fmt::Display for State {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        write!(f, "{:?}", self)
    }
}
