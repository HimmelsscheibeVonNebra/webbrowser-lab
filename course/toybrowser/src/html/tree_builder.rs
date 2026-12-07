//! 장난감 HTML 트리 빌더 — html5ever `src/tree_builder/{mod,rules,types,tag_sets}.rs` 의 축소판.
//!
//! 토크나이저의 싱크다(`impl TokenSink`). 토큰을 받아 "삽입 모드"(insertion mode) 별 규칙으로
//! 나무를 만든다. DOM 을 모른다: 나무를 바꾸는 일은 모두 `TreeSink` 트레이트에 맡긴다
//! (markup5ever `interface/tree_builder.rs`). Servo 에서는 `script/dom/servoparser/mod.rs` 의
//! `impl TreeSink for Sink` 가 그 일을 한다.
//!
//! 스펙의 삽입 모드 중 13 개만 있다. 없는 것: 프레임셋 3 개, `select` 2 개, `template`,
//! `noscript`, `caption`·`colgroup`(여기서는 각각 InBody·InTable 에서 처리한다).

use std::borrow::Cow;

use super::tokenizer::{show, Attribute, RawKind, Tag, TagKind, Token, TokenSink, TokenSinkResult};
use crate::dom::QuirksMode;

// ---- 태그 묶음 (`tree_builder/tag_sets.rs`): 모두 소문자 태그 이름이다.

/// 기본 범위의 경계 요소. 스택을 훑다가 이것을 만나면 그 위는 보지 않는다.
pub const DEFAULT_SCOPE: &[&str] = &["applet", "caption", "html", "table", "td", "th", "marquee", "object"];
/// 목록 항목 범위 = 기본 범위 + 이것들.
pub const LIST_ITEM_SCOPE: &[&str] = &["ol", "ul"];
/// 단추 범위 = 기본 범위 + 이것.
pub const BUTTON_SCOPE: &[&str] = &["button"];
/// 표 범위.
pub const TABLE_SCOPE: &[&str] = &["html", "table"];
const TABLE_CONTEXT: &[&str] = &["html", "table"];
const TABLE_BODY_CONTEXT: &[&str] = &["html", "table", "tbody", "tfoot", "thead"];
const TABLE_ROW_CONTEXT: &[&str] = &["html", "table", "tbody", "tfoot", "thead", "tr"];
const TABLE_OUTER: &[&str] = &["table", "tbody", "tfoot", "thead", "tr"];

/// 서식 요소: "활성 서식 요소 목록" 에 들어가 나중에 다시 열릴 수 있다.
pub const FORMATTING: &[&str] = &[
    "a", "b", "big", "code", "em", "font", "i", "nobr", "s", "small", "strike", "strong", "tt", "u",
];
/// 특별한 요소: 닫는 태그를 찾아 스택을 위로 갈 때 이것을 지나치지 않는다.
pub const SPECIAL: &[&str] = &[
    "address", "applet", "area", "article", "aside", "base", "basefont", "bgsound", "blockquote",
    "body", "br", "button", "caption", "center", "col", "colgroup", "dd", "details", "dir", "div",
    "dl", "dt", "embed", "fieldset", "figcaption", "figure", "footer", "form", "frame", "frameset",
    "h1", "h2", "h3", "h4", "h5", "h6", "head", "header", "hgroup", "hr", "html", "iframe", "img",
    "input", "keygen", "li", "link", "listing", "main", "marquee", "menu", "meta", "nav", "noembed",
    "noframes", "noscript", "object", "ol", "p", "param", "plaintext", "pre", "script", "section",
    "select", "source", "style", "summary", "table", "tbody", "td", "textarea", "tfoot", "th",
    "thead", "title", "tr", "track", "ul", "wbr", "xmp",
];
/// 이 요소들이 열리면 열려 있던 `<p>` 가 먼저 닫힌다.
pub const P_CLOSERS: &[&str] = &[
    "address", "article", "aside", "blockquote", "center", "details", "dialog", "dir", "div", "dl",
    "fieldset", "figcaption", "figure", "footer", "header", "hgroup", "main", "menu", "nav", "ol",
    "p", "section", "summary", "ul", "h1", "h2", "h3", "h4", "h5", "h6", "pre", "listing", "form",
];
/// 끝 태그가 생략될 수 있는 요소: "묵시적 끝 태그 생성" 이 이것들을 닫는다.
pub const IMPLIED_END: &[&str] = &["dd", "dt", "li", "optgroup", "option", "p", "rb", "rp", "rt", "rtc"];
const HEADINGS: &[&str] = &["h1", "h2", "h3", "h4", "h5", "h6"];

fn is_ws(text: &str) -> bool {
    text.chars().all(char::is_whitespace)
}

// ---- 트레이트: 나무를 만드는 쪽이 구현한다 (markup5ever `interface/tree_builder.rs`)

/// 나무에 넣을 것: 노드 또는 텍스트 (`NodeOrText`).
#[derive(Clone, Debug)]
pub enum NodeOrText<H> {
    AppendNode(H),
    AppendText(String),
}

/// 나무를 만들고 바꾸는 방법. html5ever 의 `TreeSink` 에서 템플릿·폼·외국 콘텐츠용 메서드를 뺐다.
pub trait TreeSink {
    /// 노드의 참조. 같은 노드인지 비교할 수 있어야 한다.
    type Handle: Clone + PartialEq;

    /// 구문 오류를 적는다.
    fn parse_error(&mut self, msg: Cow<'static, str>);
    /// 문서 노드.
    fn get_document(&self) -> Self::Handle;
    /// 요소의 이름.
    fn elem_name<'a>(&'a self, target: &'a Self::Handle) -> &'a str;
    /// 요소를 만든다. 아직 나무에 붙이지 않는다.
    fn create_element(&mut self, name: &str, attrs: Vec<Attribute>) -> Self::Handle;
    fn create_comment(&mut self, text: String) -> Self::Handle;
    /// `parent` 의 마지막 자식으로 붙인다. 텍스트는 마지막 자식이 텍스트 노드면 이어 붙인다.
    fn append(&mut self, parent: &Self::Handle, child: NodeOrText<Self::Handle>);
    /// 무 양육(foster parenting): `element` 에 부모가 있으면 그 앞에, 없으면 `prev_element` 에 붙인다.
    fn append_based_on_parent_node(
        &mut self,
        element: &Self::Handle,
        prev_element: &Self::Handle,
        child: NodeOrText<Self::Handle>,
    );
    /// DOCTYPE 노드를 문서에 붙인다.
    fn append_doctype_to_document(&mut self, name: String);
    /// 요소가 열린 요소 스택에서 나갔다.
    fn pop(&mut self, _node: &Self::Handle) {}
    /// 문서의 쿼크 모드를 정한다.
    fn set_quirks_mode(&mut self, mode: QuirksMode);
    /// 아직 없는 속성만 요소에 더한다 (`<html>` 시작 태그가 두 번 나왔을 때).
    fn add_attrs_if_missing(&mut self, target: &Self::Handle, attrs: Vec<Attribute>);
    /// 부모에게서 뗀다.
    fn remove_from_parent(&mut self, target: &Self::Handle);
    /// 자식들을 모두 `new_parent` 의 끝으로 옮긴다.
    fn reparent_children(&mut self, node: &Self::Handle, new_parent: &Self::Handle);
}

// ---- 자료 구조 (`tree_builder/types.rs`)

/// 삽입 모드. html5ever `types.rs` 의 `InsertionMode` 23개 가운데 13개.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum InsertionMode {
    Initial,
    BeforeHtml,
    BeforeHead,
    InHead,
    AfterHead,
    InBody,
    Text,
    InTable,
    InTableBody,
    InRow,
    InCell,
    AfterBody,
    AfterAfterBody,
}

/// 활성 서식 요소 목록의 한 항목 (`types.rs` 의 `FormatEntry`).
#[derive(Clone, Debug)]
pub enum FormatEntry<H> {
    /// 서식 요소와 그것을 만든 태그.
    Element(H, Tag),
    /// 표·목록 등의 경계. 지우다가 여기서 멈춘다.
    Marker,
}

