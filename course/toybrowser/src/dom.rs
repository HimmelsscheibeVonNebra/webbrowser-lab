//! DOM: 노드들이 이루는 나무 — Servo `components/script/dom/{node,element,document}.rs` 의 축소판.
//!
//! Servo 의 `Node` 는 부모·첫 자식·마지막 자식·앞·뒤 형제를 `Option<NodeRef>` 로 들고 있고
//! `NodeData` 열거형이 종류를 정한다(`Document`, `Element`, `Text`, `Comment`). 여기서는 참조 대신
//! 벡터의 인덱스 `NodeId` 를 쓴다. GC 가 없어도 노드가 사라지지 않는다.

use std::borrow::Cow;
use std::fmt;
use std::rc::Rc;

use crate::html::tokenizer::Attribute;
use crate::html::tree_builder::{NodeOrText, TreeSink};
use crate::style::ComputedValues;

/// 노드의 참조. `Dom` 벡터의 인덱스다.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub struct NodeId(pub usize);

/// 요소가 가진 속성 하나. 토크나이저의 `Attribute` 를 그대로 쓴다.

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum QuirksMode {
    Quirks,
    LimitedQuirks,
    NoQuirks,
}

pub struct Document {
    pub quirks_mode: QuirksMode,
}

pub struct Element {
    /// 소문자 태그 이름 (`LocalName`).
    pub name: String,
    pub attrs: Vec<Attribute>,
    /// 계산된 스타일. 스타일 단계가 채운다(Servo `Element::style`).
    pub style: Option<Rc<ComputedValues>>,
}

impl Element {
    pub fn attr(&self, name: &str) -> Option<&str> {
        self.attrs.iter().find(|a| a.name == name).map(|a| a.value.as_str())
    }
    /// `class` 속성을 공백으로 가른다.
    pub fn classes(&self) -> impl Iterator<Item = &str> {
        self.attr("class").unwrap_or("").split_whitespace()
    }
}

/// 노드의 종류와 그 데이터 (`NodeData`).
pub enum NodeData {
    Document(Document),
    DocumentType(String),
    Element(Element),
    Text(String),
    Comment(String),
}

/// 나무의 딸린 순서 (`Node` 의 `parent`, `first_child`, `last_child`, `next_sibling`, `prev_sibling`).
pub struct Node {
    pub parent: Option<NodeId>,
    pub first_child: Option<NodeId>,
    pub last_child: Option<NodeId>,
    pub prev_sibling: Option<NodeId>,
    pub next_sibling: Option<NodeId>,
    pub data: NodeData,
}

#[derive(Default)]
pub struct Dom {
    pub nodes: Vec<Node>,
    /// 파서가 적은 구문 오류 (`TreeSink::parse_error`).
    pub errors: Vec<String>,
}

impl Dom {
    /// 문서 노드 하나만 가진 나무를 만든다.
    pub fn new() -> Dom {
        let mut dom = Dom::default();
        dom.new_node(NodeData::Document(Document {
            quirks_mode: QuirksMode::NoQuirks,
        }));
        dom
    }

    pub fn document(&self) -> NodeId {
        NodeId(0)
    }

    pub fn new_node(&mut self, data: NodeData) -> NodeId {
        self.nodes.push(Node {
            parent: None,
            first_child: None,
            last_child: None,
            prev_sibling: None,
            next_sibling: None,
            data,
        });
        NodeId(self.nodes.len() - 1)
    }

    pub fn new_element(&mut self, name: &str, attrs: Vec<Attribute>) -> NodeId {
        self.new_node(NodeData::Element(Element {
            name: name.to_string(),
            attrs,
            style: None,
        }))
    }

    pub fn data(&self, id: NodeId) -> &NodeData {
        &self.nodes[id.0].data
    }

    pub fn parent(&self, id: NodeId) -> Option<NodeId> {
        self.nodes[id.0].parent
    }

    /// 요소 노드인가.
    pub fn is_element(&self, id: NodeId) -> bool {
        matches!(self.data(id), NodeData::Element(_))
    }

    /// 요소의 이름. 요소가 아니면 빈 문자열.
    pub fn elem_name(&self, id: NodeId) -> &str {
        match self.data(id) {
            NodeData::Element(e) => &e.name,
            _ => "",
        }
    }

    pub fn element(&self, id: NodeId) -> Option<&Element> {
        match self.data(id) {
            NodeData::Element(e) => Some(e),
            _ => None,
        }
    }

    pub fn element_mut(&mut self, id: NodeId) -> Option<&mut Element> {
        match &mut self.nodes[id.0].data {
            NodeData::Element(e) => Some(e),
            _ => None,
        }
    }

