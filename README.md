# Browser Lab — 브라우저 안에서 작은 브라우저를 만들며 읽는 Servo

정적 강의 사이트다. [python-lab](https://himmelsscheibevonnebra.github.io/python-lab)의 디자인을 그대로 따르고,
각 장 페이지에서 **v86(WASM x86) 가상 머신 속의 작은 Linux** 가 뜬다. 그 안에서 Rust 로 장난감 브라우저
(`course/toybrowser`)를 한 단계씩 돌려 보고 — 토큰화 → 트리 빌딩 → CSS 파싱 → 셀렉터 매칭 → 스타일 → 레이아웃 →
페인트 — 그 아래에서 **Servo 와 그것이 가져오는 부품의 실제 소스**(html5ever, cssparser, Stylo)를 줄 번호와 함께 읽는다.

Servo 자체는 가상 머신 안에서 돌지 않는다(가상 머신이 감당할 크기가 아니다). 손님은 장난감 브라우저를 돌리고, 분석은 Servo 의 소스를 읽는다.

공개 주소: <https://himmelsscheibevonnebra.github.io/webbrowser-lab/>

## 로컬에서 열기

`file://` 로는 열 수 없다(WASM·이미지를 못 읽는다). 꼭 웹 서버로 연다.

```sh
python3 scripts/serve.py 8135        # Cache-Control: no-store + HTTP Range
# 브라우저에서 http://127.0.0.1:8135/
```

장 페이지를 열면 부팅이 시작된다(머리 없는 시험에서 5.6–12초). 상태가 **준비됨**이 되면 ▶ 단추를 눌러 예제의
명령을 보낸다. 터미널에 직접 쳐도 된다(편집기는 `nano`). 에뮬레이터는 탭이 화면을 그리는 동안만 돈다.

## 장 (4장 · 예제 11개 · 소스 분석 20항목)

| 장 | 장난감 브라우저 | 읽는 원본 | 슬라이드 챕터 |
|---|---|---|---|
| [토큰화](tokens/index.html) | `html/tokenizer.rs` | html5ever `tokenizer/{states,interface,mod}.rs` | 11장, 10장 |
| [트리 빌딩](tree/index.html) | `html/tree_builder.rs`, `html/charref.rs`, `dom.rs` | html5ever `tree_builder/`, markup5ever `TreeSink`, Servo `servoparser` | 12장, 10장, 8장 |
| [CSS 파싱](css/index.html) | `css/{tokenizer,stylesheet}.rs` | cssparser `tokenizer.rs`, `parser.rs`, `rules_and_declarations.rs`, Stylo `rule_parser.rs` | 14장 |
| [셀렉터와 스타일](style/index.html) | `style/{matching,cascade,selector}.rs`, `layout/`, `paint/` | Stylo `selectors/{matching,parser}.rs`, `stylist.rs`, `properties/cascade.rs` | 16장, 17장 (15·19·20장 맛보기) |

**아직 없는 장**(슬라이드 1–5·7·9·13·15·18–37장): Servo 뼈대(1–4), 스크립트 스레드와 이벤트 루프(5), 내비게이션(6),
Fetch(7), 이벤트 디스패치(9), Stylo 접합부(13), 프로퍼티 시스템(15), 병렬 순회·무효화(18), 레이아웃 심화(19–25),
WebRender(26–30), SpiderMonkey(31–37). 장난감의 `event/`, `arch/` 모듈도 비어 있다.

## 구성

```
site.json                사이트 설정·가상 머신·테마
chapters.json            목차
examples-meta/<class>.json   예제: 보일 소스, ▶ 단계, 기대 출력
class-notes/<class>.html     강의 내용 (허용 태그만)
analysis/<class>.json        소스 분석: 파일·줄 범위·해설 (생성기가 실제 줄과 대조한다)
course/pages/            게스트 ~/pages: 예제 HTML·CSS
course/toybrowser/       게스트 ~/toybrowser: 장난감 브라우저 (크레이트 하나, 외부 의존성 없음, 5,395줄)
course/toybrowser/target/  게스트 안에서 만든 빌드 결과 — initramfs 에 미리 넣는다 (아래 "이미지 다시 만들기")
rootfs/overlay/          게스트의 시스템 파일 (init, inittab, 프로필, ~/.cargo/config.toml)
rootfs/toolchain-links.tsv  initramfs 가 툴체인으로 걸 링크의 목록 (rust-lab 의 것)
images/                  게스트 이미지
src/                     분석 대상 원본 소스 (고치지 않은 원본, 636 파일)
src.manifest.json        src/ 의 영역별 파일 목록
scripts/ tests/ docs/    생성·빌드 스크립트, 시험, 기록
index.html <장>/index.html   생성물
```

데이터 형식은 `lab-kit/README.md`(키트 계약)가 기준이다.

## 게스트 환경

| 항목 | 값 |
|---|---|
| 커널 | Linux 6.12 (i686, `images/bzImage`) |
| 루트 파일 시스템 | Alpine 기반(initramfs): musl, BusyBox, `nano` |
| Rust | rustc 1.97.1 · cargo 1.97.1 (i686), gcc 15 을 링커로 |
| 메모리 | 512 MB, 1 코어, 직렬 콘솔(xterm.js) |
| 툴체인 전달 | 9p(`images/9p/`): 처음 `cargo` 를 쓸 때 브라우저가 조각을 내려받는다 |
| 시작 디렉터리 | `/home/student/toybrowser` |
| 컴파일 시간 | 소스를 안 고치면 `cargo run` 1–2초(빌드 결과를 미리 넣었다). 고치면 진짜로 다시 컴파일: **에뮬레이터 안에서 4~5분** (게스트 안 `cargo build` 259.5초, 2026-12-05 측정) |

가상 머신 안에 네트워크가 없다. 상태는 브라우저 메모리에만 있고 새로고침하면 초기화된다.

## 내용 고치기

```sh
# 예제·강의 내용·분석을 고친 뒤
node scripts/gen-pages.mjs            # 틀린 줄 범위·심볼·링크이면 아무것도 쓰지 않고 이유를 전부 출력
# 예제 코드(course/)나 rootfs/overlay/ 를 고친 뒤
python3 scripts/repack-initramfs.py   # images/rootfs.cpio.gz 다시 만들기
```

`analysis/` 의 `lines` 는 `src/` 기준 실제 줄 번호다. 슬라이드의 줄 번호는 html5ever·cssparser·ipc-channel에 대해
이 소스와 다르다(`docs/sources.md`).

## 이미지 다시 만들기

`images/base.cpio.gz`, `images/bzImage`, `images/9p/`, `rootfs/toolchain-links.tsv`, `rootfs/generated/` 는 rust-lab 의 것을 그대로 복사했다
(디렉터리 이름만 바꿨다). 툴체인으로 가는 링크는 심볼릭 링크가 아니라 `rootfs/toolchain-links.tsv` 의 목록이고 이미지에 들어갈 때
만들어진다. 저장소에 밖을 가리키는 심볼릭 링크를 두면 GitHub Pages 빌드가 깨진다. 툴체인을 갈아 끼우는 일은 이 사이트의 범위가 아니다.

`course/toybrowser/target/` 을 갱신하려면(장난감 브라우저 소스를 고친 뒤):

```sh
python3 scripts/repack-initramfs.py                      # 1) 소스만 든 이미지
node scripts/prebuild-toy.mjs --export course/toybrowser/target --test-fresh   # 2) 게스트 안에서 빌드 (~5분)
python3 scripts/repack-initramfs.py                      # 3) 소스 + 빌드 결과 든 이미지
```

2) 는 페이지와 같은 머신을 Node 의 v86 으로 띄워 빌드하고, 결과를 9p 공유로 내보낸다. `--test-fresh` 는
이미지와 같은 수정 시각으로 맞춘 뒤 `cargo build` 가 1초 안에 끝나는지 확인한다.