/// 채택 기관이 새 서식 요소를 목록의 어디에 둘지 (`Bookmark`).
enum Bookmark<H> {
    /// 지금의 서식 요소가 있던 자리를 바꾼다.
    Replace(H),
    /// 이 요소 바로 뒤에 넣는다.
    InsertAfter(H),
}

/// 규칙 함수 한 번의 결과 (`types.rs` 의 `ProcessResult`).
enum Step {
    /// 이 토큰은 끝났다.
    Done,
    /// 끝났고, 셀프클로징 플래그를 인정했다(내용이 없는 요소).
    DoneAckSelfClosing,
    /// 다른 모드에서 같은 토큰을 다시 처리한다.
    Reprocess(InsertionMode, Token),
    /// 토크나이저에게 다음 텍스트를 태그로 보지 말라고 주문한다.
    ToRawData(RawKind),
    /// 문서 끝까지 텍스트로 본다 (`<plaintext>`).
    ToPlaintext,
}

/// 노드를 넣을 자리 ("노드를 넣기에 알맞은 곳").
enum InsertionPoint<H> {
    /// 현재 노드의 마지막 자식.
    LastChild(H),
    /// 무 양육: 표 앞. 표에 부모가 없으면 `prev_element` 의 끝.
    TableFosterParenting { element: H, prev_element: H },
}

// ---- 트리 빌더 (`tree_builder/mod.rs` 의 `TreeBuilder`)

pub struct TreeBuilder<S: TreeSink> {
    /// 나무를 만드는 곳. 토큰은 토크나이저 → 트리 빌더 → 여기로 내려간다.
    pub sink: S,

    /// 삽입 모드.
    pub mode: InsertionMode,

    /// Text 모드로 가기 전의 모드.
    orig_mode: InsertionMode,

    /// 문서 노드.
    doc_handle: S::Handle,

    /// 열린 요소 스택. 마지막 것이 "현재 노드" 다.
    open_elems: Vec<S::Handle>,

    /// 활성 서식 요소 목록.
    active_formatting: Vec<FormatEntry<S::Handle>>,

    /// head 요소.
    head_elem: Option<S::Handle>,

    /// 아직 `<frameset>` 이 올 수 있는가.
    frameset_ok: bool,

    /// `<pre>`·`<textarea>`·`<listing>` 바로 뒤의 줄바꿈 하나를 지웠는가.
    ignore_lf: bool,

    /// 무 양육 중인가.
    foster_parenting: bool,

    /// 상태 추적 (--trace).
    pub tracing: bool,
    pub trace: Vec<String>,
}

impl<S: TreeSink> TreeBuilder<S> {
    pub fn new(sink: S) -> TreeBuilder<S> {
        let doc_handle = sink.get_document();
        TreeBuilder {
            sink,
            mode: InsertionMode::Initial,
            orig_mode: InsertionMode::Initial,
            doc_handle,
            open_elems: Vec::new(),
            active_formatting: Vec::new(),
            head_elem: None,
            frameset_ok: true,
            ignore_lf: false,
            foster_parenting: false,
            tracing: false,
            trace: Vec::new(),
        }
    }

    fn note(&mut self, msg: impl Into<String>) {
        if self.tracing {
            self.trace.push(msg.into());
        }
    }

    fn error(&mut self, msg: &'static str) {
        self.sink.parse_error(Cow::Borrowed(msg));
    }

    fn named(&self, elem: &S::Handle, name: &str) -> bool {
        self.sink.elem_name(elem) == name
    }

    fn elem_in(&self, elem: &S::Handle, set: &[&str]) -> bool {
        set.contains(&self.sink.elem_name(elem))
    }

    fn current_node(&self) -> S::Handle {
        self.open_elems.last().expect("no current element").clone()
    }

    fn current_node_named(&self, name: &str) -> bool {
        let cur = self.current_node();
        self.named(&cur, name)
    }

    fn current_node_in(&self, set: &[&str]) -> bool {
        let cur = self.current_node();
        self.elem_in(&cur, set)
    }

    /// 범위 안(scope)에 그 이름의 요소가 있는가: 스택을 위로 훑되 경계 요소를 만나면 멈춘다.
    fn in_scope_named(&self, scope: &[&str], name: &str) -> bool {
        for elem in self.open_elems.iter().rev() {
            if self.named(elem, name) {
                return true;
            }
            let elem_name = self.sink.elem_name(elem);
            if DEFAULT_SCOPE.contains(&elem_name) || scope.contains(&elem_name) {
                return false;
            }
        }
        false
    }

    // ---- 스택 (`push`, `pop`, `generate_implied_end_tags`, `pop_until`, …)

    fn push(&mut self, elem: &S::Handle) {
        self.open_elems.push(elem.clone());
    }

    fn pop(&mut self) -> S::Handle {
        let elem = self.open_elems.pop().expect("no current element");
        self.sink.pop(&elem);
        elem
    }

    fn remove_from_stack(&mut self, elem: &S::Handle) {
        if let Some(pos) = self.position_in_stack(elem) {
            self.open_elems.remove(pos);
            self.sink.pop(elem);
        }
    }

    /// 스택의 위부터 찾아 `elem` 의 위치(없으면 None).
    fn position_in_stack(&self, elem: &S::Handle) -> Option<usize> {
        self.open_elems.iter().rposition(|x| x == elem)
    }

    /// 이름이 `pred` 에 맞는 요소를 꺼낼 때까지 스택에서 꺼낸다. 돌려주는 것은 꺼낸 개수.
    fn pop_until(&mut self, pred: impl Fn(&str) -> bool) -> usize {
        let mut n = 0;
        loop {
            n += 1;
            let Some(elem) = self.open_elems.pop() else {
                break;
            };
            let name = self.sink.elem_name(&elem).to_string();
            self.sink.pop(&elem);
            if pred(&name) {
                break;
            }
        }
        n
    }

    fn pop_until_named(&mut self, name: &str) -> usize {
        self.pop_until(|n| n == name)
    }

    /// 꺼낸 것이 `name` 하나뿐이어야 했는데 아니면 오류.
    fn expect_to_close(&mut self, name: &str) {
        if self.pop_until_named(name) != 1 {
            self.error("unexpected-open-element");
        }
    }

    /// 묵시적 끝태그: `IMPLIED_END` 에 든 요소가 현재 노드인 동안 닫는다 (`except` 제외).
    fn generate_implied_end_except(&mut self, except: &str) {
        while let Some(cur) = self.open_elems.last() {
            let name = self.sink.elem_name(cur).to_string();
            if name == except || !IMPLIED_END.contains(&name.as_str()) {
                break;
            }
            self.note(format!("  묵시적 끝태그 </{}>", name));
            self.pop();
        }
    }

    /// `<p>` 를 닫는다: 묵시적 끝태그를 만든 뒤 `</p>` 까지 꺼낸다.
    fn close_p_element(&mut self) {
        self.generate_implied_end_except("p");
        self.expect_to_close("p");
    }

    /// 단추 범위 안에 `<p>` 가 있으면 닫는다.
    fn close_p_element_in_button_scope(&mut self) {
        if self.in_scope_named(BUTTON_SCOPE, "p") {
            self.note("  단추 범위 안의 <p> 를 먼저 닫는다");
            self.close_p_element();
        }
    }

    /// 현재 노드가 `set` 에 들을 때까지 스택에서 꺼낸다 ("스택을 표 맥락까지 지운다").
    fn clear_back_to(&mut self, set: &[&str]) {
        while !self.open_elems.is_empty() && !self.current_node_in(set) {
            self.pop();
        }
    }

    // ---- 넣을 자리와 넣기 (`appropriate_place_for_insertion`, `insert_element`, …)

    /// "노드를 넣기에 알맞은 곳".
    fn appropriate_place_for_insertion(&self) -> InsertionPoint<S::Handle> {
        let target = self.current_node();
        if !(self.foster_parenting && self.elem_in(&target, TABLE_OUTER)) {
            return InsertionPoint::LastChild(target);
        }
        // 무 양육: 스택에서 마지막 <table> 을 찾아 그 앞에 넣는다.
        for (i, elem) in self.open_elems.iter().enumerate().rev() {
            if self.named(elem, "table") {
                return InsertionPoint::TableFosterParenting {
                    element: elem.clone(),
                    prev_element: self.open_elems[i - 1].clone(),
                };
            }
        }
        InsertionPoint::LastChild(self.open_elems[0].clone())
    }

