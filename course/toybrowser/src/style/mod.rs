//! 스타일: 셀렉터 → 매칭 → 캐스케이드. Stylo `selectors/`(셀렉터)와 `style/`(stylist, cascade)에 해당.
//!
//! | 여기 | Stylo |
//! |---|---|
//! | `selector::parse_selector` | `selectors/parser.rs` |
//! | `matching::matches_selector` | `selectors/matching.rs` |
//! | `style_document` | `style/stylist.rs` + `style/traversal.rs` (DOM 을 내려가며 규칙을 모은다) |
//! | `cascade::cascade` | `style/properties/cascade.rs` |

pub mod cascade;
pub mod matching;
pub mod selector;

use std::rc::Rc;

use crate::css::stylesheet::Rule;
use crate::css::Stylesheet;
use crate::dom::{Dom, NodeData, NodeId};
pub use cascade::ComputedValues;
use selector::Specificity;

/// 요소에 맞은 규칙 하나 (출력용)
#[derive(Debug, Clone)]
pub struct Hit {
    pub selector: String,
    pub specificity: Specificity,
    /// 스타일시트 전체에서 규칙이 나온 순서
    pub order: usize,
}

#[derive(Debug, Clone)]
pub struct ElementStyle {
    pub node: NodeId,
    pub label: String,
    pub hits: Vec<Hit>,
    pub computed: String,
}

/// `div#menu.active` 꼴의 이름
pub fn label(dom: &Dom, id: NodeId) -> String {
    let Some(e) = dom.element(id) else { return String::new() };
    let id = e.attr("id").map(|i| format!("#{}", i)).unwrap_or_default();
    let classes = e.classes().map(|c| format!(".{}", c)).collect::<String>();
    format!("{}{}{}", e.name, id, classes)
}

/// 문서 안의 `<style>` 요소들의 내용 (문서 순서). Servo `script/css/stylesheet_loader.rs` 의 인라인 시트.
pub fn inline_stylesheets(dom: &Dom) -> Vec<String> {
    let mut out = Vec::new();
    for (i, node) in dom.nodes.iter().enumerate() {
        if let NodeData::Element(e) = &node.data {
            if e.name == "style" {
                out.push(dom.text_content(NodeId(i)));
            }
        }
    }
    out
}

/// 사용자 에이전트 스타일시트 (Servo `resources/user-agent.css`·`html.css` 의 축소판).
/// 캐스케이드에서 UA 원천은 저자 원천보다 먼저다 — 저자가 뭘 쓰든 저자가 이긴다.
pub const UA_STYLESHEET: &str = "\
head, title, style, script, meta, link, base { display: none }
html, body, div, p, ul, ol, li, h1, h2, h3, h4, h5, h6, blockquote, pre, section, article, \
header, footer, nav, table, thead, tbody, tr, td, th, dl, dt, dd, hr { display: block }
h1 { font-size: 32px; font-weight: 700; margin-top: 21px; margin-bottom: 21px }
h2 { font-size: 24px; font-weight: 700 }
p, ul, ol, blockquote { margin-top: 16px; margin-bottom: 16px }
body { color: #000000 }
";

/// 모든 요소의 스타일을 계산해 `Element::style` 에 넣는다 (`Stylist::style_element`… 문서 전체는 `traverse_dom`).
/// 요소는 반드시 부모 다음에 온다 — 상속은 부모의 계산된 값을 그대로 복사하는 것이다.
pub fn style_document(dom: &mut Dom, sheets: &[Stylesheet]) -> Vec<ElementStyle> {
    // 규칙을 (시트 순서, 규칙 순서)로 편평하게 놓는다. `order` 가 캐스케이드의 "소스 순서"다.
    let mut rules: Vec<(Specificity, selector::Selector, &Rule, usize)> = Vec::new();
    let mut order = 0;
    for sheet in sheets {
        for rule in &sheet.rules {
            for sel in &rule.selectors {
                rules.push((sel.specificity(), sel.clone(), rule, order));
                order += 1;
            }
        }
    }
    let mut out = Vec::new();
    visit(dom, dom.document(), None, &rules, &mut out);
    out
}

fn visit(
    dom: &mut Dom,
    id: NodeId,
    parent: Option<&ComputedValues>,
    rules: &[(Specificity, selector::Selector, &Rule, usize)],
    out: &mut Vec<ElementStyle>,
) {
    let mut own: Option<Rc<ComputedValues>> = None;
    if dom.is_element(id) {
        // 1) 매칭: 이 요소에 맞는 규칙을 모은다
        let mut hits = Vec::new();
        let mut entries: Vec<cascade::CascadeEntry> = Vec::new();
        for (specificity, sel, rule, order) in rules {
            if matching::matches_selector(dom, id, sel) {
                hits.push(Hit { selector: sel.text.clone(), specificity: *specificity, order: *order });
                for d in &rule.declarations {
                    entries.push(cascade::CascadeEntry { specificity: *specificity, order: *order, declaration: d });
                }
            }
        }
        // 2) 캐스케이드: 부모의 계산된 값에서 시작해 이긴 선언을 덮어쓴다
        let cv = Rc::new(cascade::cascade(parent, &mut entries));
        out.push(ElementStyle { node: id, label: label(dom, id), hits, computed: cv.to_css() });
        own = Some(cv);
    }
    // 3) 자식으로 내려간다 (텍스트 노드는 부모 스타일을 그대로 물려받는다)
    let child_parent = own.as_deref().or(parent);
    let children: Vec<NodeId> = dom.children(id).collect();
    for child in children {
        visit(dom, child, child_parent, rules, out);
    }
    // 4) 계산 결과를 요소에 붙인다 (`Element::style`)
    if let (Some(cv), Some(e)) = (own, dom.element_mut(id)) {
        e.style = Some(cv);
    }
}
