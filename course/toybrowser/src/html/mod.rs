//! HTML: 토크나이저 → 문자 참조 → 트리 빌더.

pub mod charref;
pub mod tokenizer;
pub mod tree_builder;

use crate::dom::Dom;

/// 파일을 읽어 문자열로 돌려준다. 게스트에는 네트워크가 없으니 이것이 "Fetch" 다.
pub fn read_file(path: &str) -> std::io::Result<String> {
    std::fs::read_to_string(path)
}

/// HTML 문서 하나를 끝까지 읽어 DOM 을 만든다. html5ever `driver.rs` 의 `parse_document` 에
/// 해당한다: 싱크(DOM) 를 트리 빌더에, 트리 빌더를 토크나이저에 넣고 feed 한 뒤 end 한다.
pub fn parse_document(html: &str) -> Dom {
    let builder = tree_builder::TreeBuilder::new(Dom::new());
    let mut tok = tokenizer::Tokenizer::new(builder);
    tok.feed(html);
    tok.end();
    tok.sink.sink
}