    fn insert_at(&mut self, point: InsertionPoint<S::Handle>, child: NodeOrText<S::Handle>) {
        match point {
            InsertionPoint::LastChild(parent) => self.sink.append(&parent, child),
            InsertionPoint::TableFosterParenting {
                element,
                prev_element,
            } => self
                .sink
                .append_based_on_parent_node(&element, &prev_element, child),
        }
    }

    fn insert_appropriately(&mut self, child: NodeOrText<S::Handle>) {
        let point = self.appropriate_place_for_insertion();
        self.insert_at(point, child);
    }

    /// 이름과 속성으로 요소를 만들어 알맞은 곳에 넣는다. `push` 면 스택에도 올린다.
    fn insert_element(&mut self, name: &str, attrs: Vec<Attribute>, push: bool) -> S::Handle {
        let point = self.appropriate_place_for_insertion();
        let elem = self.sink.create_element(name, attrs);
        self.note(match (&point, push) {
            (InsertionPoint::TableFosterParenting { .. }, _) => {
                format!("  넣기 <{}>: 무 양육, 표 앞", name)
            }
            (_, true) => format!("  넣기 <{}>", name),
            (_, false) => format!("  넣기 <{}> (내용 없음, 스택에는 올리지 않음)", name),
        });
        self.insert_at(point, NodeOrText::AppendNode(elem.clone()));
        if push {
            self.push(&elem);
        }
        elem
    }

    fn insert_element_for(&mut self, tag: Tag) -> S::Handle {
        self.insert_element(&tag.name, tag.attrs, true)
    }

    /// 내용이 없는 요소: 넣고 스택에는 올리지 않는다.
    fn insert_and_pop_element_for(&mut self, tag: Tag) -> S::Handle {
        self.insert_element(&tag.name, tag.attrs, false)
    }

    /// 소스에 없던 요소를 하나 만들어 넣는다 (`<html>`, `<head>`, `<body>`, `<tbody>`).
    fn insert_phantom(&mut self, name: &str) -> S::Handle {
        self.insert_element(name, Vec::new(), true)
    }

    fn append_text(&mut self, text: String) {
        let foster = self.foster_parenting && self.current_node_in(TABLE_OUTER);
        self.note(if foster {
            format!("  글자 {:?}: 무 양육, 표 앞", text)
        } else {
            format!("  글자 {:?}", text)
        });
        self.insert_appropriately(NodeOrText::AppendText(text));
    }

    fn append_comment(&mut self, text: String) {
        let comment = self.sink.create_comment(text);
        self.insert_appropriately(NodeOrText::AppendNode(comment));
    }

    fn append_comment_to_document(&mut self, text: String) {
        let comment = self.sink.create_comment(text);
        let doc = self.doc_handle.clone();
        self.sink.append(&doc, NodeOrText::AppendNode(comment));
    }

    // ---- 서식 요소 (`create_formatting_element_for`, `reconstruct_…`, `adoption_agency`)

    /// 서식 요소를 만들어 활성 서식 요소 목록에도 적는다. 똑같은 것이 이미 셋 있으면 첫것을 지운다.
    fn create_formatting_element_for(&mut self, tag: Tag) -> S::Handle {
        let same = |e: &FormatEntry<S::Handle>, tag: &Tag| {
            matches!(e, FormatEntry::Element(_, t) if t.name == tag.name && t.attrs == tag.attrs)
        };
        let mut first_match = None;
        let mut matches = 0;
        for (i, entry) in self.active_formatting.iter().enumerate().rev() {
            if matches!(entry, FormatEntry::Marker) {
                break;
            }
            if same(entry, &tag) {
                if first_match.is_none() {
                    first_match = Some(i);
                }
                matches += 1;
            }
        }
        if matches >= 3 {
            self.active_formatting.remove(first_match.unwrap());
        }
        let elem = self.insert_element_for(tag.clone());
        self.active_formatting.push(FormatEntry::Element(elem.clone(), tag));
        elem
    }

    /// 활성 목록 끝의 서식 요소가 스택에 없으면(이미 닫혔으면) 그것을 새로 만들어 다시 연다.
    fn reconstruct_active_formatting_elements(&mut self) {
        let is_marker_or_open = |list: &[FormatEntry<S::Handle>], stack: &[S::Handle], i: usize| {
            match &list[i] {
                FormatEntry::Marker => true,
                FormatEntry::Element(h, _) => stack.iter().rev().any(|x| x == h),
            }
        };
        if self.active_formatting.is_empty()
            || is_marker_or_open(&self.active_formatting, &self.open_elems, self.active_formatting.len() - 1)
        {
            return;
        }
        let mut index = self.active_formatting.len() - 1;
        while index > 0 {
            index -= 1;
            if is_marker_or_open(&self.active_formatting, &self.open_elems, index) {
                index += 1;
                break;
            }
        }
        loop {
            let tag = match &self.active_formatting[index] {
                FormatEntry::Element(_, t) => t.clone(),
                FormatEntry::Marker => unreachable!(),
            };
            self.note(format!("  활성 서식 요소 다시 열기 <{}>", tag.name));
            let elem = self.insert_element_for(tag.clone());
            self.active_formatting[index] = FormatEntry::Element(elem, tag);
            if index == self.active_formatting.len() - 1 {
                break;
            }
            index += 1;
        }
    }

    fn clear_active_formatting_to_marker(&mut self) {
        loop {
            match self.active_formatting.pop() {
                None | Some(FormatEntry::Marker) => break,
                Some(FormatEntry::Element(..)) => {}
            }
        }
    }

    fn position_in_active_formatting(&self, elem: &S::Handle) -> Option<usize> {
        self.active_formatting.iter().position(|n| match n {
            FormatEntry::Marker => false,
            FormatEntry::Element(h, _) => h == elem,
        })
    }