**주의**: 이미지 안의 모든 파일은 같은 수정 시각을 갖는다. 그래서 소스를 고친 뒤 2) 를 건너뛰면 cargo 는
옛날 실행 파일을 그대로 쓴다(fresh 로 본다). 2) 는 `target/.source-sha256` 에 빌드에 쓴 소스의 지문을 남기고,
`repack-initramfs.py` 는 지문이 지금 소스와 다르면 이미지를 만들지 않고 멈춘다(`scripts/toy-source-digest.mjs`).

## 시험

```sh
node tests/boot-test.mjs        # 부팅 + tests/boot.json 의 13가지 검사 (rustc, cargo, 예제 실행, 셀렉터 결합자)
node tests/examples-test.mjs    # 모든 예제의 ▶ 단계를 게스트 안에서 실제로 실행
node tests/pages-test.mjs       # 생성된 페이지의 링크·발췌·심볼 검사
```

## 크기

| 것 | 크기 |
|---|---|
| `images/9p/` (rustc·cargo·gcc) | 162 MB |
| `src/` | 28 MB |
| `course/toybrowser/target/` | 3.4 MB |
| `images/rootfs.cpio.gz` | 7.0 MB |
| `images/base.cpio.gz` | 5.1 MB |
| `images/bzImage` | 4.1 MB |
| `src-index.json` | 2.6 MB |
| 사이트 전체 | 약 215 MB (GitHub Pages 한도 1 GB 이내, 100 MB 넘는 파일 없음) |

브라우저가 장 페이지에서 받는 것(2026-12-05, 실제 브라우저의 Resource Timing 으로 측정, `tree` 장): 준비됨까지
v86 1.9 MB + 커널 3.9 MB + initramfs 6.7 MB + `src-index.json` 2.6 MB + 9p 툴체인 64.9 MB(18 요청) ≈ 80 MB,
첫 `cargo run` 뒤 9p 합계 84.3 MB(58 요청).

## 라이선스

