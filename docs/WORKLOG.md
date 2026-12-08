# WORKLOG — webbrowser-lab

Running log so work can be resumed after a context loss. Newest entries at the bottom.
Paths: SITE=~/lectures/webbrowser/webbrowser-lab,
SCRATCH=~/.cache/lab-kit-scratch/browser (subdirs: dl/ scripts/ logs/).
Local server port 8135.
NOTE 2026-12-05: the first session used SCRATCH=/tmp/zc-scratch/browser; the machine rebooted and /tmp
was wiped, so every scratch item listed below is GONE (sparse clones, crates, scripts). Only `$SITE` survived.
Everything under /tmp must be re-fetched if it is needed again (see "다음에 할 일").

## Layout of this site

- `docs/WORKLOG.md` this file · `docs/sources.md` exact versions/commits of everything in `src/` ·
  `docs/errata.md` slide-design claims that the source contradicts · `docs/kit-issues.md` kit bugs + local patches
- `src/` curated original sources, `src.manifest.json` areas/files
- `course/` guest `/home/student` (pages/, toybrowser/) · `rootfs/overlay/` guest overlay
- `scripts/` image build + curation helpers · `tests/` kit tests

## Scratch inventory (SCRATCH)

- `servo/servo` Servo @ a5b6c539d29b… (sparse: components ports support)
- `stylo/stylo` Stylo @ 53f67a4d1486… (sparse: style selectors style_derive style_traits)
- `html5ever/html5ever` html5ever repo @ tag html5ever-v0.40.1 (d7232d7) · `html5ever/492f52a` worktree @ main 492f52a (what the slides used)
- `cssparser/cssparser` rust-cssparser @ 2436e43 (main, what the slides used; tag v0.38.0 also fetched)
- `ipc-channel/ipc-channel` @ f121405 (main, what the slides used)
- `mozjs/mozjs` mozjs @ 37f1c8fc8ebe… (sparse: mozjs, mozjs-sys/src, js/src/{frontend,gc,jit,vm,builtin,doc})
- `crates/<name>/<name>-<ver>.crate` + `crates/<name>/x/<name>-<ver>/` extracted (html5ever, cssparser, taffy, webrender, ipc-channel)
- `scripts/parse_slides.py` → `cited.json` (all cited files/code points) · `scripts/report_cited.py` · `scripts/reconcile.py`

## Facts established (verified)

- GitHub only serves a commit by its FULL sha; `git fetch --depth 1 origin <12-char>` fails ("couldn't find remote ref").
  Resolve with `https://api.github.com/repos/<o>/<r>/commits/<short>` (message has control chars → json strict=False).
- Full shas: servo a5b6c539d29b6acc47e892a9aa3ba2740e60058b (2026-11-18) · stylo 53f67a4d1486efcd742ec3a700fa3f89f45fec7a (2026-11-16)
  · mozjs 37f1c8fc8ebe7ad26cd88fdb9b203a28fe1860da (2026-11-15) · html5ever main 492f52a02fd07c2321e59ccff90038e26b9c90bc (2026-11-14)
  · cssparser main 2436e4330d8fa0c5208c12c6d2306f5e2a43c71f (2026-11-16) · ipc-channel main f1214051be070ee51fcf4b9550b7015b3b942899 (2026-11-01)
- Slides' "줄 수" convention = `len(text.split("\n"))` (newlines+1).
- Slides cite a 9th repo tag `SpiderMonkey js/...` = mozjs `mozjs-sys/mozjs/js/...`.
- Slide line numbers match the sources EXCEPT html5ever/cssparser/ipc-channel, where they were filled against
  GitHub *main* commits later than the releases Servo builds (see sources.md). DECISION: ship what Servo builds
  (crates.io) and re-derive every line number; record drift in errata.md.

## Log