    /// 채택 기관(adoption agency): `<b>굵게 <i>기울임</b> 기울임</i>` 처럼 겹친 서식 요소를 바로잡는다.
    /// 번호는 스펙 "adoption agency algorithm" 의 단계 번호다.
    fn adoption_agency(&mut self, subject: &str) {
        // 1. 현재 노드가 그 서식 요소이고 활성 목록에는 없으면 그냥 닫는다.
        if self.current_node_named(subject)
            && self
                .position_in_active_formatting(&self.current_node())
                .is_none()
        {
            self.pop();
            return;
        }
        self.note(format!("  채택 기관(</{}>)", subject));
        for _ in 0..8 {
            // 2~4. 활성 목록에서 마지막 마커까지 올라가며 그 이름의 요소를 찾는다.
            let mut found = None;
            for (i, entry) in self.active_formatting.iter().enumerate().rev() {
                match entry {
                    FormatEntry::Marker => break,
                    FormatEntry::Element(h, t) if t.name == subject => {
                        found = Some((i, h.clone(), t.clone()));
                        break;
                    }
                    FormatEntry::Element(..) => {}
                }
            }
            let Some((fmt_index, fmt_elem, fmt_tag)) = found else {
                return self.process_end_tag_in_body(subject);
            };
            let Some(fmt_stack_index) = self.position_in_stack(&fmt_elem) else {
                self.error("formatting-element-not-open");
                self.active_formatting.remove(fmt_index);
                return;
            };
            // 7. 범위 안에 있어야 한다.
            if !self.in_scope_named(DEFAULT_SCOPE, subject) {
                self.error("formatting-element-not-in-scope");
                return;
            }
            // 8.
            if !self.current_node_named(subject) {
                self.error("formatting-element-not-current-node");
            }
            // 9. 그 위에서 처음 만나는 "특별한" 요소가 가장 먼 블록이다.
            let furthest = self.open_elems[fmt_stack_index..]
                .iter()
                .position(|e| {
                    let n = self.sink.elem_name(e);
                    SPECIAL.contains(&n)
                })
                .map(|p| fmt_stack_index + p);
            let Some(furthest_index) = furthest else {
                // 10. 없으면 스택을 그 자리에서 자른다.
                self.open_elems.truncate(fmt_stack_index);
                self.active_formatting.remove(fmt_index);
                return;
            };
            let furthest_block = self.open_elems[furthest_index].clone();
            // 11. 공통 조상.
            let common_ancestor = self.open_elems[fmt_stack_index - 1].clone();
            // 12. 책갈피.
            let mut bookmark = Bookmark::Replace(fmt_elem.clone());
            // 13.
            let mut node_index = furthest_index;
            let mut last_node = furthest_block.clone();
            let mut inner_counter = 0;
            loop {
                inner_counter += 1;
                node_index -= 1;
                let mut node = self.open_elems[node_index].clone();
                if node == fmt_elem {
                    break;
                }
                // 13.5. 너무 오래 돌면 목록과 스택에서 지우고 다음으로.
                if inner_counter > 3 {
                    if let Some(p) = self.position_in_active_formatting(&node) {
                        self.active_formatting.remove(p);
                    }
                    self.open_elems.remove(node_index);
                    continue;
                }
                let Some(node_fmt_index) = self.position_in_active_formatting(&node) else {
                    self.open_elems.remove(node_index);
                    continue;
                };
                // 13.7. 그 서식 요소를 새 요소로 바꾼다.
                let tag = match &self.active_formatting[node_fmt_index] {
                    FormatEntry::Element(_, t) => t.clone(),
                    FormatEntry::Marker => unreachable!(),
                };
                node = self.sink.create_element(&tag.name, tag.attrs.clone());
                self.open_elems[node_index] = node.clone();
                self.active_formatting[node_fmt_index] = FormatEntry::Element(node.clone(), tag);
                // 13.8.
                if last_node == furthest_block {
                    bookmark = Bookmark::InsertAfter(node.clone());
                }
                // 13.9.
                self.sink.remove_from_parent(&last_node);
                self.sink.append(&node, NodeOrText::AppendNode(last_node.clone()));
                // 13.10.
                last_node = node;
            }
            // 14.
            self.sink.remove_from_parent(&last_node);
            self.sink
                .append(&common_ancestor, NodeOrText::AppendNode(last_node));
            // 15~18. 서식 요소를 새로 만들어 책갈피 자리에 넣는다.
            let new_element = self.sink.create_element(&fmt_tag.name, fmt_tag.attrs.clone());
            let new_entry = FormatEntry::Element(new_element.clone(), fmt_tag);
            match bookmark {
                Bookmark::Replace(to_replace) => {
                    let index = self.position_in_active_formatting(&to_replace).unwrap();
                    self.active_formatting[index] = new_entry;
                }
                Bookmark::InsertAfter(after) => {
                    if let Some(old) = self.position_in_active_formatting(&fmt_elem) {
                        self.active_formatting.remove(old);
                    }
                    let index = self.position_in_active_formatting(&after).unwrap() + 1;
                    self.active_formatting.insert(index, new_entry);
                }
            }
            // 16~17. 가장 먼 블록의 자식을 새 요소 밑으로 옮기고 새 요소를 그 안에 넣는다.
            self.sink.reparent_children(&furthest_block, &new_element);
            self.sink
                .append(&furthest_block, NodeOrText::AppendNode(new_element.clone()));
            // 19.
            self.remove_from_stack(&fmt_elem);
            let furthest_pos = self.position_in_stack(&furthest_block).unwrap();
            self.open_elems.insert(furthest_pos + 1, new_element);
            // 20.
        }
    }

    // ---- 그 밖의 공용 조각

    /// 닫는 태그의 일반 규칙: 스택을 위로 찾다가 이름을 찾으면 거기까지 자르고,
    /// 특별한 요소를 먼저 만나면 포기한다.
    fn process_end_tag_in_body(&mut self, name: &str) {
        let mut match_idx = None;
        for (i, elem) in self.open_elems.iter().enumerate().rev() {
            if self.named(elem, name) {
                match_idx = Some(i);
                break;
            }
            if self.elem_in(elem, SPECIAL) {
                self.error("found-special-tag-while-closing-generic-tag");
                return;
            }
        }
        let Some(match_idx) = match_idx else {
            return;
        };
        self.generate_implied_end_except(name);
        if match_idx != self.open_elems.len() - 1 {
            self.error("misnested-tag");
        }
        self.open_elems.truncate(match_idx);
    }

    /// `<a>` 가 이미 열려 있는데 또 `<a>` 가 오면: 채택 기관으로 닫고 목록에서 지운다.
    fn handle_misnested_a_tags(&mut self) {
        let Some(node) = self.active_formatting.iter().rev().find_map(|e| match e {
            FormatEntry::Element(h, t) if t.name == "a" => Some(h.clone()),
            _ => None,
        }) else {
            return;
        };
        self.error("misnested-a-tag");
        self.adoption_agency("a");
        if let Some(p) = self.position_in_active_formatting(&node) {
            self.active_formatting.remove(p);
        }
        self.remove_from_stack(&node);
    }

    /// `<li>`, `<dd>`, `<dt>` 가 열릴 때: 열려 있던 같은 요소를 닫는다.
    fn close_list_item(&mut self, name: &str) {
        self.frameset_ok = false;
        let mut i = self.open_elems.len() - 1;
        loop {
            let node = self.open_elems[i].clone();
            let n = self.sink.elem_name(&node).to_string();
            if n == name {
                self.error("implied-end-tag");
                self.generate_implied_end_except(name);
                if !self.current_node_named(name) {
                    self.error("unexpected-open-element");
                }
                self.pop_until_named(name);
                break;
            }
            if SPECIAL.contains(&n.as_str()) && !matches!(n.as_str(), "address" | "div" | "p") {
                break;
            }
            if i == 0 {
                break;
            }
            i -= 1;
        }
        self.close_p_element_in_button_scope();
    }

    /// 열린 요소 스택을 보고 모드를 되돌린다 ("삽입 모드 적절히 되돌리기").
    fn reset_insertion_mode(&self) -> InsertionMode {
        for (i, elem) in self.open_elems.iter().enumerate().rev() {
            let last = i == 0;
            let mode = match self.sink.elem_name(elem) {
                "td" | "th" if !last => InsertionMode::InCell,
                "tr" => InsertionMode::InRow,
                "tbody" | "thead" | "tfoot" => InsertionMode::InTableBody,
                "caption" => InsertionMode::InBody,
                "colgroup" => InsertionMode::InTable,
                "table" => InsertionMode::InTable,
                "head" if !last => InsertionMode::InHead,
                "body" => InsertionMode::InBody,
                "html" if self.head_elem.is_none() => InsertionMode::BeforeHead,
                "html" => InsertionMode::AfterHead,
                _ => continue,
            };
            return mode;
        }
        InsertionMode::InBody
    }

    /// 셀을 닫는다: 묵시적 끝태그, `</td>`/`</th>` 까지 꺼내기, 활성 목록 지우기.
    fn close_the_cell(&mut self) {
        self.generate_implied_end_except("");
        if self.pop_until(|n| n == "td" || n == "th") != 1 {
            self.error("expected-to-close-cell");
        }
        self.clear_active_formatting_to_marker();
    }

    /// 표 안에 온 토큰을 무 양육으로 InBody 규칙에 넘긴다.
    fn foster_parent_in_body(&mut self, token: Token) -> Step {
        self.foster_parenting = true;
        let r = self.step_in_body(token);
        self.foster_parenting = false;
        r
    }

    /// 표 안의 글자: 현재 노드가 표 뼈대이고 공백이면 버리고, 아니면 표 밖으로 보낸다.
    fn process_chars_in_table(&mut self, text: String) -> Step {
        if self.current_node_in(TABLE_OUTER) && is_ws(&text) {
            return Step::Done;
        }
        self.error("unexpected-characters-in-table");
        self.foster_parent_in_body(Token::CharacterTokens(text))
    }

    /// 텍스트만 오는 요소: 모드를 Text 로 바꾸고 토크나이저에 RAWTEXT/RCDATA 를 주문한다.
    fn to_raw_text_mode(&mut self, kind: RawKind) -> Step {
        self.orig_mode = self.mode;
        self.mode = InsertionMode::Text;
        Step::ToRawData(kind)
    }

    // ---- 토큰 하나를 끝까지 처리한다 (`process_to_completion`)

