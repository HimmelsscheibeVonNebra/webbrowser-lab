# `src/` 의 출처 — 정확한 버전과 커밋

이 사이트의 `src/` 에 들어 있는 원본 소스는 모두 아래 표의 버전이다. Servo 가 실제로 빌드하는
버전은 Servo 저장소의 `Cargo.lock`(`a5b6c539d29b`)에서 확인했고, 같은 내용을 `src/servo/Cargo.lock`
으로 함께 넣었다. 아무 파일도 고치지 않았고(발췌·해설은 페이지 쪽), 큐레이션 스크립트
(`scripts/curate-src.py`)가 원본에서 byte 그대로 복사한다.

`Cargo.lock` 의 버전 표기는 `name version source` 순서다.

| 영역 | 저장소 | 버전 · 커밋 | 받은 곳 | 무결성 |
|---|---|---|---|---|
| Servo 본체 | servo/servo | 0.8.0 개발 중, `a5b6c539d29b6acc47e892a9aa3ba2740e60058b` (2026-11-18) | GitHub, `components/` `ports/` `support/` sparse checkout | 커밋 sha |
| Stylo | servo/stylo | rev `53f67a4d1486efcd742ec3a700fa3f89f45fec7a` (2026-11-16) — `Cargo.lock`: stylo 0.24.0, selectors 0.43.0 (같은 rev) | GitHub, `style` `selectors` `style_derive` `style_traits` sparse checkout | 커밋 sha |
| html5ever | crates.io | html5ever **0.40.1**, markup5ever **0.40.0**, web_atoms **0.3.0**, tendril **0.5.1** | `static.crates.io` tarball | 아래 sha256 |
| cssparser | crates.io | **0.38.0** | `static.crates.io` tarball | 아래 sha256 |
| taffy | crates.io | **0.15.1** | `static.crates.io` tarball | 아래 sha256 |
| WebRender | crates.io | webrender **0.70.1**, webrender_api **0.70.0** | `static.crates.io` tarball | 아래 sha256 |
| ipc-channel | crates.io | **0.23.1** | `static.crates.io` tarball | 아래 sha256 |
| SpiderMonkey | servo/mozjs | mozjs 0.27.1 / mozjs_sys 153.7.0-1, `37f1c8fc8ebe7ad26cd88fdb9b203a28fe1860da` (2026-11-15) — `mozjs-sys/mozjs/js/` 아래 | GitHub sparse checkout | 커밋 sha |
| rcdom (참고용) | servo/html5ever | tag `html5ever-v0.40.1` = `d7232d746d3112f08926d169591576bd12fe2fdf` (2026-09-14) | GitHub | 커밋 sha |

crates.io tarball 의 sha256:

```
11119743ad110e8c1bdccd930d7f5c30c99e5fc76a7b63ec9807e84eef0c5f59  cssparser-0.38.0.crate
456a1a377e608e555d22ddab27ac0114bc7a7b4199078108e34c2aeae6c9b130  html5ever-0.40.1.crate
cf1d9c442a2ec790209da8a49f99f7dae0fad31ba24c9947b01ce5e8de8bddcb  ipc-channel-0.23.1.crate
0ab3dc68ac4a0f5719e560136778c1ee716e296030d75dbd4484e37e39e3a842  markup5ever-0.40.0.crate
31f7bd2d97198df05186f93a3a3c306845f40e8b3c22bf9279cdd7e5cf5fea7d  taffy-0.15.1.crate
5fed54709c5b3a53d09bb1c113ea4f5ceafd1e772ddcb0030a82e1d56c087b08  tendril-0.5.1.crate
7572660c8890448ba236b7376f27e389c6a7e1c70195622faced601f855c0ada  web_atoms-0.3.0.crate
b90e7e9f5be8b8e81a292dc5617bcb06661f5b110891499ff793ca55e364e0ca  webrender-0.70.1.crate
11fa15766536df782680147d2ed7a2d2cebd2dc9f0f48e89c56ca39f11259d76  webrender_api-0.70.0.crate
```

## 슬라이드 설계와 줄 번호가 다른 곳 (중요)

`servo-slides/README.md` 와 챕터 지도는 "코드 지점 2233개를 고정 소스에서 확인했다"고 적었지만,
세 저장소는 **릴리스가 아니라 그 뒤의 GitHub main 커밋**에서 확인했다. Servo 가 빌드하는
crates.io 릴리스와 줄 수가 다르다. 이 사이트는 Servo 가 실제로 빌드하는 릴리스를 싣고, 모든 줄
번호를 그 소스에서 다시 찾았다. 슬라이드의 줄 번호를 그대로 이 사이트에 옮기면 아래 파일에서는
틀린다(값은 슬라이드 기준 − 릴리스 기준).