- 16:44 cloned servo/stylo (first attempt failed: short sha), downloaded crates, extracted.
- 16:56 resolved full shas, sparse checkouts done for servo/stylo/mozjs; html5ever/cssparser/ipc-channel analysed; SITE skeleton created.
- 00:50 (2026-12-05, second session) took over. Read lab-kit README/SITE-RECIPE, sources.md, chapter map.
- 00:54 GUEST DECISION = Rust guest (option a). Copied read-only from rust-lab into `images/`: `bzImage`
  (4,063,744 B, sha256 d85d041a…), `base.cpio.gz` (5,054,007 B, sha256 df6a7fc0…), `rust-version`,
  `9p/` (fs.json 157,909 B + 2,256 zstd chunks, 162 MB on disk = rustc/cargo 1.97.1 i686 + gcc 15 as linker);
  `rootfs/generated/` (symlinks into /mnt/9p/u/usr). Reason: the course reads Rust; the toy browser is
  Rust and mirrors html5ever/cssparser/Stylo idioms directly. Cost: first `cargo build` per chapter page
  is a real compile in the emulator (measured below), published size +170 MB (fine vs 1 GB).
- 00:56 overlay written (`rootfs/overlay/`: init, inittab, profile.d/lab.sh, passwd/group/shadow,
  hostname=webbrowser-lab, sbin/lab-shell, lab-srcwatch, ~/.cargo/config.toml). `scripts/repack-initramfs.py`
  (course/ -> /home/student, target/ skipped, fixed mtime) -> `images/rootfs.cpio.gz` 5,067,568 B.
  kit-sync done. site.json written (512 MB, serial, ready "Browser Lab -- ").
- 00:57 `node tests/boot-test.mjs`: boot 5.6 s (Node v86), 6/6 checks (rustc 1.97.1, cargo 1.97.1, gcc,
  kernel 6.12, pages present). 12 s wall for the whole test.
- 00:57 gen-src-index on all 636 files: 735,892 lines, 15,452 symbols. Size vs --max-refs: 400 -> 3,859 KB
  (too big), 100 -> 2,637 KB, 40 -> 2,070 KB. USE `--max-refs 100` (2.6 MB < 3 MB).
- 01:05 toy browser crate started: `course/toybrowser/` (Cargo.toml, src/lib.rs, src/main.rs = CLI,
  src/html/{mod,tokenizer,charref}.rs). Host has rustc/cargo 1.97.1 too (same version as the guest):
  `~/.rustup/toolchains/1.97.1-x86_64-unknown-linux-gnu/bin/{cargo,rustc}` (the rustup
  proxies break under this shell wrapper). `cargo build` + `cargo run -- tokens ../pages/01-tokens.html`
  work on the host: 120 tokens, 4 parse errors for 01-tokens.html (--nows).
- 01:10~01:30 GUEST TIMINGS (Node v86, host load average 9–24 because five agents build in parallel, so
  these are worst-case): boot 5.6 s (idle) … 12 s (loaded). hello world `cargo build` cold 39 s
  (guest user 9.7 s), warm 15 s. toy crate 1,578 lines (tokenizer 1109 + charref 325 + main 144):
  clean build 137–197 s (guest user 149 s), touching only src/main.rs 53–87 s (the generic Tokenizer is
  monomorphised in the bin crate, so the bin recompiles even when only main.rs changed).
  => A full compile per chapter page is 2–3 min under load. Decision pending between (W) workspace of
  stage crates and (P) shipping a prebuilt target/ so cargo finds it fresh. Testing (P).
- 01:31 KIT UPDATE applied (coordinator message): kit-sync again; gen-src-index.py now records
  `pub const trait` etc. Regenerated with `--max-refs 100`: 15,458 symbols, 2,638 KB; no symbol named
  `trait`/`unsafe`; TreeSink/TokenSink/DomTypes/SelectorImpl/EventTarget present.
- 01:37 PREBUILT TARGET TEST (single boot, host loaded): after `cargo build` (201.8 s loaded), setting every
  mtime of src/Cargo.toml/target to 1795600000 -> `cargo build` = "Finished" in 1.12 s (FRESH, nothing
  recompiled). target files +1000 s newer -> fresh too (1.05 s). `touch src/lib.rs` -> recompiles (126 s).
  Exported target/ through /mnt/host: 22 files, 285,710 bytes as tar.gz.
  DECISION = (P): one crate + a prebuilt `course/toybrowser/target/` baked into the initramfs (the repack
  script gives every file the same mtime). Unmodified sources: every `cargo run` is ~1–2 s. Edited
  sources: cargo recompiles for real (2–3 min in the emulator) — that is the honest edit-build loop and
  is documented as slow. Script: scripts/prebuild-toy.mjs (to be moved from scratch).