| 것 | 라이선스 | 근거 |
|---|---|---|
| v86 | BSD-2-Clause | `build/LICENSE.v86` |
| xterm.js | MIT | `vendor/xterm/LICENSE` |
| SeaBIOS | LGPL-3.0 | 키트에서 복사한 `bios/` |
| Servo | MPL-2.0 | `src/servo/` 의 LICENSE |
| Stylo (style, selectors) | MPL-2.0 | 각 `Cargo.toml` |
| cssparser | MPL-2.0 | `src/cssparser/LICENSE` |
| WebRender, webrender_api | MPL-2.0 | 각 `Cargo.toml` |
| SpiderMonkey (mozjs) | MPL-2.0 | `LICENSE` |
| taffy | MIT | `Cargo.toml` |
| html5ever, markup5ever, web_atoms, tendril, rcdom, ipc-channel | **MIT OR Apache-2.0** | 각 `LICENSE-MIT` · `LICENSE-APACHE` |

html5ever 계열은 MPL-2.0 이 **아니다** — 라이선스 파일은 `MIT OR Apache-2.0` 이라고 적고 있다.
MPL-2.0 원문은 `LICENSES/MPL-2.0.txt`, MIT·Apache-2.0 원문은 `LICENSES/Rust-MIT.txt`·`LICENSES/Rust-APACHE-2.0.txt` 에 있다(표준 문구).
정확한 버전·커밋·sha256 은 `docs/sources.md` 에 있다.

게스트 이미지에 들어가는 2진 파일의 라이선스 원문은 `LICENSES/`에 모여 있다(색인 `LICENSES/README.md`): Linux 커널 `GPL-2.0.txt`·`Linux-COPYING.txt`·`Linux-syscall-note.txt`,
musl `musl-MIT.txt`, BusyBox `GPL-2.0.txt`, rustc·cargo·표준 라이브러리 `Rust-MIT.txt`·`Rust-APACHE-2.0.txt`, GCC(링커) `GPL-3.0.txt`·`GCC-exception-3.1.txt`, SeaBIOS `LGPL-3.0.txt`.

## 기록

`docs/WORKLOG.md`(작업 일지), `docs/sources.md`(출처와 라이선스), `docs/kit-issues.md`(키트 결함과 사이트 쪽 패치).

## 검증 범위

한 것(2026-12-05):

- **머리 없는 부팅 시험**(Node v86, 페이지와 같은 머신·이미지): `boot-test` 11/11, 부팅 9.6초 ·
  `examples-test` 4장 예제 11개 모두 통과(두 번째 전체 실행) · `pages-test` 통과(링크·예제 id·심볼·발췌).
- **실제 브라우저**(ZCode 내장 브라우저, 탭 하나, 1280×900): 허브와 `tokens`·`tree` 장 페이지가 뜨고 상태가
  준비됨이 되었다. ▶ 단추로 `tokens` 장의 첫 예제와 `tree` 장의 첫 예제를 실행해 터미널에서 기대한 출력을 보았다.
  소스 분석 구조의 발췌가 원본 줄 번호(`states.rs` 49–60)와 함께 그려지고 파일·심볼 링크가 있었다.
  화면: `docs/screenshots/01-tokens-vm.png`, `02-tokens-analysis.png`, `03-hub.png`.
- 장난감 브라우저의 출력이 호스트(rustc 1.97.1)와 게스트에서 같은지 `tests/boot.json`·`examples-test` 의 기대 문자열로 확인.

한 것(2026-12-08~09, 배포 뒤):

- 이미지를 다시 만든 뒤(툴체인 링크를 목록 파일로 옮김, 장난감 브라우저의 셀렉터 결함을 고침): `boot-test` 13/13
  (결합자가 든 셀렉터가 올바른 요소에 맞는지 보는 검사 두 개를 더했다), `examples-test` 11/11.
- 공개 주소의 `tokens` 장을 헤드리스 Chrome 에서 열어 가상 머신이 10.6초에 준비됨이 되고 ▶ 단추가 터미널에 명령을 넣는지 확인.

하지 않은 것:

- `css`·`style` 장은 실제 브라우저에서 열어 보지 않았다(머리 없는 시험만). 소스 뷰어의 심볼 클릭(교차 참조 목록),
  "살아 있는 소스"(터미널에서 고치면 페이지의 소스가 바뀜), 파일 올리기/받기, 어두운/밝은 테마 전환도 손으로 보지 않았다.
- 브라우저 콘솔의 오류 유무는 확인하지 않았다.
- 장난감 브라우저는 HTML·CSS 스펙의 아주 작은 부분만 구현한다. 실제 브라우저의 결과와 비교하는 시험(html5lib 테스트)은 없다.
- 인라인·float·flex·table 레이아웃, 스크립트, 네트워크는 없다.
- 툴체인 이미지(`images/9p/` 등)를 갈아 만드는 절차는 검증하지 않았다(rust-lab 의 것을 그대로 썼다).
- 모바일·Safari·Firefox 에서 열어 보지 않았다.