    fn process_to_completion(&mut self, mut token: Token) -> TokenSinkResult {
        loop {
            let self_closing =
                matches!(&token, Token::TagToken(t) if t.kind == TagKind::StartTag && t.self_closing);
            let result = self.step(self.mode, token);
            match result {
                Step::Done => {
                    // `<span/>` 처럼 규칙이 셀프클로징을 인정하지 않으면 오류
                    if self_closing {
                        self.error("unacknowledged-self-closing-tag");
                    }
                    return TokenSinkResult::Continue;
                }
                Step::DoneAckSelfClosing => return TokenSinkResult::Continue,
                Step::Reprocess(mode, t) => {
                    self.mode = mode;
                    token = t;
                }
                Step::ToRawData(kind) => return TokenSinkResult::RawData(kind),
                Step::ToPlaintext => return TokenSinkResult::Plaintext,
            }
        }
    }

    /// 토큰을 그 모드의 규칙 함수로 보낸다. html5ever `rules.rs` 의 모듈 하나가 여기서는 메서드 하나다.
    fn step(&mut self, mode: InsertionMode, token: Token) -> Step {
        if self.tracing {
            self.trace.push(format!("[{:?}] {}", mode, show(&token)));
        }
        match mode {
            InsertionMode::Initial => self.step_initial(token),
            InsertionMode::BeforeHtml => self.step_before_html(token),
            InsertionMode::BeforeHead => self.step_before_head(token),
            InsertionMode::InHead => self.step_in_head(token),
            InsertionMode::AfterHead => self.step_after_head(token),
            InsertionMode::InBody => self.step_in_body(token),
            InsertionMode::Text => self.step_text(token),
            InsertionMode::InTable => self.step_in_table(token),
            InsertionMode::InTableBody => self.step_in_table_body(token),
            InsertionMode::InRow => self.step_in_row(token),
            InsertionMode::InCell => self.step_in_cell(token),
            InsertionMode::AfterBody => self.step_after_body(token),
            InsertionMode::AfterAfterBody => self.step_after_after_body(token),
        }
    }

    // ---- 모드별 규칙 (`tree_builder/rules.rs` 의 initial, before_html, before_head, … 모듈)

    fn step_initial(&mut self, token: Token) -> Step {
        match token {
            Token::CharacterTokens(c) if is_ws(&c) => Step::Done,
            Token::CommentToken(c) => {
                self.append_comment_to_document(c);
                Step::Done
            }
            _ => Step::Reprocess(InsertionMode::BeforeHtml, token),
        }
    }

    /// 뿌리 `<html>`: 스택에 올리고 문서에 붙인다 (`create_root`).
    fn create_root(&mut self, attrs: Vec<Attribute>) {
        let elem = self.sink.create_element("html", attrs);
        self.push(&elem);
        let doc = self.doc_handle.clone();
        self.sink.append(&doc, NodeOrText::AppendNode(elem));
    }

    fn step_before_html(&mut self, token: Token) -> Step {
        match token {
            Token::CharacterTokens(c) if is_ws(&c) => Step::Done,
            Token::CommentToken(c) => {
                self.append_comment_to_document(c);
                Step::Done
            }
            Token::TagToken(tag) if tag.kind == TagKind::StartTag && tag.name == "html" => {
                self.create_root(tag.attrs);
                self.mode = InsertionMode::BeforeHead;
                Step::Done
            }
            Token::TagToken(tag)
                if tag.kind == TagKind::EndTag
                    && !matches!(tag.name.as_str(), "head" | "body" | "html" | "br") =>
            {
                Step::Done
            }
            _ => {
                self.create_root(Vec::new());
                self.mode = InsertionMode::BeforeHead;
                Step::Reprocess(InsertionMode::BeforeHead, token)
            }
        }
    }

    fn step_before_head(&mut self, token: Token) -> Step {
        match token {
            Token::CharacterTokens(c) if is_ws(&c) => Step::Done,
            Token::CommentToken(c) => {
                self.append_comment(c);
                Step::Done
            }
            Token::TagToken(tag) if tag.kind == TagKind::StartTag && tag.name == "html" => {
                self.start_tag_in_body(tag)
            }
            Token::TagToken(tag) if tag.kind == TagKind::StartTag && tag.name == "head" => {
                let elem = self.insert_element_for(tag);
                self.head_elem = Some(elem);
                self.mode = InsertionMode::InHead;
                Step::Done
            }
            Token::TagToken(tag)
                if tag.kind == TagKind::EndTag
                    && !matches!(tag.name.as_str(), "head" | "body" | "html" | "br") =>
            {
                Step::Done
            }
            _ => {
                let elem = self.insert_phantom("head");
                self.head_elem = Some(elem);
                self.mode = InsertionMode::AfterHead;
                Step::Reprocess(InsertionMode::AfterHead, token)
            }
        }
    }

    fn step_in_head(&mut self, token: Token) -> Step {
        match token {
            Token::CharacterTokens(c) if is_ws(&c) => {
                self.append_text(c);
                Step::Done
            }
            Token::CommentToken(c) => {
                self.append_comment(c);
                Step::Done
            }
            Token::TagToken(tag) if tag.kind == TagKind::StartTag => {
                match tag.name.as_str() {
                    "html" => return self.start_tag_in_body(tag),
                    "head" => {
                        self.error("unexpected-head-in-head");
                        return Step::Done;
                    }
                    "title" => return self.start_raw_text(tag, RawKind::Rcdata),
                    "style" | "script" | "xmp" | "iframe" | "noembed" | "noframes" | "noscript" => {
                        return self.start_raw_text(tag, RawKind::Rawtext);
                    }
                    "base" | "basefont" | "bgsound" | "link" | "meta" => {
                        self.insert_and_pop_element_for(tag);
                        return Step::DoneAckSelfClosing;
                    }
                    _ => {}
                }
                // head 에 속하지 않는 토큰: head 를 닫고 AfterHead 에서 다시 처리한다.
                self.pop();
                self.mode = InsertionMode::AfterHead;
                Step::Reprocess(InsertionMode::AfterHead, Token::TagToken(tag))
            }
            Token::TagToken(tag) if tag.kind == TagKind::EndTag && tag.name == "head" => {
                self.pop();
                self.mode = InsertionMode::AfterHead;
                Step::Done
            }
            Token::TagToken(tag) if tag.kind == TagKind::EndTag => {
                self.error("unexpected-end-tag-in-head");
                Step::Done
            }
            _ => {
                self.pop();
                self.mode = InsertionMode::AfterHead;
                Step::Reprocess(InsertionMode::AfterHead, token)
            }
        }
    }

    /// 텍스트만 오는 요소 (`parse_raw_data`): 요소를 넣고 RAWTEXT/RCDATA 를 주문한다.
    fn start_raw_text(&mut self, tag: Tag, kind: RawKind) -> Step {
        self.insert_element_for(tag);
        self.to_raw_text_mode(kind)
    }

    fn step_after_head(&mut self, token: Token) -> Step {
        match token {
            // head 와 body 사이의 공백은 html 요소의 텍스트가 된다.
            Token::CharacterTokens(c) if is_ws(&c) => {
                self.append_text(c);
                Step::Done
            }
            Token::CommentToken(c) => {
                self.append_comment(c);
                Step::Done
            }
            Token::TagToken(tag) if tag.kind == TagKind::StartTag && tag.name == "html" => {
                self.start_tag_in_body(tag)
            }
            Token::TagToken(tag) if tag.kind == TagKind::StartTag && tag.name == "body" => {
                self.insert_element_for(tag);
                self.frameset_ok = false;
                self.mode = InsertionMode::InBody;
                Step::Done
            }
            // head 에 속하는 요소가 head 닫은 뒤에 와도 "in head" 규칙으로 넣는다.
            Token::TagToken(tag)
                if tag.kind == TagKind::StartTag
                    && matches!(
                        tag.name.as_str(),
                        "base" | "basefont" | "bgsound" | "link" | "meta" | "noframes" | "script"
                            | "style" | "title"
                    ) =>
            {
                self.step_in_head(Token::TagToken(tag))
            }
            Token::TagToken(tag) if tag.kind == TagKind::StartTag && tag.name == "head" => {
                self.error("unexpected-head-after-head");
                Step::Done
            }
            // `</body>`·`</html>`·`</br>` 은 "그 밖의 것" 처럼 body 를 만들게 한다.
            Token::TagToken(tag)
                if tag.kind == TagKind::EndTag
                    && !matches!(tag.name.as_str(), "body" | "html" | "br") =>
            {
                self.error("unexpected-end-tag-after-head");
                Step::Done
            }
            _ => {
                self.insert_phantom("body");
                self.frameset_ok = false;
                self.mode = InsertionMode::InBody;
                Step::Reprocess(InsertionMode::InBody, token)
            }
        }
    }

