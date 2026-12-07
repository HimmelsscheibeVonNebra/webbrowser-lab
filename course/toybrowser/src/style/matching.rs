//! 셀렉터 매칭 — Stylo `selectors/matching.rs` 의 `matches_selector`·`matches_complex_selector`.
//!
//! 복합(복합 셀렉터 여러 개) 셀렉터는 오른쪽부터 맞춘다. 주어진 요소가 맨 오른쪽 복합 셀렉터에
//! 맞지 않으면 바로 거짓이다 — 대부분의 요소는 여기서 끝난다. 맞으면 결합자를 따라 위로 올라간다.

use super::selector::{Combinator, CompoundSelector, Component, Selector};
use crate::dom::{Dom, NodeId};

/// 요소가 복합 셀렉터 하나(공백 없이 이어 붙은 단순 셀렉터들)에 맞는가. 전부 맞아야 참이다.
fn matches_compound(dom: &Dom, elem: NodeId, compound: &CompoundSelector) -> bool {
    let Some(e) = dom.element(elem) else { return false };
    compound.components.iter().all(|c| match c {
        Component::Type(name) => e.name == *name,
        Component::Universal => true,
        Component::Id(id) => e.attr("id") == Some(id.as_str()),
        Component::Class(class) => e.classes().any(|c| c == class),
    })
}

/// 요소가 셀렉터에 맞는가 (`matches_selector`).
pub fn matches_selector(dom: &Dom, elem: NodeId, selector: &Selector) -> bool {
    // 1) 주어진 요소가 맨 오른쪽 복합 셀렉터에 맞는가
    if !matches_compound(dom, elem, &selector.compounds[0]) {
        return false;
    }
    // 2) 결합자를 따라 조상으로 올라가며 나머지 복합 셀렉터에 맞는 조상이 있는가
    let mut candidate = elem;
    for (i, combinator) in selector.combinators.iter().enumerate() {
        let target = &selector.compounds[i + 1];
        let found = match combinator {
            Combinator::Child => dom
                .parent(candidate)
                .filter(|p| dom.is_element(*p))
                .filter(|p| matches_compound(dom, *p, target)),
            Combinator::Descendant => {
                let mut cur = dom.parent(candidate);
                let mut found = None;
                while let Some(p) = cur {
                    if dom.is_element(p) && matches_compound(dom, p, target) {
                        found = Some(p);
                        break;
                    }
                    cur = dom.parent(p);
                }
                found
            }
        };
        match found {
            Some(p) => candidate = p,
            None => return false,
        }
    }
    true
}
