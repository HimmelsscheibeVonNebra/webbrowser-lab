//! 셀렉터 — Stylo(`selectors/parser.rs`)의 `Selector`·`Component`·`Combinator`·`Specificity` 축소판.
//!
//! Stylo 의 셀렉터는 `Component` 하나가 단순 셀렉터·결합자 둘 다 나타내는 평평한 목록이고,
//! 매칭은 `next_sequence()` 로 오른쪽(주어진 요소)부터 왼쪽으로 읽는다. 여기서는 복합 셀렉터
//!(`CompoundSelector`)와 결합자(`Combinator`)를 번갈아 놓은 두 벡터로 같은 순서를 표현한다.

use crate::css::tokenizer::{show, Token};

/// 복합 셀렉터를 이루는 단순 셀렉터 (cssparser `SimpleSelector`, Stylo `Component`)
#[derive(Debug, Clone, PartialEq)]
pub enum Component {
    /// `div`
    Type(String),
    /// `*`
    Universal,
    /// `#id`
    Id(String),
    /// `.class`
    Class(String),
}

/// 공백 없이 이어 붙은 단순 셀렉터들: `div.menu#main`
#[derive(Debug, Clone, PartialEq)]
pub struct CompoundSelector {
    pub components: Vec<Component>,
}

/// 결합자. 이 장난감은 자손(`A B`)과 자식(`A > B`)만 안다.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Combinator {
    Descendant,
    Child,
}

/// 복합 셀렉터와 결합자. `compounds[0]` 이 맨 오른쪽(주어진 요소에 맞추는 쪽)이고 왼쪽으로 간다.
#[derive(Debug, Clone, PartialEq)]
pub struct Selector {
    pub compounds: Vec<CompoundSelector>,
    /// `combinators[i]` 는 `compounds[i]` 와 `compounds[i + 1]` 사이의 결합자
    pub combinators: Vec<Combinator>,
    /// 원래 글자 (출력용)
    pub text: String,
}

/// 명시성 (a, b, c) — id, 클래스류, 요소 셀렉터의 수. `Ord` 가 이 순서를 비교한다.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct Specificity {
    pub id_selectors: u32,
    pub class_like_selectors: u32,
    pub element_selectors: u32,
}

impl Specificity {
    pub fn is_empty(&self) -> bool {
        self.id_selectors == 0 && self.class_like_selectors == 0 && self.element_selectors == 0
    }
}

impl std::fmt::Display for Specificity {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "({},{},{})", self.id_selectors, self.class_like_selectors, self.element_selectors)
    }
}

/// 선택자 하나를 토큰에서 만든다. Stylo `Selector::parse` 의 `parse_complex_selector` 에 해당.
/// 못 만들면 `Err(이유)` — 규칙은 살리고 이 선택자만 버린다.
pub fn parse_selector(tokens: &[Token]) -> Result<Selector, String> {
    let mut compounds: Vec<CompoundSelector> = Vec::new();
    let mut combinators: Vec<Combinator> = Vec::new();
    // 직전에 본 결합자. 공백은 "일단 자손"이고 바로 뒤에 `>` 가 오면 자식으로 바뀐다.
    let mut pending: Option<Combinator> = None;
    let mut i = 0;
    while i < tokens.len() {
        let component = match &tokens[i] {
            Token::WhiteSpace => {
                if !compounds.is_empty() && pending.is_none() {
                    pending = Some(Combinator::Descendant);
                }
                i += 1;
                continue;
            }
            Token::Delim('>') => {
                if compounds.is_empty() {
                    return Err("combinator-at-start".to_string());
                }
                pending = Some(Combinator::Child);
                i += 1;
                continue;
            }
            Token::Ident(name) => Component::Type(name.to_ascii_lowercase()),
            Token::Delim('*') => Component::Universal,
            Token::Hash(id) => Component::Id(id.clone()),
            Token::Delim('.') => {
                i += 1;
                match tokens.get(i) {
                    Some(Token::Ident(name)) => Component::Class(name.clone()),
                    _ => return Err("class-name-expected".to_string()),
                }
            }
            t => return Err(format!("unsupported-token ({})", show(t))),
        };
        i += 1;
        if let Some(c) = pending.take() {
            combinators.push(c);
        }
        if compounds.len() == combinators.len() {
            compounds.push(CompoundSelector { components: Vec::new() });
        }
        compounds.last_mut().unwrap().components.push(component);
    }
    if compounds.is_empty() {
        return Err("empty-selector".to_string());
    }
    let text = tokens
        .iter()
        .map(|t| match t {
            Token::WhiteSpace => " ".to_string(),
            Token::Ident(s) | Token::Hash(s) => s.clone(),
            Token::Delim(c) => c.to_string(),
            other => show(other),
        })
        .collect::<String>()
        .trim()
        .to_string();
    // 토큰은 왼쪽부터 읽었지만 매칭은 오른쪽부터 한다: compounds[0] 이 맨 오른쪽이 되도록 뒤집는다.
    compounds.reverse();
    combinators.reverse();
    Ok(Selector { compounds, combinators, text })
}

impl Selector {
    /// 명시성: id → a, 클래스·속성·류 가상 클래스 → b, 요소 → c (`*` 는 세지 않는다)
    pub fn specificity(&self) -> Specificity {
        let mut s = Specificity { id_selectors: 0, class_like_selectors: 0, element_selectors: 0 };
        for compound in &self.compounds {
            for c in &compound.components {
                match c {
                    Component::Id(_) => s.id_selectors += 1,
                    Component::Class(_) => s.class_like_selectors += 1,
                    Component::Type(_) => s.element_selectors += 1,
                    Component::Universal => {}
                }
            }
        }
        s
    }
}