    pub fn children(&self, id: NodeId) -> impl Iterator<Item = NodeId> + '_ {
        let mut next = self.nodes[id.0].first_child;
        std::iter::from_fn(move || {
            let n = next?;
            next = self.nodes[n.0].next_sibling;
            Some(n)
        })
    }

    /// `id` 가 `other` 의 조상(자기 자신 포함)인가.
    pub fn is_ancestor(&self, id: NodeId, mut other: NodeId) -> bool {
        loop {
            if other == id {
                return true;
            }
            match self.parent(other) {
                Some(p) => other = p,
                None => return false,
            }
        }
    }

    // ---- 나무 바꾸기 (DOM 의 전처리 단계: `append`, `insert_before`, `remove`)

    /// 부모가 없는 노드 `child` 를 `parent` 의 마지막 자식으로 붙인다.
    pub fn append_node(&mut self, parent: NodeId, child: NodeId) {
        debug_assert!(self.parent(child).is_none());
        let last = self.nodes[parent.0].last_child;
        self.nodes[child.0].parent = Some(parent);
        self.nodes[child.0].prev_sibling = last;
        match last {
            Some(l) => self.nodes[l.0].next_sibling = Some(child),
            None => self.nodes[parent.0].first_child = Some(child),
        }
        self.nodes[parent.0].last_child = Some(child);
    }

    /// 텍스트를 `parent` 의 끝에 붙인다. 마지막 자식이 텍스트 노드면 거기에 이어 붙인다.
    /// (인접한 텍스트 노드는 하나로 합친다 — `TreeSink::append` 의 약속.)
    pub fn append_text(&mut self, parent: NodeId, text: &str) {
        if let Some(last) = self.nodes[parent.0].last_child {
            if let NodeData::Text(t) = &mut self.nodes[last.0].data {
                t.push_str(text);
                return;
            }
        }
        let node = self.new_node(NodeData::Text(text.to_string()));
        self.append_node(parent, node);
    }

    /// 부모가 없는 노드 `node` 를 `sibling` 바로 앞에 넣는다.
    pub fn insert_before(&mut self, sibling: NodeId, node: NodeId) {
        debug_assert!(self.parent(node).is_none());
        let parent = self.nodes[sibling.0].parent.expect("sibling has no parent");
        let prev = self.nodes[sibling.0].prev_sibling;
        self.nodes[node.0].parent = Some(parent);
        self.nodes[node.0].prev_sibling = prev;
        self.nodes[node.0].next_sibling = Some(sibling);
        match prev {
            Some(p) => self.nodes[p.0].next_sibling = Some(node),
            None => self.nodes[parent.0].first_child = Some(node),
        }
        self.nodes[sibling.0].prev_sibling = Some(node);
    }

    /// 텍스트를 `sibling` 앞에 넣는다. 앞의 형제가 텍스트 노드면 거기에 이어 붙인다.
    pub fn insert_text_before(&mut self, sibling: NodeId, text: &str) {
        if let Some(prev) = self.nodes[sibling.0].prev_sibling {
            if let NodeData::Text(t) = &mut self.nodes[prev.0].data {
                t.push_str(text);
                return;
            }
        }
        let node = self.new_node(NodeData::Text(text.to_string()));
        self.insert_before(sibling, node);
    }

    /// 노드를 부모에게서 뗀다. 자손은 그대로 딸려 있다.
    pub fn remove(&mut self, id: NodeId) {
        let node = &mut self.nodes[id.0];
        let (parent, prev, next) = (node.parent, node.prev_sibling, node.next_sibling);
        let Some(parent) = parent else { return };
        match (prev, next) {
            (Some(p), Some(n)) => {
                self.nodes[p.0].next_sibling = Some(n);
                self.nodes[n.0].prev_sibling = Some(p);
            }
            (Some(p), None) => {
                self.nodes[p.0].next_sibling = None;
                self.nodes[parent.0].last_child = Some(p);
            }
            (None, Some(n)) => {
                self.nodes[n.0].prev_sibling = None;
                self.nodes[parent.0].first_child = Some(n);
            }
            (None, None) => {
                self.nodes[parent.0].first_child = None;
                self.nodes[parent.0].last_child = None;
            }
        }
        let node = &mut self.nodes[id.0];
        node.parent = None;
        node.prev_sibling = None;
        node.next_sibling = None;
    }

    /// `node` 의 자식들을 모두 `new_parent` 의 끝으로 옮긴다.
    pub fn reparent_children(&mut self, node: NodeId, new_parent: NodeId) {
        let mut moved = Vec::new();
        for child in self.children(node).collect::<Vec<_>>() {
            self.remove(child);
            moved.push(child);
        }
        for child in moved {
            self.append_node(new_parent, child);
        }
    }

    /// 자손 텍스트 노드의 글자를 모두 이은 것 (`Node::text_content`).
    pub fn text_content(&self, id: NodeId) -> String {
        match self.data(id) {
            NodeData::Text(t) => t.clone(),
            NodeData::Element(_) | NodeData::Document(_) | NodeData::DocumentType(_) => {
                self.children(id).map(|c| self.text_content(c)).collect()
            }
            NodeData::Comment(_) => String::new(),
        }
    }

    /// 나무를 들여쓰기로 그린다. `skip_ws` 면 공백만 든 텍스트 노드는 뺀다.
    pub fn dump(&self, id: NodeId, skip_ws: bool) -> String {
        let mut out = String::new();
        self.dump_into(id, 0, skip_ws, &mut out);
        out
    }

    fn dump_into(&self, id: NodeId, depth: usize, skip_ws: bool, out: &mut String) {
        out.push_str(&"  ".repeat(depth));
        out.push_str(&self.describe(id));
        out.push('\n');
        for child in self.children(id) {
            if skip_ws {
                if let NodeData::Text(t) = self.data(child) {
                    if t.chars().all(char::is_whitespace) {
                        continue;
                    }
                }
            }
            self.dump_into(child, depth + 1, skip_ws, out);
        }
    }

    /// 노드 한 줄: 요소는 이름과 속성, 나머지는 종류와 글자.
    pub fn describe(&self, id: NodeId) -> String {
        match self.data(id) {
            NodeData::Document(_) => "#document".to_string(),
            NodeData::DocumentType(name) => format!("<!DOCTYPE {}>", name),
            NodeData::Element(e) => {
                let mut s = String::new();
                for a in &e.attrs {
                    s.push_str(&format!(" {}=\"{}\"", a.name, a.value));
                }
                format!("<{}{}>", e.name, s)
            }
            NodeData::Text(t) => format!("#text {:?}", t.replace('\n', "⏎")),
            NodeData::Comment(c) => format!("#comment {:?}", c.replace('\n', "⏎")),
        }
    }
}