| 저장소 | 슬라이드가 본 커밋 | Servo 가 빌드하는 것 | 다른 파일 |
|---|---|---|---|
| html5ever | main `492f52a02fd07c2321e59ccff90038e26b9c90bc` (2026-11-14, 태그 뒤 7커밋; 워크스페이스 version 은 아직 0.40.1) | 태그 `html5ever-v0.40.1` (`d7232d7`, 2026-09-14) = crates.io 0.40.1 (바이트 동일 15/15 파일) | `tokenizer/mod.rs` +33, `tree_builder/mod.rs` +18, `tree_builder/rules.rs` +11 |
| cssparser | main `2436e4330d8fa0c5208c12c6d2306f5e2a43c71f` (2026-11-16, 태그 뒤 4커밋) | 태그 `v0.38.0` (`d128a90`, 2026-09-07) = crates.io 0.38.0 (바이트 동일 13/13) | `src/parser.rs` −44, `src/rules_and_declarations.rs` −3, `src/tokenizer.rs` −5 |
| ipc-channel | main `f1214051be070ee51fcf4b9550b7015b3b942899` (2026-11-01) | crates.io 0.23.1 = 커밋 `95f280c` (2026-10-19; 태그는 없음) | `src/platform/unix/mod.rs` +8 |

나머지(Servo `a5b6c539`, Stylo `53f67a4d`, taffy 0.15.1, WebRender 0.70.1, mozjs `37f1c8f`)는
슬라이드의 "여는 파일" 표의 줄 수가 모두(213 + 86 + 19 + 65 + 192 파일) 원본과 일치한다.
확인 스크립트: `scripts/reconcile.py` 참고(슬라이드의 줄 수는 `len(text.split("\n"))`, 즉 줄바꿈 수 + 1).

## 버전에 관해 알아 둘 것

- **mozjs**: Servo 의 `Cargo.lock` 은 mozjs **0.27.0** / mozjs_sys **153.7.0-0** 을 고정하지만, 챕터
  지도가 가리킨 소스는 0.27.1 / 153.7.0-1 (`37f1c8f`)이다. 슬라이드 줄 번호와의 일치를 위해 `37f1c8f`
  을 썼다. 0.27.0 크레이트 tarball 의 SpiderMonkey 소스와 차이가 있는지는 **확인하지 않았다.**
- **WebRender**: GitHub main 은 다른 버전이므로 crates.io 의 0.70.1 을 썼다(챕터 지도의 지시대로).
- SpiderMonkey 경로 `js/src/...`, `js/public/...` 는 mozjs 저장소의 `mozjs-sys/mozjs/` 아래다.
- 빌드 산출물(`target/`, 코드 생성 결과)은 `src/` 에 없다. 15장(Stylo 프로퍼티)과 32장(Web IDL
  바인딩)의 생성 코드는 생성기 입력(`properties.mako.rs`, `longhands.toml`, `codegen.py`, `.webidl`)만 싣는다.

## 라이선스 (각 크레이트 `Cargo.toml` 의 `license` 와 첨부된 라이선스 파일에서 읽은 값)

| 소스 | 라이선스 | 근거 |
|---|---|---|
| Servo | MPL-2.0 | `Cargo.toml`, `LICENSE` |
| Stylo (style, selectors) | MPL-2.0 | `style/Cargo.toml`, `selectors/Cargo.toml` (저장소에 라이선스 파일 없음) |
| cssparser | MPL-2.0 | `Cargo.toml`, `LICENSE` |
| WebRender, webrender_api | MPL-2.0 | 각 `Cargo.toml` (tarball 에 라이선스 파일 없음) |
| taffy | MIT | `Cargo.toml` (tarball 에 라이선스 파일 없음) |
| html5ever, markup5ever, web_atoms, tendril, rcdom, ipc-channel | **MIT OR Apache-2.0** | 각 `Cargo.toml`, `LICENSE-MIT` · `LICENSE-APACHE` |
| mozjs / SpiderMonkey | MPL-2.0 | `mozjs/LICENSE`, `mozjs-sys/mozjs/LICENSE` (`Cargo.toml` 에는 `license` 필드 없음) |

슬라이드 설계나 강의 계획에서 html5ever 계열을 MPL-2.0 로 적은 곳이 있다면 위 표가 맞다.
 upstream 이 라이선스 파일을 넣지 않은 크레이트(taffy, WebRender, Stylo 루트)는 `Cargo.toml`
만으로 근거를 남겼다.