    fn step_in_body(&mut self, token: Token) -> Step {
        match token {
            Token::CharacterTokens(text) => {
                if !is_ws(&text) {
                    self.reconstruct_active_formatting_elements();
                }
                self.append_text(text);
                Step::Done
            }
            Token::CommentToken(c) => {
                self.append_comment(c);
                Step::Done
            }
            Token::EOFToken => {
                if !self.in_scope_named(DEFAULT_SCOPE, "body") {
                    self.error("eof-without-body");
                    return Step::Done;
                }
                self.mode = InsertionMode::AfterBody;
                Step::Reprocess(InsertionMode::AfterBody, Token::EOFToken)
            }
            Token::TagToken(tag) if tag.kind == TagKind::StartTag => self.start_tag_in_body(tag),
            Token::TagToken(tag) => self.end_tag_in_body(tag),
            _ => Step::Done,
        }
    }

    fn start_tag_in_body(&mut self, tag: Tag) -> Step {
        let name = tag.name.clone();
        match name.as_str() {
            // 이미 열린 <body>: 속성만 더한다.
            "body" => {
                if let Some(body) = self.open_elems.iter().find(|e| self.named(e, "body")).cloned() {
                    self.error("unexpected-body");
                    self.sink.add_attrs_if_missing(&body, tag.attrs);
                } else {
                    self.insert_element_for(tag);
                }
                Step::Done
            }
            // 이미 열린 <html> 에 속성만 더한다.
            "html" => {
                let html = self.open_elems[0].clone();
                self.sink.add_attrs_if_missing(&html, tag.attrs);
                Step::Done
            }
            // 내용이 없는 요소들: 셀프클로징 플래그를 인정하고 스택에는 올리지 않는다.
            "area" | "br" | "embed" | "img" | "keygen" | "wbr" | "input" => {
                self.reconstruct_active_formatting_elements();
                self.insert_and_pop_element_for(tag);
                Step::DoneAckSelfClosing
            }
            "param" | "source" | "track" => {
                self.insert_and_pop_element_for(tag);
                Step::DoneAckSelfClosing
            }
            "hr" => {
                self.close_p_element_in_button_scope();
                self.insert_and_pop_element_for(tag);
                self.frameset_ok = false;
                Step::DoneAckSelfClosing
            }
            // 옛 이름 `<image>` 는 `<img>` 다.
            "image" => {
                self.error("unexpected-image-tag");
                self.reconstruct_active_formatting_elements();
                self.insert_and_pop_element_for(Tag { name: "img".to_string(), ..tag });
                Step::DoneAckSelfClosing
            }
            "textarea" => {
                self.insert_element_for(tag);
                self.ignore_lf = true;
                self.frameset_ok = false;
                self.to_raw_text_mode(RawKind::Rcdata)
            }
            "xmp" => {
                self.close_p_element_in_button_scope();
                self.reconstruct_active_formatting_elements();
                self.frameset_ok = false;
                self.start_raw_text(tag, RawKind::Rawtext)
            }
            "pre" | "listing" => {
                self.close_p_element_in_button_scope();
                self.insert_element_for(tag);
                self.ignore_lf = true;
                self.frameset_ok = false;
                Step::Done
            }
            "plaintext" => {
                self.close_p_element_in_button_scope();
                self.insert_element_for(tag);
                Step::ToPlaintext
            }
            "table" => {
                self.close_p_element_in_button_scope();
                self.insert_element_for(tag);
                self.mode = InsertionMode::InTable;
                self.frameset_ok = false;
                Step::Done
            }
            "li" | "dd" | "dt" => {
                self.close_list_item(&name);
                self.insert_element_for(tag);
                Step::Done
            }
            // 제목이 제목을 만나면 먼저 닫는다.
            h if HEADINGS.contains(&h) => {
                if HEADINGS.iter().any(|h| self.current_node_named(h)) {
                    self.error("implied-end-tag");
                    self.pop();
                }
                self.close_p_element_in_button_scope();
                self.insert_element_for(tag);
                Step::Done
            }
            "a" => {
                self.handle_misnested_a_tags();
                self.reconstruct_active_formatting_elements();
                self.create_formatting_element_for(tag);
                Step::Done
            }
            "nobr" => {
                self.reconstruct_active_formatting_elements();
                if self.in_scope_named(BUTTON_SCOPE, "nobr") {
                    self.error("misnested-nobr");
                    self.adoption_agency("nobr");
                    self.reconstruct_active_formatting_elements();
                }
                self.create_formatting_element_for(tag);
                Step::Done
            }
            "button" => {
                if self.in_scope_named(DEFAULT_SCOPE, "button") {
                    self.error("misnested-button");
                    self.adoption_agency("button");
                } else {
                    self.reconstruct_active_formatting_elements();
                }
                self.insert_element_for(tag);
                Step::Done
            }
            n if FORMATTING.contains(&n) => {
                self.reconstruct_active_formatting_elements();
                self.create_formatting_element_for(tag);
                Step::Done
            }
            // 블록 요소: 열려 있던 <p> 를 먼저 닫는다.
            n if P_CLOSERS.contains(&n) => {
                self.close_p_element_in_button_scope();
                self.insert_element_for(tag);
                Step::Done
            }
            _ => {
                self.reconstruct_active_formatting_elements();
                self.insert_element_for(tag);
                Step::Done
            }
        }
    }

    fn end_tag_in_body(&mut self, tag: Tag) -> Step {
        let name = tag.name.as_str();
        match name {
            "body" => {
                if !self.in_scope_named(DEFAULT_SCOPE, "body") {
                    self.error("unexpected-end-tag-body");
                    return Step::Done;
                }
                self.mode = InsertionMode::AfterBody;
                Step::Done
            }
            "html" => {
                if !self.in_scope_named(DEFAULT_SCOPE, "body") {
                    self.error("unexpected-end-tag-html");
                    return Step::Done;
                }
                self.mode = InsertionMode::AfterBody;
                Step::Reprocess(InsertionMode::AfterBody, Token::TagToken(tag))
            }
            "p" => {
                if !self.in_scope_named(BUTTON_SCOPE, "p") {
                    self.error("unexpected-end-tag-p");
                    self.insert_phantom("p");
                }
                self.close_p_element();
                Step::Done
            }
            "li" | "dd" | "dt" => {
                if !self.in_scope_named(LIST_ITEM_SCOPE, name) {
                    self.error("unexpected-end-tag-in-list");
                    return Step::Done;
                }
                self.generate_implied_end_except(name);
                if !self.current_node_named(name) {
                    self.error("unexpected-open-element");
                }
                self.pop_until_named(name);
                Step::Done
            }
            h if HEADINGS.contains(&h) => {
                if !self.in_scope_named(DEFAULT_SCOPE, name) {
                    self.error("unexpected-end-tag-heading");
                    return Step::Done;
                }
                self.generate_implied_end_except(name);
                if !HEADINGS.iter().any(|h| self.current_node_named(h)) {
                    self.error("unexpected-open-element");
                }
                self.pop_until(|n| HEADINGS.contains(&n));
                Step::Done
            }
            "form" | "applet" | "marquee" | "object" => {
                if !self.in_scope_named(DEFAULT_SCOPE, name) {
                    self.error("unexpected-end-tag");
                    return Step::Done;
                }
                self.generate_implied_end_except("");
                if !self.current_node_named(name) {
                    self.error("unexpected-open-element");
                }
                self.pop_until_named(name);
                if name != "form" {
                    self.clear_active_formatting_to_marker();
                }
                Step::Done
            }
            // 캡션은 여기서 InBody 처럼 다룬다.
            "caption" => {
                if !self.in_scope_named(DEFAULT_SCOPE, "caption") {
                    self.error("unexpected-end-tag-caption");
                    return Step::Done;
                }
                self.generate_implied_end_except("");
                if !self.current_node_named("caption") {
                    self.error("unexpected-open-element");
                }
                self.pop_until_named("caption");
                self.clear_active_formatting_to_marker();
                self.mode = self.reset_insertion_mode();
                Step::Done
            }
            "table" if self.in_scope_named(DEFAULT_SCOPE, "caption") => {
                self.pop_until_named("caption");
                self.clear_active_formatting_to_marker();
                self.mode = self.reset_insertion_mode();
                Step::Reprocess(self.mode, Token::TagToken(tag))
            }
            // 닫는 <br> 은 여는 <br> 로 취급한다.
            "br" => {
                self.error("unexpected-end-tag-br");
                self.reconstruct_active_formatting_elements();
                self.insert_and_pop_element_for(Tag { kind: TagKind::StartTag, ..tag });
                Step::Done
            }
            n if FORMATTING.contains(&n) => {
                self.adoption_agency(n);
                Step::Done
            }
            n if P_CLOSERS.contains(&n) => {
                if !self.in_scope_named(DEFAULT_SCOPE, name) {
                    self.error("unexpected-end-tag-in-body");
                    return Step::Done;
                }
                self.generate_implied_end_except(name);
                if !self.current_node_named(name) {
                    self.error("unexpected-open-element");
                }
                self.pop_until_named(name);
                Step::Done
            }
            _ => {
                self.process_end_tag_in_body(name);
                Step::Done
            }
        }
    }