impl fmt::Debug for Dom {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        write!(f, "{}", self.dump(self.document(), true))
    }
}

// ---- 트리 빌더의 싱크로서: Servo `script/dom/servoparser/mod.rs` 의 `impl TreeSink for Sink`

impl TreeSink for Dom {
    type Handle = NodeId;

    fn parse_error(&mut self, msg: Cow<'static, str>) {
        self.errors.push(msg.into_owned());
    }

    fn get_document(&self) -> NodeId {
        self.document()
    }

    fn elem_name<'a>(&'a self, target: &'a NodeId) -> &'a str {
        Dom::elem_name(self, *target)
    }

    fn create_element(&mut self, name: &str, attrs: Vec<Attribute>) -> NodeId {
        self.new_element(name, attrs)
    }

    fn create_comment(&mut self, text: String) -> NodeId {
        self.new_node(NodeData::Comment(text))
    }

    fn append(&mut self, parent: &NodeId, child: NodeOrText<NodeId>) {
        match child {
            NodeOrText::AppendNode(node) => self.append_node(*parent, node),
            NodeOrText::AppendText(text) => self.append_text(*parent, &text),
        }
    }

    /// 표에 부모가 있으면 표 앞(형제)에, 없으면 표 앞의 요소 끝에 넣는다.
    fn append_based_on_parent_node(
        &mut self,
        element: &NodeId,
        prev_element: &NodeId,
        child: NodeOrText<NodeId>,
    ) {
        if self.parent(*element).is_some() {
            match child {
                NodeOrText::AppendNode(node) => self.insert_before(*element, node),
                NodeOrText::AppendText(text) => self.insert_text_before(*element, &text),
            }
        } else {
            match child {
                NodeOrText::AppendNode(node) => self.append_node(*prev_element, node),
                NodeOrText::AppendText(text) => self.append_text(*prev_element, &text),
            }
        }
    }

    fn append_doctype_to_document(&mut self, name: String) {
        let doctype = self.new_node(NodeData::DocumentType(name));
        self.append_node(self.document(), doctype);
    }

    fn set_quirks_mode(&mut self, mode: QuirksMode) {
        if let NodeData::Document(d) = &mut self.nodes[0].data {
            d.quirks_mode = mode;
        }
    }

    fn add_attrs_if_missing(&mut self, target: &NodeId, attrs: Vec<Attribute>) {
        if let Some(e) = self.element_mut(*target) {
            for attr in attrs {
                if e.attr(&attr.name).is_none() {
                    e.attrs.push(attr);
                }
            }
        }
    }

    fn remove_from_parent(&mut self, target: &NodeId) {
        self.remove(*target);
    }

    fn reparent_children(&mut self, node: &NodeId, new_parent: &NodeId) {
        Dom::reparent_children(self, *node, *new_parent);
    }
}
