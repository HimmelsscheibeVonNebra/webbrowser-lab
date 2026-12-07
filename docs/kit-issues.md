# 키트 결함과 사이트 쪽 패치 — webbrowser-lab

`lab-kit` 는 고치지 않는다. 결함을 만나면 사이트 안의 복사본을 고치고 여기에 차이를 적는다.

## 이번 실행(2026-12-05, 세 번째 세션)에서 찾은 것

**없다.** `kit-sync.sh` → `gen-pages.mjs`(내용 검사·생성·링크 검사) → `boot-test` → `examples-test` → `pages-test`
가 모두 사이트 쪽 수정 없이 동작했다. 사이트의 `scripts/`·`tests/` 에서 키트 복사본을 손본 파일은 없다
(`repack-initramfs.py`, `prebuild-toy.mjs`, `boot.json` 은 사이트 고유 파일이다).

## 겉들이 본 것 (결함 아님)

- `src-index.json` 이 3 MB 를 넘으면 `gen-src-index.py --max-refs 100` 으로 맞춘다(이 사이트: 15,458 심볼, 2,638 KB).
  레시피에 적힌 대로다.
- `examples-test` 는 `expect` 를 **단계 명령의 최종 출력**에서 찾는다. 단계에 `cut -c`·`sed -n A,Bp` 같은
  자르기가 있으면 기대 문자열이 잘릴 수 있다 — `style_match` 가 그래서 한 번 실패했다(내용 결함이지 키트 결함이 아니다).
  줄 번호 범위보다 패턴(`sed -n '/시작/,/끝/p'`)이 robust 하다.

## 겉들이 본 것 2 — 디자인 (손대지 않았다)

- 구역 제목(h2)에 `text-transform: uppercase` 가 걸려 있어 "소스 분석 — html5ever 토크나이저 읽기"가
  "HTML5EVER" 로 그려진다(`docs/screenshots/02-tokens-analysis.png`). python-lab 디자인의 의도로 보여 사이트 쪽
  CSS 는 고치지 않았다. 제품 이름의 대소문자가 중요하면 사이트 `css/` 를 덮어쓰는 규칙이 필요하다 — 사용자 결정.

## 키트 쪽 변화(2026-12-06)

- `js/vm.js`·`js/lab.js`·`tests/guest.mjs`: 에뮬레이터를 만든 직후 `labVm.afterCreate(vm, emulator)` 를 부른다
  (`machine.modemLines`, MINIX 용. 이 사이트는 쓰지 않는다).
- `scripts/gen-src-index.py`: 예전 색인기는 **서명 줄에 `{` 가 있는 함수 정의를 보지 못했다**. SpiderMonkey(mozjs)는 거의 모든
  함수가 그 모양(`void* Foo() {`)이라 색인에서 빠져 있었다. 고쳐진 색인기로 다시 만들어 심볼 15458 → 16103
  (정의 +723: `mozjs/…/VMFunctions.cpp` 94개, `vm/BytecodeUtil.h` 55개, `jsglue.cpp` 44개 등 / −3: `alignas`).
  C++ 의 기본 인자(`int n = 0`)는 초기화로 보지 않게 했다. `--max-refs 100` 은 그대로다.
- SpiderMonkey 쪽 함수를 분석 항목의 `symbols` 에 쓸 수 있게 되었다.
