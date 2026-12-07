//! 스타일시트 규칙 읽기 — cssparser `src/rules_and_declarations.rs` 와 Stylo `style/stylesheets/rule_parser.rs` 에 해당.
//!
//!   스타일시트 := (자격 있는 규칙 | @규칙)*
//!   자격 있는 규칙 := 선택자 목록 '{' 선언 목록* '}'
//!   선언 := ident ':' 값 ['!' important] [';']
//!
//! CSS 의 오류 복구를 그대로 따른다: 모르는 @규칙은 통째로 건너뛰고, 못 쓰는 선택자는 그 선택자만 버리고,
//! 못 쓰는 선언은 `;` 나 `}` 전까지 버린다. 나머지 규칙은 살아 남는다.

use super::parser::Parser;
use super::tokenizer::Token;
use crate::style::selector::{parse_selector, Selector};

#[derive(Debug)]
pub struct Stylesheet {
    pub rules: Vec<Rule>,
    /// (줄, 오류 이름)
    pub errors: Vec<(usize, String)>,
    /// 건너뛴 @규칙 (줄, 이름)
    pub at_rules: Vec<(usize, String)>,
}

#[derive(Debug)]
pub struct Rule {
    /// 규칙이 시작하는 줄
    pub line: usize,
    /// 이 규칙에서 살아 남은 선택자들 (쉼표로 가른 것)
    pub selectors: Vec<Selector>,
    pub declarations: Vec<Declaration>,
}

#[derive(Debug)]
pub struct Declaration {
    pub line: usize,
    /// 소문자 프로퍼티 이름
    pub name: String,
    /// `:` 와 `;` 사이의 토큰 (앞뒤 공백과 `!important` 는 떼어냈다)
    pub value: Vec<Token>,
    pub important: bool,
}

pub fn parse_stylesheet(text: &str) -> Stylesheet {
    let mut sheet = Stylesheet { rules: Vec::new(), errors: Vec::new(), at_rules: Vec::new() };
    let mut p = Parser::new(text);
    loop {
        let first = p.next();
        let line = p.line();
        match first {
            Token::Eof => break,
            Token::AtKeyword(name) => {
                sheet.at_rules.push((line, name.clone()));
                skip_at_rule(&mut p, &mut sheet.errors);
            }
            Token::BlockClose => sheet.errors.push((line, "stray-block-close".to_string())),
            _ => {
                // 전처리(prelude): '{' 전까지가 선택자 목록이다. 괄호 안의 '{' 는 세지 않는다.
                let mut prelude = vec![first];
                let mut depth = 0usize;
                let mut opened = false;
                loop {
                    let t = p.next_including_whitespace();
                    match t {
                        Token::Eof => {
                            sheet.errors.push((line, "eof-in-qualified-rule".to_string()));
                            break;
                        }
                        Token::ParenOpen | Token::BracketOpen | Token::Function(_) => {
                            depth += 1;
                            prelude.push(t);
                        }
                        Token::ParenClose | Token::BracketClose => {
                            depth = depth.saturating_sub(1);
                            prelude.push(t);
                        }
                        Token::BlockOpen if depth > 0 => prelude.push(t),
                        Token::BlockClose if depth > 0 => prelude.push(t),
                        Token::BlockOpen => {
                            opened = true;
                            break;
                        }
                        Token::BlockClose => {
                            sheet.errors.push((line, "stray-block-close".to_string()));
                            break;
                        }
                        t => prelude.push(t),
                    }
                }
                // 선택자 목록: 쉼표로 가른다. 공백은 결합자이므로 남긴다.
                let mut selectors = Vec::new();
                let mut piece: Vec<Token> = Vec::new();
                for t in prelude.iter().chain(std::iter::once(&Token::Comma)) {
                    if *t == Token::Comma {
                        match parse_selector(&piece) {
                            Ok(s) => selectors.push(s),
                            Err(e) => sheet.errors.push((line, format!("invalid-selector ({})", e))),
                        }
                        piece.clear();
                    } else {
                        piece.push(t.clone());
                    }
                }
                let declarations = if opened { parse_declaration_block(&mut p, &mut sheet.errors) } else { Vec::new() };
                if !selectors.is_empty() && opened {
                    sheet.rules.push(Rule { line, selectors, declarations });
                }
            }
        }
    }
    sheet.errors.extend(p.errors().iter().cloned());
    sheet
}

/// 선언 블록: `}` 나 EOF 전까지. `}` 는 먹는다.
fn parse_declaration_block(p: &mut Parser, errors: &mut Vec<(usize, String)>) -> Vec<Declaration> {
    let mut declarations = Vec::new();
    loop {
        let t = p.next();
        let line = p.line();
        match t {
            Token::Eof => {
                errors.push((line, "eof-in-block".to_string()));
                break;
            }
            Token::BlockClose => break,
            Token::Semicolon => {}
            Token::AtKeyword(name) => {
                errors.push((line, format!("at-rule-in-block (@{})", name)));
                skip_at_rule(p, errors);
            }
            Token::Ident(name) if *p.peek() == Token::Colon => {
                p.next();
                let (value, important) = read_value(p);
                declarations.push(Declaration { line, name: name.to_ascii_lowercase(), value, important });
            }
            t => {
                errors.push((line, format!("invalid-declaration ({})", super::tokenizer::show(&t))));
                while !matches!(p.next(), Token::Semicolon | Token::BlockClose | Token::Eof) {}
            }
        }
    }
    declarations
}

/// 선언 값: 깊이 0 의 `;`·`}`·EOF 전까지 (그 토큰은 먹지 않는다).
fn read_value(p: &mut Parser) -> (Vec<Token>, bool) {
    let mut value = Vec::new();
    let mut depth = 0usize;
    loop {
        match p.peek() {
            Token::Semicolon | Token::BlockClose | Token::Eof if depth == 0 => break,
            _ => {}
        }
        let t = p.next_including_whitespace();
        match t {
            Token::ParenOpen | Token::BracketOpen | Token::Function(_) | Token::BlockOpen => depth += 1,
            Token::ParenClose | Token::BracketClose | Token::BlockClose => depth = depth.saturating_sub(1),
            _ => {}
        }
        value.push(t);
    }
    while matches!(value.last(), Some(Token::WhiteSpace)) {
        value.pop();
    }
    while matches!(value.first(), Some(Token::WhiteSpace)) {
        value.remove(0);
    }
    let n = value.len();
    let important = n >= 2
        && matches!(&value[n - 2], Token::Delim('!'))
        && matches!(&value[n - 1], Token::Ident(s) if s.eq_ignore_ascii_case("important"));
    if important {
        value.pop();
        value.pop();
        while matches!(value.last(), Some(Token::WhiteSpace)) {
            value.pop();
        }
    }
    (value, important)
}

/// @규칙 하나를 건너뛴다 (`@import …;` 처럼 `;` 로 끝나거나 `@media … { … }` 처럼 블록을 가진다).
fn skip_at_rule(p: &mut Parser, errors: &mut Vec<(usize, String)>) {
    let mut depth = 0usize;
    loop {
        match p.next_including_whitespace() {
            Token::Eof => {
                errors.push((p.line(), "eof-in-at-rule".to_string()));
                return;
            }
            Token::Semicolon if depth == 0 => return,
            Token::BlockOpen => depth += 1,
            Token::BlockClose => {
                // 블록을 닫는 `}` (깊이 1 → 0) 에서 끝난다. 블록 없이 바로 온 `}` 도 끝이다.
                depth = depth.saturating_sub(1);
                if depth == 0 {
                    return;
                }
            }
            _ => {}
        }
    }
}