- 01:40 tree builder + DOM written (`src/dom.rs`, `src/html/tree_builder.rs`, `html::parse_document`,
  `toybrowser tree`). Host test on pages/02-tree.html: lists, p-in-block, adoption agency and foster
  parenting come out right; fixing after-head (`<meta>` after `<head>`), `</head>` in AfterHead, and
  in-cell start tags (`<td>a<td>`).
- 13:20 (third session) took over. 13:33 found the tree-builder bug that stopped the 01:40 fixes: `step_before_head`
  set `mode = AfterHead` after `<head>` (must be `InHead`) -> every `</title>`/`</head>` after a real `<head>` was
  processed in AfterHead, head never popped, 1 false parse error. Fixed; host: 02-tree.html 97 nodes, 6 (expected)
  parse errors; `<meta>` after `</head>`, `</head>` in AfterHead, `<td>a<td>` all right.
- 13:50 toy browser now covers the whole pipeline (5,392 lines): `css/{tokenizer,parser,stylesheet}.rs`,
  `style/{selector,matching,cascade}.rs`, `layout/mod.rs`, `paint/mod.rs`; CLI `tokens tree csstokens css style
  layout paint`. UA stylesheet in `style::UA_STYLESHEET`. Fixtures `pages/04-style.css`, `pages/05-style.html`.
  Host build: CARGO_TARGET_DIR=SCRATCH/host-target + toolchain 1.97.1 (see 01:05). NOT done: event/, arch/.
- 13:54 `scripts/prebuild-toy.mjs` moved from scratch (exports target/ through the 9p share with
  `emulator.read_file("/host/target.tgz")`; `--export course/toybrowser/target --test-fresh`).
  `repack-initramfs.py` now KEEPS `course/toybrowser/target/` (skips only debug/incremental); the 32 MB host-built
  target there was deleted. Guest prebuild started 13:54 in the background -> SCRATCH/logs/prebuild-2.log.
- 14:01 GUEST GREEN. Guest prebuild of the 5,392-line crate: boot 10.7 s, clean `cargo build` 259.5 s (guest says
  4m15s), fresh with image mtimes 0.68 s / 0.51 s. Exported target/ = 22 files, 3.4 MB (1,110,633 B tar.gz) ->
  `course/toybrowser/target/`. `images/rootfs.cpio.gz` 5,114,138 -> 7,007,394 B (183 entries).
  `tests/boot.json` 11 checks (rustc, cargo, gcc, kernel, pages, cargo build Finished, tokens/tree/css/layout
  expected lines): boot-test 11/11, boot 9.6 s, 27 s wall (run 14:02 myself).
- 14:03 chapters.json (tokens, tree, css, style) + examples-meta/{tokens,tree,css,style}.json (3+3+2+3 = 11
  examples) + class-notes/{tokens,tree,css,style}.html written. Slides covered: 11,10 | 12,10,8 | 14 | 16,17(15,19,20).
- 14:05 analysis/{tokens,tree,css,style}.json (5+5+5+5 = 20 items, every range checked against src/ by gen-pages).
  `gen-pages`: 5 pages (index + 4 chapters), 11 examples, 20 analysis items; link check OK. `pages-test` OK.
- 14:07 `examples-test` (all 4 classes, one boot each): 10/11 -> `style/style_match` failed only because the step's
  `cut -c1-110` truncated the expected text; steps changed to pattern ranges (`sed -n '/^h1#main.title/,/^em/p'`,
  `grep -B3 'display: none' | tail -4`); class `style` rerun 3/3. Full rerun started 14:09 ->
  SCRATCH/logs/examples-2.log (read it; if it says 11 passed the examples are final).
- 14:08 README.md (Korean), .gitignore (tests/out, node_modules, *.tgz; toybrowser/target is tracked on purpose),
  docs/kit-issues.md (no kit defect found this run) written. README "검증 범위" says the real-browser check was NOT done.