    /// "in text" 모드: 텍스트만 오는 요소의 내용. 끝태그를 만나면 그 요소를 닫고 돌아간다.
    fn step_text(&mut self, token: Token) -> Step {
        match token {
            Token::CharacterTokens(c) => {
                self.append_text(c);
                Step::Done
            }
            Token::EOFToken => {
                self.error("eof-in-text-mode");
                self.pop();
                self.mode = self.orig_mode;
                Step::Reprocess(self.mode, Token::EOFToken)
            }
            Token::TagToken(_) => {
                self.pop();
                self.mode = self.orig_mode;
                Step::Done
            }
            _ => Step::Done,
        }
    }

    fn step_in_table(&mut self, token: Token) -> Step {
        match token {
            Token::CharacterTokens(text) => self.process_chars_in_table(text),
            Token::CommentToken(c) => {
                self.append_comment(c);
                Step::Done
            }
            Token::TagToken(tag) if tag.kind == TagKind::StartTag => match tag.name.as_str() {
                "caption" => {
                    self.clear_back_to(TABLE_CONTEXT);
                    self.insert_element_for(tag);
                    self.mode = InsertionMode::InBody;
                    Step::Done
                }
                // html5ever 는 InColumnGroup 모드에서 따로 다룬다. 여기서는 내용 없는 요소로 넣는다.
                "colgroup" | "col" => {
                    self.insert_and_pop_element_for(tag);
                    Step::DoneAckSelfClosing
                }
                "tbody" | "tfoot" | "thead" => {
                    self.clear_back_to(TABLE_CONTEXT);
                    self.insert_element_for(tag);
                    self.mode = InsertionMode::InTableBody;
                    Step::Done
                }
                // 행과 셀에는 소스에 없던 <tbody> 를 만들어 준다.
                "td" | "th" | "tr" => {
                    self.insert_phantom("tbody");
                    self.mode = InsertionMode::InTableBody;
                    Step::Reprocess(InsertionMode::InTableBody, Token::TagToken(tag))
                }
                "table" => {
                    self.error("unexpected-table-in-table");
                    if !self.in_scope_named(TABLE_SCOPE, "table") {
                        return Step::Done;
                    }
                    self.pop_until_named("table");
                    self.mode = self.reset_insertion_mode();
                    Step::Reprocess(self.mode, Token::TagToken(tag))
                }
                _ => {
                    self.error("unexpected-token-in-table");
                    self.foster_parent_in_body(Token::TagToken(tag))
                }
            },
            Token::TagToken(tag) if tag.kind == TagKind::EndTag && tag.name == "table" => {
                if !self.in_scope_named(TABLE_SCOPE, "table") {
                    self.error("unexpected-end-tag-table");
                    return Step::Done;
                }
                self.pop_until_named("table");
                self.mode = self.reset_insertion_mode();
                Step::Done
            }
            Token::TagToken(tag) if tag.kind == TagKind::EndTag => {
                self.error("unexpected-end-tag-in-table");
                Step::Done
            }
            _ => {
                self.error("unexpected-token-in-table");
                self.foster_parent_in_body(token)
            }
        }
    }

    fn step_in_table_body(&mut self, token: Token) -> Step {
        match token {
            Token::TagToken(tag) if tag.kind == TagKind::StartTag && tag.name == "tr" => {
                self.clear_back_to(TABLE_BODY_CONTEXT);
                self.insert_element_for(tag);
                self.mode = InsertionMode::InRow;
                Step::Done
            }
            // 셀이 행 없이 오면 소스에 없던 <tr> 을 만들어 준다.
            Token::TagToken(tag)
                if tag.kind == TagKind::StartTag && matches!(tag.name.as_str(), "td" | "th") =>
            {
                self.insert_phantom("tr");
                self.mode = InsertionMode::InRow;
                Step::Reprocess(InsertionMode::InRow, Token::TagToken(tag))
            }
            Token::TagToken(tag)
                if tag.kind == TagKind::EndTag
                    && matches!(tag.name.as_str(), "tbody" | "tfoot" | "thead") =>
            {
                if !self.in_scope_named(TABLE_SCOPE, &tag.name) {
                    self.error("unexpected-end-tag-table-body");
                    return Step::Done;
                }
                self.clear_back_to(TABLE_BODY_CONTEXT);
                self.pop();
                self.mode = InsertionMode::InTable;
                Step::Done
            }
            // 새 구간이나 </table>: 열린 tbody 를 닫고 "in table" 에서 다시 처리한다.
            Token::TagToken(tag)
                if matches!(
                    (tag.kind, tag.name.as_str()),
                    (TagKind::StartTag, "caption" | "col" | "colgroup" | "tbody" | "tfoot" | "thead")
                ) || (tag.kind, tag.name.as_str()) == (TagKind::EndTag, "table") =>
            {
                if !self.in_scope_named(TABLE_SCOPE, "table") {
                    self.error("unexpected-token-in-table-body");
                    return Step::Done;
                }
                self.clear_back_to(TABLE_BODY_CONTEXT);
                self.pop();
                self.mode = InsertionMode::InTable;
                Step::Reprocess(InsertionMode::InTable, Token::TagToken(tag))
            }
            // 여기에 올 수 없는 끝 태그는 무시한다.
            Token::TagToken(tag) if tag.kind == TagKind::EndTag => {
                self.error("unexpected-end-tag-in-table-body");
                Step::Done
            }
            // 나머지는 "in table" 규칙을 그대로 쓴다.
            _ => self.step_in_table(token),
        }
    }

