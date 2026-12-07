//! 장난감 브라우저의 명령행. 각 명령이 파이프라인의 한 단계다.
//!
//!   toybrowser tokens     <file.html> [--trace N] [--chunk N] [--nows]
//!   toybrowser tree       <file.html> [--trace N] [--nows]
//!   toybrowser csstokens  <file.css>
//!   toybrowser css        <file.css>
//!   toybrowser style      <file.html> [--css <file.css>]
//!   toybrowser layout     <file.html> [--css <file.css>] [--width N]
//!   toybrowser paint      <file.html> [--css <file.css>] [--width N]
//!
//! 뒤의 넷은 HTML 을 끝까지 파싱한 뒤 `<style>` 안의 시트와 `--css` 로 준 시트를 함께 적용한다.

use std::process::ExitCode;
use toybrowser::css::{self, Stylesheet};
use toybrowser::dom::{Dom, NodeData, QuirksMode};
use toybrowser::html::{self, read_file, tokenizer, tree_builder};
use toybrowser::html::tokenizer::{Token, TokenSink, TokenSinkResult, Tokenizer};
use toybrowser::{layout, paint, style};

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let code = match args.first().map(String::as_str) {
        Some("tokens") => cmd_tokens(&args[1..]),
        Some("tree") => cmd_tree(&args[1..]),
        Some("csstokens") => cmd_css_tokens(&args[1..]),
        Some("css") => cmd_css(&args[1..]),
        Some("style") => cmd_pipeline(&args[1..], Stage::Style),
        Some("layout") => cmd_pipeline(&args[1..], Stage::Layout),
        Some("paint") => cmd_pipeline(&args[1..], Stage::Paint),
        _ => {
            eprintln!("usage: toybrowser tokens|tree|csstokens|css|style|layout|paint <file> [options]");
            return ExitCode::from(2);
        }
    };
    ExitCode::from(code)
}

enum Stage {
    Style,
    Layout,
    Paint,
}

/// 명령행의 `--옵션 값` 을 읽는다. (위치 인자들, 옵션 이름 → 값)
fn parse(args: &[String], flags: &[&str]) -> (Vec<String>, Vec<(String, String)>) {
    let mut pos = Vec::new();
    let mut opts = Vec::new();
    let mut i = 0;
    while i < args.len() {
        let a = &args[i];
        if a.starts_with("--") && flags.contains(&a.as_str()) && i + 1 < args.len() {
            opts.push((a[2..].to_string(), args[i + 1].clone()));
            i += 2;
        } else {
            pos.push(a.clone());
            i += 1;
        }
    }
    (pos, opts)
}

/// 옵션 값 (있으면 `u32` 로).
fn num(opts: &[(String, String)], name: &str) -> Option<u32> {
    opts.iter().find(|(k, _)| k == name).and_then(|(_, v)| v.parse().ok())
}

fn input(args: &[String]) -> Result<(String, Vec<(String, String)>), u8> {
    let (pos, opts) = parse(args, &["--trace", "--chunk", "--css", "--width"]);
    let Some(path) = pos.first() else {
        eprintln!("usage: toybrowser <command> <file> [--trace N] [--chunk N] [--css FILE] [--ppm FILE]");
        return Err(2);
    };
    match read_file(path) {
        Ok(text) => Ok((text, opts)),
        Err(e) => {
            eprintln!("toybrowser: cannot read {}: {}", path, e);
            Err(1)
        }
    }
}

// ---- tokens: 토큰을 한 줄에 하나씩 찍는 싱크

/// 토큰을 그대로 찍는 `TokenSink` (html5ever 실습의 TokenSink 와 같은 일).
struct DumpSink {
    n: usize,
    hide_ws: bool,
    errors: usize,
    skipped: usize,
}

impl TokenSink for DumpSink {
    fn process_token(&mut self, token: Token) -> TokenSinkResult {
        if self.hide_ws {
            if let Token::CharacterTokens(c) = &token {
                if c.chars().all(char::is_whitespace) {
                    self.skipped += 1;
                    return TokenSinkResult::Continue;
                }
            }
        }
        self.n += 1;
        if matches!(token, Token::ParseError(_)) {
            self.errors += 1;
        }
        println!("{:4}  {}", self.n, tokenizer::show(&token));
        TokenSinkResult::Continue
    }
}