## 다음에 할 일 (in order)

1. If examples-2.log is not "11 passed": fix, rerun `node tests/examples-test.mjs <class>`.
2. Browser check (one tab): `python3 scripts/serve.py 8135`, open http://127.0.0.1:8135/tokens/index.html, wait for
   준비됨, press ▶ (`window.labEmulator.keyboard_send_text` for typing), check the analysis excerpt line numbers and a
   symbol link, 2-3 screenshots into docs/screenshots/, close the tab, stop the server.
3. More chapters along the pipeline. The toy needs new modules first (each new code => rerun prebuild, ~5 min):
   `arch`/`event` (slides 5, 9), DOM (8), navigation (6), Stylo properties (15), parallel/invalidation (18),
   layout details (19-25), WebRender (26-30), SpiderMonkey (31-37). Reuse the fixtures already in course/pages.
4. Left out on purpose in the 4 chapters (record in the pages when extended): `BufferQueue`/`Suspend` in html5ever,
   char_ref tokenizer, foreign content, ServoParser::tokenize, Stylo SelectorMap/bloom/rule tree, cssparser
   `parse_nested_block`, `try_parse` details.
- 14:11 `examples-test` full rerun (after the step fix + `| tail -4`): 11/11 passed, 0 manual -> SCRATCH/logs/examples-2.log.
- 14:10-14:12 REAL BROWSER CHECK (ZCode in-app browser, one tab 1280x900, server `serve.py 8135`): hub, tokens and tree
  chapter pages boot to 준비됨; ▶ ran the first example of `tokens` ("-- 118 tokens, 4 parse errors") and of `tree`;
  analysis excerpt shows true line numbers (states.rs 49-60), 5 file:line links + 11 symbol links per analysis block.
  Screenshots: docs/screenshots/{01-tokens-vm,02-tokens-analysis,03-hub}.png (712 KB total). Tab closed, server stopped.
  MEASURED downloads (Resource Timing, tree chapter): wasm 1.9 MB, bzImage 3.9, rootfs.cpio.gz 6.7, src-index.json 2.6,
  9p toolchain 64.9 MB (18 requests) by 준비됨 and 84.3 MB (58 requests) after the first `cargo run`.
  => site.json tip rewritten (85 MB, mostly during boot; cargo run 1-2 s; edit = 4-5 min). NOT checked in the browser:
  css/style chapters, symbol click (xref list), live source, upload/download, theme toggle, console errors.
- 14:13 pages regenerated with the new tip; pages-test OK. State is consistent: boot-test 11/11, examples-test 11/11,
  pages-test OK. No background job, server or browser tab left running.