    fn step_in_row(&mut self, token: Token) -> Step {
        match token {
            // 셀이 열리면 활성 서식 요소 목록에 마커를 찍는다.
            Token::TagToken(tag)
                if tag.kind == TagKind::StartTag && matches!(tag.name.as_str(), "td" | "th") =>
            {
                self.clear_back_to(TABLE_ROW_CONTEXT);
                self.insert_element_for(tag);
                self.mode = InsertionMode::InCell;
                self.active_formatting.push(FormatEntry::Marker);
                Step::Done
            }
            Token::TagToken(tag) if tag.kind == TagKind::EndTag && tag.name == "tr" => {
                if !self.in_scope_named(TABLE_SCOPE, "tr") {
                    self.error("unexpected-end-tag-tr");
                    return Step::Done;
                }
                self.clear_back_to(TABLE_ROW_CONTEXT);
                self.pop();
                self.mode = InsertionMode::InTableBody;
                Step::Done
            }
            Token::TagToken(tag)
                if tag.kind == TagKind::EndTag
                    && matches!(tag.name.as_str(), "table" | "tbody" | "tfoot" | "thead") =>
            {
                if !self.in_scope_named(TABLE_SCOPE, "tr") {
                    self.error("unexpected-end-tag-table");
                    return Step::Done;
                }
                self.clear_back_to(TABLE_ROW_CONTEXT);
                self.pop();
                self.mode = InsertionMode::InTableBody;
                Step::Reprocess(InsertionMode::InTableBody, Token::TagToken(tag))
            }
            // 새 행·새 구간·</table>: 열린 tr 을 닫고 "in table body" 에서 다시 처리한다.
            Token::TagToken(tag)
                if matches!(
                    (tag.kind, tag.name.as_str()),
                    (TagKind::StartTag, "caption" | "col" | "colgroup" | "tbody" | "tfoot" | "thead" | "tr")
                ) || (tag.kind, tag.name.as_str()) == (TagKind::EndTag, "table") =>
            {
                if !self.in_scope_named(TABLE_SCOPE, "tr") {
                    self.error("unexpected-token-in-row");
                    return Step::Done;
                }
                self.note("  행을 닫는다 (끝 태그 생략)");
                self.clear_back_to(TABLE_ROW_CONTEXT);
                self.pop();
                self.mode = InsertionMode::InTableBody;
                Step::Reprocess(InsertionMode::InTableBody, Token::TagToken(tag))
            }
            Token::TagToken(tag)
                if tag.kind == TagKind::EndTag
                    && matches!(tag.name.as_str(), "tbody" | "tfoot" | "thead") =>
            {
                if !self.in_scope_named(TABLE_SCOPE, &tag.name) {
                    self.error("unexpected-end-tag-in-row");
                    return Step::Done;
                }
                if !self.in_scope_named(TABLE_SCOPE, "tr") {
                    return Step::Done;
                }
                self.clear_back_to(TABLE_ROW_CONTEXT);
                self.pop();
                self.mode = InsertionMode::InTableBody;
                Step::Reprocess(InsertionMode::InTableBody, Token::TagToken(tag))
            }
            // 여기에 올 수 없는 끝 태그는 무시한다.
            Token::TagToken(tag) if tag.kind == TagKind::EndTag => {
                self.error("unexpected-end-tag-in-row");
                Step::Done
            }
            // 나머지는 "in table" 규칙을 그대로 쓴다.
            _ => self.step_in_table(token),
        }
    }

    fn step_in_cell(&mut self, token: Token) -> Step {
        match token {
            Token::TagToken(tag) if tag.kind == TagKind::EndTag && matches!(tag.name.as_str(), "td" | "th") => {
                if !self.in_scope_named(TABLE_SCOPE, &tag.name) {
                    self.error("unexpected-end-tag-cell");
                    return Step::Done;
                }
                self.close_the_cell();
                self.mode = self.reset_insertion_mode();
                Step::Done
            }
            // 새 셀·행·캡션이 오면 먼저 이 셀을 닫고 그 토큰을 다시 처리한다 (끝 태그 생략).
            Token::TagToken(tag)
                if tag.kind == TagKind::StartTag
                    && matches!(
                        tag.name.as_str(),
                        "caption" | "col" | "colgroup" | "tbody" | "td" | "tfoot" | "th" | "thead" | "tr"
                    ) =>
            {
                if !self.in_scope_named(TABLE_SCOPE, "td") && !self.in_scope_named(TABLE_SCOPE, "th") {
                    self.error("unexpected-start-tag-in-cell");
                    return Step::Done;
                }
                self.note("  셀을 닫는다 (끝 태그 생략)");
                self.close_the_cell();
                self.mode = InsertionMode::InRow;
                Step::Reprocess(InsertionMode::InRow, Token::TagToken(tag))
            }
            // 표·행이 닫히려 하면 먼저 이 셀을 닫고 그 토큰을 다시 처리한다.
            Token::TagToken(tag)
                if tag.kind == TagKind::EndTag
                    && matches!(tag.name.as_str(), "table" | "tbody" | "tfoot" | "thead" | "tr") =>
            {
                if !self.in_scope_named(TABLE_SCOPE, "td") && !self.in_scope_named(TABLE_SCOPE, "th") {
                    self.error("unexpected-end-tag-in-cell");
                    return Step::Done;
                }
                self.close_the_cell();
                self.mode = InsertionMode::InRow;
                Step::Reprocess(InsertionMode::InRow, Token::TagToken(tag))
            }
            // </body>·</html> 등은 셀 안에서 무시한다.
            Token::TagToken(tag)
                if tag.kind == TagKind::EndTag
                    && matches!(tag.name.as_str(), "body" | "caption" | "col" | "colgroup" | "html") =>
            {
                self.error("unexpected-end-tag-in-cell");
                Step::Done
            }
            // 나머지는 "in body" 규칙을 그대로 쓴다.
            _ => self.step_in_body(token),
        }
    }

    fn step_after_body(&mut self, token: Token) -> Step {
        match token {
            Token::CharacterTokens(text) if is_ws(&text) => self.step_in_body(Token::CharacterTokens(text)),
            Token::CommentToken(c) => {
                let comment = self.sink.create_comment(c);
                let html = self.open_elems[0].clone();
                self.sink.append(&html, NodeOrText::AppendNode(comment));
                Step::Done
            }
            Token::TagToken(tag) if tag.kind == TagKind::StartTag && tag.name == "html" => {
                self.start_tag_in_body(tag)
            }
            // `</html>`: 문서 뒤의 주석·공백만 남는다.
            Token::TagToken(tag) if tag.kind == TagKind::EndTag && tag.name == "html" => {
                self.mode = InsertionMode::AfterAfterBody;
                Step::Done
            }
            // 문서 끝: 열린 요소 스택은 end() 에서 비운다.
            Token::EOFToken => Step::Done,
            _ => {
                self.error("unexpected-token-after-body");
                self.mode = InsertionMode::InBody;
                Step::Reprocess(InsertionMode::InBody, token)
            }
        }
    }

    fn step_after_after_body(&mut self, token: Token) -> Step {
        match token {
            Token::CharacterTokens(text) if is_ws(&text) => self.step_in_body(Token::CharacterTokens(text)),
            Token::CommentToken(c) => {
                self.append_comment_to_document(c);
                Step::Done
            }
            Token::TagToken(tag) if tag.kind == TagKind::StartTag && tag.name == "html" => {
                self.start_tag_in_body(tag)
            }
            Token::EOFToken => Step::Done,
            _ => {
                self.error("unexpected-token-after-after-body");
                self.mode = InsertionMode::InBody;
                Step::Reprocess(InsertionMode::InBody, token)
            }
        }
    }
}

// ---- 토크나이저의 싱크로서 (`impl TokenSink for TreeBuilder`)

impl<S: TreeSink> TokenSink for TreeBuilder<S> {
    fn process_token(&mut self, token: Token) -> TokenSinkResult {
        match token {
            // 토크나이저의 구문 오류는 그대로 싱크에 적는다.
            Token::ParseError(msg) => {
                self.sink.parse_error(Cow::Borrowed(msg));
                TokenSinkResult::Continue
            }
            // DOCTYPE 은 문서 맨 앞에서만 뜻이 있다. 쿼크 모드를 정한다.
            Token::DoctypeToken(dt) => {
                if self.mode == InsertionMode::Initial {
                    let quirks = if dt.force_quirks || dt.name.as_deref() != Some("html") {
                        self.error("bad-doctype");
                        QuirksMode::Quirks
                    } else {
                        QuirksMode::NoQuirks
                    };
                    self.sink.append_doctype_to_document(dt.name.unwrap_or_default());
                    self.sink.set_quirks_mode(quirks);
                    self.mode = InsertionMode::BeforeHtml;
                } else {
                    self.error("doctype-in-body");
                }
                TokenSinkResult::Continue
            }
            // <pre>·<textarea> 바로 뒤의 줄바꿈 하나는 버린다.
            Token::CharacterTokens(mut text) => {
                if self.ignore_lf {
                    self.ignore_lf = false;
                    if text.starts_with('\n') {
                        text.remove(0);
                    }
                }
                if text.is_empty() {
                    TokenSinkResult::Continue
                } else {
                    self.process_to_completion(Token::CharacterTokens(text))
                }
            }
            token => self.process_to_completion(token),
        }
    }

    fn end(&mut self) {
        for elem in self.open_elems.drain(..).rev() {
            self.sink.pop(&elem);
        }
    }
}
