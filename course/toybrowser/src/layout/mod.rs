//! 블록 레이아웃 — Servo `components/layout/flow/construct.rs`(박스 트리 구축)와 `flow/mod.rs`(블록 서식)의 축소판.
//!
//! DOM 요소 ↔ 박스는 1:1 이 아니다: `display: none` 인 요소는 박스를 만들지 않고, 텍스트 노드는
//! 부모의 익명 박스가 된다. 여기서는 모든 박스를 블록으로 쌓는다(인라인·float·flex·table 은 없다).

use std::rc::Rc;

use crate::dom::{Dom, NodeData, NodeId};
use crate::style::cascade::Display;
use crate::style::{label, ComputedValues};

/// 글자 한 줄의 높이 = font-size × LINE_HEIGHT
pub const LINE_HEIGHT: f32 = 1.4;

/// 글자 폭: 한글·한자 등은 1em, 그 밖의 글자는 0.5em, 공백은 0.3em 으로 잡는다 (글꼴이 없다).
fn char_em(c: char) -> f32 {
    if c.is_whitespace() {
        0.3
    } else if c as u32 >= 0x1100 {
        1.0
    } else {
        0.5
    }
}

#[derive(Debug, Clone)]
pub enum BoxKind {
    /// 블록 컨테이너: 자식 박스를 위에서 아래로 쌓는다
    Block,
    /// 글자 (익명 박스). Servo 의 텍스트 런에 해당.
    Text(String),
}

#[derive(Debug)]
pub struct BoxNode {
    pub kind: BoxKind,
    pub node: NodeId,
    pub name: String,
    pub style: Rc<ComputedValues>,
    /// 포함 블록의 왼쪽 위 기준 (px)
    pub x: f32,
    pub y: f32,
    pub width: f32,
    pub height: f32,
    pub children: Vec<BoxNode>,
}

impl BoxNode {
    pub fn dump(&self, indent: usize) -> String {
        let pad = " ".repeat(indent * 2);
        let mut out = match &self.kind {
            BoxKind::Block => format!(
                "{}block {:<18} x={:<5.0} y={:<5.0} w={:<5.0} h={:.0}\n",
                pad, self.name, self.x, self.y, self.width, self.height
            ),
            BoxKind::Text(t) => {
                let shown: String = t.chars().take(18).collect();
                format!(
                    "{}text  {:<18} x={:<5.0} y={:<5.0} w={:<5.0} h={:.0}\n",
                    pad, format!("\"{}\"", shown), self.x, self.y, self.width, self.height
                )
            }
        };
        for c in &self.children {
            out.push_str(&c.dump(indent + 1));
        }
        out
    }
}

/// DOM 에서 박스 트리를 만든다 (`FlowConstructor::construct`). 루트는 `html` 요소다.
pub fn build_box_tree(dom: &Dom) -> Option<BoxNode> {
    let root = dom.children(dom.document()).find(|c| dom.is_element(*c))?;
    build_element(dom, root)
}

fn build_element(dom: &Dom, node: NodeId) -> Option<BoxNode> {
    let e = dom.element(node)?;
    let style = e.style.clone().unwrap_or_else(|| Rc::new(ComputedValues::initial()));
    if style.display == Display::None {
        // display: none: 이 요소와 자손은 박스를 만들지 않는다 (서브트리 전체가 사라진다)
        return None;
    }
    let mut b = BoxNode {
        kind: BoxKind::Block,
        node,
        name: label(dom, node),
        style: style.clone(),
        x: 0.0,
        y: 0.0,
        width: 0.0,
        height: 0.0,
        children: Vec::new(),
    };
    for child in dom.children(node) {
        match dom.data(child) {
            NodeData::Text(t) => {
                let text = t.trim();
                if !text.is_empty() {
                    b.children.push(BoxNode {
                        kind: BoxKind::Text(text.to_string()),
                        node: child,
                        name: "text".to_string(),
                        style: style.clone(),
                        x: 0.0,
                        y: 0.0,
                        width: 0.0,
                        height: 0.0,
                        children: Vec::new(),
                    });
                }
            }
            NodeData::Element(_) => {
                if let Some(c) = build_element(dom, child) {
                    b.children.push(c);
                }
            }
            _ => {}
        }
    }
    Some(b)
}

/// 블록 서식: 자식을 위에서 아래로 쌓고 자신의 높이를 정한다 (`assign_block_size`).
/// 반환값은 콘텐츠 높이다. `x`·`y` 는 포함 블록의 왼쪽 위 기준, `width` 는 이용 가능한 폭.
pub fn layout(b: &mut BoxNode, x: f32, y: f32, width: f32) -> f32 {
    b.x = x;
    b.y = y;
    b.width = width;
    let mut cursor = y;
    for child in &mut b.children {
        match &child.kind {
            BoxKind::Text(_) => {
                let (w, h) = text_size(child, width);
                child.x = x;
                child.y = cursor;
                child.width = w;
                child.height = h;
                cursor += h;
            }
            BoxKind::Block => {
                cursor += child.style.margin_top;
                let h = layout(child, x, cursor, width);
                cursor += h + child.style.margin_bottom;
            }
        }
    }
    b.height = cursor - y;
    b.height
}

/// 글자 박스의 크기: 폭이 모자라면 줄을 바꾼다 (`inline/layout.rs` 대신 글자 수로만 잡는다).
fn text_size(b: &BoxNode, available: f32) -> (f32, f32) {
    let BoxKind::Text(text) = &b.kind else { return (0.0, 0.0) };
    let em = b.style.font_size;
    let total_px: f32 = text.chars().map(|c| char_em(c) * em).sum();
    let lines = ((total_px / available).ceil() as usize).max(1);
    (total_px.min(available), lines as f32 * em * LINE_HEIGHT)
}