- Observation (not a bug we patched): the design uppercases section h2 (`소스 분석 — HTML5EVER …`), see kit-issues.md.
- 14:16 STALENESS GUARD added: `scripts/toy-source-digest.mjs` (sha256 over course/toybrowser/src/** + Cargo.toml +
  Cargo.lock; same value from node and python, verified). `prebuild-toy.mjs` writes `target/.source-sha256` after the
  export; `repack-initramfs.py` refuses to pack a target/ whose stamp is missing or differs (both branches tested,
  image untouched). Reason: all image files share one mtime, so cargo would call a stale prebuilt binary "fresh".
  Stamp written by hand for the current target (built 13:55-13:59 from the current sources): 6241e942…
  Final image `images/rootfs.cpio.gz` 7,007,507 B (184 entries). On it: boot-test 11/11, examples-test style 3/3
  (full 11/11 was on the previous image that differed only by the 65-byte stamp file).

## 배포 전 점검: 매달린 심볼릭 링크 (2026-12-08)
- `rootfs/generated/` 의 심볼릭 링크 101개(rust-lab 에서 그대로 복사한 것, 대상이 게스트 안 경로 `/mnt/9p/u/...` 라 저장소 밖으로 매달려 있음)가 GitHub Pages 빌드를 깨뜨린다. 조직의 `rust-lab` 저장소가 12-05 부터 같은 이유로 빌드에 실패했다(실패 로그: Jekyll 이 `rootfs/generated/usr/include` 을 따라가다 `Errno::ENOENT`).
- 고친 것: 링크를 rust-lab 의 `rootfs/toolchain-links.tsv`(게스트 안 경로 ↔ 대상, 101개 — 추적된 심볼릭 링크와 한 줄도 다르지 않았다)로 옮기고 `scripts/repack-initramfs.py` 가 목록을 읽어 링크 항목을 넣게 했다. `rootfs/generated/` 에는 `etc/rust-version` 만 남는다.
- 확인: 다시 만든 `images/rootfs.cpio.gz` 와 이전 이미지의 항목을 이름·종류·모드·소유자·내용으로 비교 — 331항목이 모두 같다(항목 순서와 inode 만 다름). `node tests/boot-test.mjs` 11/11(27초), `node tests/examples-test.mjs` 11/11(92초).

## 교정 읽기 (2026-12-07~08)

소스 분석 항목을 원본 소스와 대조한 기록이다. 항목 번호는 0부터, “발췌 N-M”은 `lines` 필드다.
`analysis/` 4개 파일 20항목을 보고 51건을 고쳤다. `class-notes/` 4개 파일의 코드 인용 157군데를 대조해 21건을 고쳤다. 다 보았다. 확인 못 한 것: 슬라이드 장 번호 인용, `examples/tokenize.rs`(사이트 `src/` 에 큐레이션되지 않음). 노트 대조 중에 장난감 브라우저 `style/selector.rs` 의 `parse_selector` 가 복합 셀렉터를 왼쪽부터 쌓아 결합자가 든 셀렉터(`div .title`, `#main > p`)가 거꾸로 맞춰지는 결함을 찾았다 — 아래 "장난감 브라우저 셀렉터 결함" 참조.

- 11:00 시작. 원본 백업 backup/*.orig, 기준선 gen-pages·pages-test 통과(backup/baseline-*.log)
- analysis/tokens.json 5항목 검사, 11건 고침 — [0] 변형 수 80→47, 주석 있는 변형 34개, PLAINTEXT 는 RawKind 아님(별도 변형); 발췌 49-60→33-87, symbols +RawKind | [1] 글자 토큰에 NullCharacterToken 빠짐, 장난감 TokenSinkResult 는 세 변형뿐("같은 변형들"→셋만) | [2] "Data 가 첫 경우인 이유=가장 흔한 상태" 단정 약화, 장난감 match 는 step_state 에 있음; 발췌 720-729(머리만)→720-778, symbols +data_state_simd_fast_path | [3] </title> 은 RCDATA 상태; 발췌 444-466(Tag 리터럴 중간에서 끊김)→444-490 | [4] 발췌 265-284(match 중간에서 끊김)→265-296 | 검증 gen-pages·pages-test 통과 | 도구 메모: 패치 도구가 대체 경로(원문 교체)로 갈 때 한 항목의 필드 두 개를 한 번에 바꾸면 위치가 틀어져 "[0] lines: 원문에서 값을 찾지 못했다" 로 멈춘다(아무것도 쓰지 않음). 항목당 한 필드씩 patch 를 text/symbols/lines 세 번으로 나눠 적용했다.
- analysis/tree.json 5항목 검사, 14건 고침 — [0] 장난감 Dom 은 markup5ever TreeSink 이 아니라 자기 쪽 같은 이름 트레이트 구현; symbols 에서 발췌에 없는 NodeOrText·QuirksMode 제거 | [1] 제목 "모드 하나가 규칙 함수 하나"→"match 가지 하나", 본문 "in_body 함수 하나…각자 함수다"→ step 의 InsertionMode::InBody 가지(414-1006줄); 발췌 95-110→95-114 | [2] 발췌 332-352(match result 머리에서 끊김)→332-372, symbols +step_foreign | [3] 제목 "여덟 단계"→"바깥 회전은 여덟 번까지"(for _ in 0..8, 단계 주석은 20까지), Noah's Ark 절은 adoption_agency 근처가 아니라 create_formatting_element_for(1516)에 있음; 발췌 713-732→713-777 | [4] 발췌 1911-1928(요소 생성 호출 앞에서 끊김)→1911-1940, "이 순간부터 스크립트가 볼 수 있는 DOM 의 일부"→"트리에 붙는 것은 그다음 append" | 검증 통과 | 의문: [3] "</b> 가 현재 열린 요소가 아니면"은 1단계 조건(현재 노드가 그 이름인데 활성 서식 목록에 없으면 pop·복귀)의 대략적 요약이라 그대로 둠
- analysis/css.json 5항목 검사, 15건 고침 — [0] "변형마다"→"대부분의 변형에"(Delim·Comment·Colon·Semicolon·Comma 등에는 다이어그램 링크 없음), "문자열을 새로 만들지 않는다"→"가능하면 …"(이스케이프·NUL 이 있으면 consume_name·consume_quoted_string 이 String 을 새로 만든다), 장난감 문자열 변형 이름 String→Str, "구두점만 남긴"→"구두점 등을 남긴"(WhiteSpace·BadString 도 더 있음); 발췌 21-50→21-142(본문이 가리키는 Function 주석 141줄이 밖이었다) | [1] "가장 아래쪽 함수를 쓴다"→"가운데 함수(next_including_whitespace)"(선택자 파서 try_parse_combinator 2848줄이 그것을 쓰고, 맨 아래 함수는 주석 보존용이라고 적혀 있다); 발췌 574-612(주석 한가운데서 시작·함수 한가운데서 끊김)→566-635, symbols +next_including_whitespace | [2] 발췌 25-45(주석 한가운데서 끊겨 parse_value 서명이 없었음)→25-57; symbols 에서 발췌에 없는 AtRuleParser·QualifiedRuleParser 제거, +parse_value | [3] 발췌 450-466(match 가지 한가운데)→450-479, symbols +parse_at_rule·parse_qualified_rule | [4] 발췌 376-392(빈 줄로 시작·호출 한가운데서 끊김)→377-497; "@import·@media·@namespace 를 가른다"에서 @media 제거(이 함수에는 Media 가지가 없고 nested().parse_at_rule_prelude 로 넘긴다), 본문이 넘기는 곳 AtRuleBodyParser(src 에 없는 이름)→parse_block; symbols +TopLevelRuleParser·parse_block·AtRulePrelude | 검증: gen-pages·pages-test 통과 | 의문: [1] "선언 하나가 실패해도 다음 선언이 살아 남는 이유의 절반이 여기 있다"는 해석이라 그대로 둠(선언 복구의 주된 장치는 RuleBodyParser::next 의 parse_until_after(Delimiter::Semicolon), 286-294줄). "함수·괄호·대괄호"에 중괄호(CurlyBracketBlock)가 빠져 있지만 불완전한 나열일 뿐이라 고치지 않음. CowRcStr·at_start_of 는 인덱스에 없어 심볼로 추가하지 못함.
- analysis/style.json 5항목 검사, 11건 고침 — [0] "Unknown" 의 예로 든 :hover 가 틀렸다(NonTSPseudoClass 는 bool 을 돌려준다); Unknown 을 내는 곳은 무효화 전후 비교 도중의 :has()(match_relative_selectors 632-641줄)·:scope(1297-1306줄)·nth(1405-1412줄)이고 이유는 "계산이 비싸서"다 → 예와 이유를 그에 맞춰 고침, "장난감은 상태 가상 클래스가 없으니"→":has() 도 전후 비교도 없으니"; 발췌 259-281(281줄이 다음 함수 주석의 첫 줄로 끊김)→259-310 | [1] 해설이 읽는 재귀 호출(923줄)·결합자별 재시작(950-983줄)이 발췌 밖 → 843-868→843-991(함수 전체, 149줄) | [2] 발췌 1502-1504(세 줄 함수)→1492-1568: 구조체 필드와 Iterator::next(결합자를 만나 None 을 돌려주고 next_combinator 에 넣는 곳)까지 | [3] "원천·중요도·명시성·소스 순서가 여기서 이미 순서로"에서 중요도 제거(!important 는 규칙 트리 삽입 때 가린다: RuleCollector::collect_all 주석·insert_ordered_rules_with_important), 장난감의 for … in rules 매칭 반복은 style_document 안이 아니라 그것이 부르는 visit 안(style/mod.rs 103줄); 발췌 1744-1760(if 블록 한가운데서 끊김)→1744-1782, symbols +RuleCollector | [4] 발췌 81-108(cascade_rules 호출 인자 한가운데서 끊김)→81-118; symbols 에서 발췌에 없는 apply_declarations 제거, +StrongRuleNode·RuleCache | 검증: gen-pages·pages-test 통과 | 의문: [1] "대부분의 요소는 여기서 끝난다"와 [4] "(슬라이드 17장)"은 코드로 확인할 수 없어 그대로 둠. [3] "matches_selector 로 확정하여"는 실제로는 Stylo 의 Rule::matches_selector(stylist.rs 5125줄)가 matches_complex_selector 을 부르지만 같은 이름의 호출이라 그대로 둠. KleeneValue 정의(kleene_value.rs)는 src 에 없어 세 변형은 사용처로만 확인했다.
- class-notes/tokens.html 코드 인용 31군데 대조, 6건 고침 — "상태별 처리 함수"→`step()` 안의 `match`(mod.rs 720-2660); `State` 옆 스펙 앵커는 장난감에 없고 html5ever `states.rs` 의 대부분 변형(34/47) 위에 있음; `ProcessResult::Done` 은 토크나이저에 없음→`ProcessResult::Suspend`; `Data` 상태 특수 글자 `<` 만이 아니라 `<`·`&`·`\r`·`\0`(mod.rs 730, 2924); 장난감 `TokenSinkResult` 는 `main.rs` 가 아니라 `src/html/tokenizer.rs` 에 있고 `Script` 없이 `RawData(RawKind)`·`Plaintext` 뿐; RAWTEXT 끝 태그 비교에 `eq_ignore_ascii_case` 없음→`have_appropriate_end_tag` 의 `&tag.name == last` 를 `false` 로 | 검증: gen-pages·pages-test 통과 | 의문: `examples/tokenize.rs` 는 `src/html5ever/` 에 없어 대조 못함(원문도 "html5ever 저장소의"라 그대로 둠); `tokens` 명령의 `DumpSink` 는 `RawData` 로 전환하지 않으므로 RAWTEXT 실습은 `tree` 명령에서 드러난다.
- class-notes/tree.html 코드 인용 47군데 대조, 7건 고침 — "(모드 하나에 규칙 함수 하나)"→"(모드별 `match` 분기)"(html5ever 토크나이저·트리 빌더 `step` 모두 단일 `match`); 반환 변형 "중 하나를"→"같은 값을"(`DoneAckSelfClosing`·`ToPlaintext` 등 더 있음); `in table` foster parenting 은 공백이 아닌 글자 토큰에 적용(`InTableText` 1153줄·`process_chars_in_table` 768줄); "각 경우에 파서는 parse error 를 기록"→"스펙 위반인 경우에는"(`<p>글자<div>`·`<td>`/`<tr>`·html5ever `<li>` 생략 끝태그는 오류 없음); `ElementFlags` "(템플릿 안인지 등)"→"(`template` 요소인지 등)"(`markup5ever` 101줄); "파싱 알고리즘(문서/조각)이 노드에 새겨진다"→"파싱 알고리즘(`Normal`/`Fragment`)도 요소 생성에 넘겨진다"(`servoparser/mod.rs` 1924-1938, 2255-2279); `02-tree.html` "표 앞에 놓인 글자"→"표 안에 놓인 글자" | 검증: gen-pages·pages-test 통과 | 의문: "(슬라이드 8장, 10장)"은 코드로 확인할 수 없어 그대로 둠.
- class-notes/css.html 코드 인용 38군데 대조, 3건 고침 — 선택자 파싱은 `next_including_whitespace_and_comments()` 가 아니라 `next_including_whitespace()`(`stylo/selectors/parser.rs` 2848줄 등; 전자는 주석 보존용); "사용자가 구현할 트레이트가 둘이다"→"셋이다"(아래 목록에 `AtRuleParser`·`QualifiedRuleParser`·`DeclarationParser` 셋); 장난감은 `parse_value` 가 아니라 `ComputedValues::apply`(`style/cascade.rs` 141줄)에서 `border` 를 무시하므로 문장 구분 | 검증: gen-pages·pages-test 통과 | 의문: 없음
- class-notes/style.html 코드 인용 41군데 대조, 5건 고침 — `SelectorIter::next_sequence` 는 결합자+복합 셀렉터 쌍이 아니라 `Option<Combinator>` 를 돌려주고 이터레이터를 왼쪽 복합 셀렉터로 넘김(`selectors/parser.rs` 1499-1504); 캐스케이드 순서에서 중요도(`!important`)가 원천보다 앞섬(`rule_tree/level.rs` 147-171, `!important` 는 원천 순서를 뒤집음); `longhands.toml` 에 `inherited` 키 없음→`data.py` 의 `StyleStruct(..., inherited=…)` 와 `longhands.toml` 의 `struct`(`data.py` 882-904); `div .title` 의 명시성은 `(0,2,0)` 이 아니라 `(0,1,1)`(`style/selector.rs` 130-143); `inherit_from` 에서 `font_size: parent.font_size` 줄을 지우면 구조체 리터럴 컴파일 오류이고 `em` 부모 `p` 의 `font_size` 는 원래 16px(초기값과 동일)→`color: parent.color` 를 `color: Color::BLACK` 으로 바꾸면 `em` 글자색이 어떻게 되는가로 고침(`style/cascade.rs` 100, 118) | 검증: gen-pages·pages-test 통과 | 의문: 장난감 `style/selector.rs` 의 `parse_selector` 가 `compounds`·`combinators` 를 뒤집지 않아(주석 35줄·`matching.rs` 23줄과 불일치) `div .title`·`#main > p` 등 다중 복합 셀렉터 매칭에 장난감 쪽 버그가 있음(장난감 코드는 수정 대상 밖이라 그대로 두고 기록); "(슬라이드 15·17·19·20장)"은 코드로 확인할 수 없어 그대로 둠.

## 장난감 브라우저 셀렉터 결함 (2026-12-08~09)
- 노트 교정 읽기 중에 찾았다. `course/toybrowser/src/style/selector.rs` 의 `parse_selector` 는 복합 셀렉터를 왼쪽부터 쌓는데 `style/matching.rs` 는 `compounds[0]` 이 맨 오른쪽이라고 가정한다. 그래서 결합자가 든 셀렉터가 거꾸로 맞았다 — `div .title` 은 "`.title` 인 조상을 둔 `div`", `#main > p` 는 "`p` 를 부모로 둔 `#main`". 예제 시트의 `#main > p`(`#main` 은 h1 이라 자식 p 가 없다)는 어느 쪽이든 맞는 요소가 없어 예제 출력과 시험에 드러나지 않았고, style 장 노트의 "직접 해 보기"(`.title` → `div .title`)에서 드러났다.
- 고친 것: `parse_selector` 끝에서 `compounds`·`combinators` 를 뒤집는다(세 줄, 5,392→5,395줄).
- 확인: 호스트 rustc 로 스크래치 복사본을 빌드해 결함을 재현(`div .title`·`div > p`·`div p` 가 아무 요소에도 맞지 않음)한 뒤, 고친 코드로 맞는 요소를 확인. 게스트 안(다시 만든 이미지)에서 같은 확인과 "직접 해 보기"의 결과(`p.title` 에 `div .title` (0,1,1), `h1#main.title` 은 안 맞음)를 봤다. 검사 두 개를 `tests/boot.json` 에 넣었다(13가지).
- 이미지: `scripts/prebuild-toy.mjs --export … --test-fresh` 로 게스트 안에서 다시 빌드했다. 첫 `cargo build` 가 30분 한도로 끊겼다(그 사이 기계가 멈춰 있었다). 이어진 빌드가 49초에 끝났고 `--test-fresh` 의 검사(0.42초, fresh)도 통과했다. `boot-test` 13/13, `examples-test` 11/11.
- 남은 한계: 매칭이 가장 가까운 조상 하나만 따라가고 되돌아오지 않는다. `div p em` 처럼 더 위에 맞는 조상이 따로 있는 경우는 틀릴 수 있다.
