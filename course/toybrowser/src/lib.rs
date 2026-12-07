//! 장난감 브라우저. 모듈은 데이터가 지나가는 순서대로다.
//!
//! | 모듈 | Servo 쪽 대응 |
//! |---|---|
//! | `html::tokenizer`, `html::charref` | html5ever `src/tokenizer/` |
//! | `html::tree_builder` | html5ever `src/tree_builder/` |
//! | `dom`, `event` | `components/script/dom/` |
//! | `css` | cssparser `src/{tokenizer,parser,rules_and_declarations}.rs` |
//! | `style` | Stylo `selectors/`, `style/` |
//! | `layout` | `components/layout/`, taffy |
//! | `paint` | `components/layout/display_list/`, WebRender |
//! | `arch` | `components/constellation/`, `components/script/event_loop/` |

pub mod arch;
pub mod css;
pub mod dom;
pub mod event;
pub mod html;
pub mod layout;
pub mod paint;
pub mod style;
