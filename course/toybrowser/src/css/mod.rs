//! CSS: 토큰화 → 구문 분석. cssparser `src/` 와 Stylo `style/stylesheets/` 에 해당.
//!
//! | 여기 | 원본 |
//! |---|---|
//! | `tokenizer::Tokenizer`, `tokenizer::Token` | cssparser `src/tokenizer.rs` |
//! | `parser::Parser` | cssparser `src/parser.rs` |
//! | `stylesheet::parse_stylesheet` | cssparser `src/rules_and_declarations.rs`, Stylo `stylesheets/rule_parser.rs` |

pub mod parser;
pub mod stylesheet;
pub mod tokenizer;

pub use stylesheet::{parse_stylesheet, Declaration, Rule, Stylesheet};
use tokenizer::Token;

/// 토큰 목록을 CSS 글자로 되돌린다 (출력용). 쉼표와 괄호 앞뒤 공백은 떼는다.
pub fn show_value(tokens: &[Token]) -> String {
    let mut out = String::new();
    for (i, t) in tokens.iter().enumerate() {
        let piece = match t {
            Token::WhiteSpace => {
                if out.is_empty() {
                    continue;
                }
                " ".to_string()
            }
            Token::Ident(s) => s.clone(),
            Token::Function(s) => format!("{}(", s),
            Token::Hash(s) => format!("#{}", s),
            Token::Str(s) => format!("{:?}", s),
            Token::Delim(c) => c.to_string(),
            Token::Number(n) => format!("{}", n),
            Token::Percentage(n) => format!("{}%", n),
            Token::Dimension(n, u) => format!("{}{}", n, u),
            Token::Comma => ",".to_string(),
            Token::Colon => ":".to_string(),
            Token::Semicolon => ";".to_string(),
            Token::ParenOpen => "(".to_string(),
            Token::ParenClose => ")".to_string(),
            Token::BracketOpen => "[".to_string(),
            Token::BracketClose => "]".to_string(),
            other => tokenizer::show(other),
        };
        let glue = if i == 0 || out.ends_with(' ') || out.ends_with('(') || piece == "," || piece == ")" {
            ""
        } else {
            " "
        };
        out.push_str(glue);
        out.push_str(&piece);
    }
    out.trim().to_string()
}