fn cmd_tokens(args: &[String]) -> u8 {
    let Ok((text, opts)) = input(args) else { return 1 };
    let hide_ws = args.iter().any(|a| a == "--nows");
    let chunk = num(&opts, "chunk").unwrap_or(0) as usize;
    let mut tok = Tokenizer::new(DumpSink { n: 0, hide_ws, errors: 0, skipped: 0 });
    if let Some(n) = num(&opts, "trace") {
        tok.tracing = true;
        tok.trace.reserve(n as usize);
    }
    // 입력을 조각으로 나눠 넣어도 토큰은 같다 (html5ever 실습 3: 조각 경계).
    if chunk == 0 {
        tok.feed(&text);
    } else {
        let chars: Vec<char> = text.chars().collect();
        for piece in chars.chunks(chunk) {
            tok.feed(&piece.iter().collect::<String>());
        }
    }
    tok.end();
    let sink = tok.sink;
    if sink.skipped > 0 {
        println!("      (공백만 든 문자 토큰 {}개는 --nows 로 감췄다)", sink.skipped);
    }
    println!("-- {} tokens, {} parse errors", sink.n, sink.errors);
    if tok.tracing {
        let n = num(&opts, "trace").unwrap_or(40) as usize;
        println!("\n-- state trace (first {} steps)", n.min(tok.trace.len()));
        println!("{:>4}  {:<30} {:<5} → {:<30}", "step", "state", "char", "next state");
        for (i, s) in tok.trace.iter().take(n).enumerate() {
            let ch = match s.ch {
                Some(c) if c == '\n' => "⏎".to_string(),
                Some(c) => format!("{:?}", c),
                None => "·".to_string(),
            };
            println!("{:>4}  {:<30} {:<5} → {:<30}", i + 1, format!("{:?}", s.state), ch, format!("{:?}", s.next));
            for e in &s.emitted {
                println!("      ↳ {}", e);
            }
        }
    }
    0
}

// ---- tree: 토크나이저 → 트리 빌더 → DOM

fn cmd_tree(args: &[String]) -> u8 {
    let Ok((text, opts)) = input(args) else { return 1 };
    let skip_ws = args.iter().any(|a| a == "--nows");
    let mut builder = tree_builder::TreeBuilder::new(Dom::new());
    builder.tracing = opts.iter().any(|(k, _)| k == "trace");
    let mut tok = Tokenizer::new(builder);
    tok.feed(&text);
    tok.end();
    let builder = tok.sink;
    let dom = builder.sink;
    print!("{}", dom.dump(dom.document(), skip_ws));
    println!("\n-- {} nodes, quirks mode {:?}, {} parse errors",
        dom.nodes.len(), doc_quirks(&dom), dom.errors.len());
    for e in &dom.errors {
        println!("   parse error: {}", e);
    }
    if builder.tracing {
        let n = num(&opts, "trace").unwrap_or(usize::MAX as u32) as usize;
        println!("\n-- tree builder trace ({} of {} lines)", n.min(builder.trace.len()), builder.trace.len());
        for line in builder.trace.iter().take(n) {
            println!("{}", line);
        }
    }
    0
}

fn doc_quirks(dom: &Dom) -> QuirksMode {
    match dom.data(dom.document()) {
        NodeData::Document(d) => d.quirks_mode,
        _ => QuirksMode::NoQuirks,
    }
}

// ---- csstokens / css: CSS 토큰과 규칙

fn only_file(args: &[String], cmd: &str) -> Option<String> {
    let path = args.iter().find(|a| !a.starts_with("--")).cloned();
    if path.is_none() {
        eprintln!("usage: toybrowser {} <file.css>", cmd);
    }
    path
}

fn cmd_css_tokens(args: &[String]) -> u8 {
    let Some(path) = only_file(args, "csstokens") else { return 2 };
    let Ok(text) = read_file(&path) else {
        eprintln!("toybrowser: cannot read {}", path);
        return 1;
    };
    let mut p = css::parser::Parser::new(&text);
    for (i, (line, t)) in p.dump().into_iter().enumerate() {
        println!("{:4}  line {:>3}  {}", i + 1, line, css::tokenizer::show(&t));
    }
    0
}

