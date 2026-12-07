//! 토큰을 하나씩 건네는 파서 — cssparser `src/parser.rs` 의 `Parser` 중 `next()`·`peek()` 만 남긴 것.
//!
//! `next()` 는 공백 토큰을 건너뛴다. 선택자처럼 공백이 뜻을 갖는 곳은 `next_including_whitespace()` 를 쓴다.

use super::tokenizer::{show, Token, Tokenizer};

pub struct Parser {
    tok: Tokenizer,
    peeked: Option<Token>,
}

impl Parser {
    pub fn new(text: &str) -> Parser {
        Parser { tok: Tokenizer::new(text), peeked: None }
    }

    /// 공백을 포함해 다음 토큰
    pub fn next_including_whitespace(&mut self) -> Token {
        match self.peeked.take() {
            Some(t) => t,
            None => self.tok.next_token(),
        }
    }

    /// 공백을 건너뛴 다음 토큰
    pub fn next(&mut self) -> Token {
        loop {
            let t = self.next_including_whitespace();
            if t != Token::WhiteSpace {
                return t;
            }
        }
    }

    /// 다음 (공백이 아닌) 토큰을 미리 본다. 먹지 않는다.
    pub fn peek(&mut self) -> &Token {
        if self.peeked.is_none() {
            loop {
                let t = self.tok.next_token();
                if t != Token::WhiteSpace {
                    self.peeked = Some(t);
                    break;
                }
            }
        }
        self.peeked.as_ref().unwrap()
    }

    /// 다음 토큰이 `wanted` 이면 먹고 true
    pub fn eat(&mut self, wanted: &Token) -> bool {
        if self.peek() == wanted {
            self.peeked = None;
            true
        } else {
            false
        }
    }

    /// 방금 나온 토큰의 줄 (1 기준)
    pub fn line(&self) -> usize {
        self.tok.last_line
    }

    pub fn errors(&self) -> &[(usize, String)] {
        &self.tok.errors
    }

    /// 디버그·강의 출력용: 토큰과 줄 번호를 전부 찍는다.
    pub fn dump(&mut self) -> Vec<(usize, Token)> {
        let mut out = Vec::new();
        loop {
            let t = self.next_including_whitespace();
            let line = self.tok.last_line;
            let is_eof = t == Token::Eof;
            out.push((line, t));
            if is_eof {
                return out;
            }
        }
    }

    pub fn describe(t: &Token) -> String {
        show(t)
    }
}