fn cmd_css(args: &[String]) -> u8 {
    let Some(path) = only_file(args, "css") else { return 2 };
    let Ok(text) = read_file(&path) else {
        eprintln!("toybrowser: cannot read {}", path);
        return 1;
    };
    let sheet = css::parse_stylesheet(&text);
    for (i, rule) in sheet.rules.iter().enumerate() {
        println!("rule {}  (line {})", i + 1, rule.line);
        for s in &rule.selectors {
            println!("    selector  {:<22} specificity {}", s.text, s.specificity());
        }
        for d in &rule.declarations {
            println!("    line {:>3}  {}: {}{}", d.line, d.name, css::show_value(&d.value), if d.important { "  !important" } else { "" });
        }
    }
    for (line, name) in &sheet.at_rules {
        println!("skipped  line {:>3}  @{}  (이 장난감은 @규칙을 처리하지 않는다)", line, name);
    }
    for (line, msg) in &sheet.errors {
        println!("parse error  line {:>3}  {}", line, msg);
    }
    println!("-- {} rules, {} parse errors, {} at-rules skipped", sheet.rules.len(), sheet.errors.len(), sheet.at_rules.len());
    0
}

// ---- style / layout / paint: 스타일 → 박스 트리 → 블록 레이아웃 → 글자 화면

fn cmd_pipeline(args: &[String], stage: Stage) -> u8 {
    let Ok((text, opts)) = input(args) else { return 1 };
    // 1) 파싱: HTML → DOM (`<style>` 안의 글자도 텍스트 노드로 들어 있다)
    let mut dom = html::parse_document(&text);
    // 2) 스타일시트 모으기: UA 시트, 문서 안의 <style>, 그다음 --css 로 준 파일 (캐스케이드 순서)
    let mut sheets: Vec<Stylesheet> = vec![css::parse_stylesheet(style::UA_STYLESHEET)];
    let mut origins: Vec<String> = vec!["UA stylesheet".to_string()];
    for css_text in style::inline_stylesheets(&dom) {
        origins.push("<style>".to_string());
        sheets.push(css::parse_stylesheet(&css_text));
    }
    if let Some((_, path)) = opts.iter().find(|(k, _)| k == "css") {
        match read_file(path) {
            Ok(t) => {
                origins.push(path.clone());
                sheets.push(css::parse_stylesheet(&t));
            }
            Err(e) => {
                eprintln!("toybrowser: cannot read {}: {}", path, e);
                return 1;
            }
        }
    }
    // 3) 스타일: 매칭 + 캐스케이드 + 상속
    let styled = style::style_document(&mut dom, &sheets);
    if matches!(stage, Stage::Style) {
        for (i, (sheet, origin)) in sheets.iter().zip(&origins).enumerate() {
            println!("stylesheet {}  {}  ({} rules, {} parse errors)", i + 1, origin, sheet.rules.len(), sheet.errors.len());
        }
        for el in &styled {
            println!("{}{}", el.label, if el.hits.is_empty() { "  (맞는 규칙 없음)" } else { "" });
            for hit in &el.hits {
                println!("    ← {:<22} specificity {}  rule #{}", hit.selector, hit.specificity, hit.order);
            }
            println!("    {}", el.computed);
        }
        println!("-- {} elements, {} rules", styled.len(), sheets.iter().map(|s| s.rules.len()).sum::<usize>());
        return 0;
    }
    // 4) 레이아웃: 박스 트리 구축 + 블록 서식
    let width = num(&opts, "width").unwrap_or(320) as f32;
    let Some(mut root) = layout::build_box_tree(&dom) else {
        eprintln!("toybrowser: no root element");
        return 1;
    };
    layout::layout(&mut root, 0.0, 0.0, width);
    if matches!(stage, Stage::Layout) {
        print!("{}", root.dump(0));
        println!("-- viewport width {} px, document height {} px", width, root.height.round());
        return 0;
    }
    // 5) 페인트: 화면(글자 격자)에 그린다
    let mut canvas = paint::Canvas::new(width, root.height.max(paint::CELL_H));
    paint::paint(&root, &mut canvas);
    println!("{}", canvas.render());
    println!("-- {}x{} px, {} painted items (한 글자 = {}x{} px)", width, canvas.rows as f32 * paint::CELL_H, canvas.items, paint::CELL_W as i32, paint::CELL_H as i32);
    0
}

