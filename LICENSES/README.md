# LICENSES — 사이트가 함께 배포하는 라이선스 원문

실습 페이지는 브라우저 안에서 게스트를 돌리기 위해 아래 구성 요소의 **2진 파일**을 그대로 배포한다.
이 라이선스들은 대부분 원문을 함께 배포할 것을 요구하므로, 키트(`lab-kit`)가 이 디렉터리를 모든 사이트에 복사한다.
사이트마다 실제로 무엇을 넣었는지(버전·출처·만든 방법)는 그 사이트의 README에 적혀 있다.

| 파일 | 구성 요소 | 라이선스 |
|---|---|---|
| `v86-BSD-2-Clause.txt` | v86 — WASM x86 에뮬레이터(`build/v86.wasm`, `build/libv86.*`) | BSD-2-Clause |
| `LGPL-3.0.txt` | SeaBIOS·VGABIOS(`bios/seabios.bin`, `bios/vgabios.bin`), Linux Lab 툴체인의 gmp·mpfr·mpc | LGPL-3.0 |
| `xterm.js-MIT.txt` | xterm.js(`vendor/xterm/`) | MIT |
| `GPL-2.0.txt` + `Linux-COPYING.txt` + `Linux-syscall-note.txt` | Linux 커널(`images/bzImage`). BusyBox 등 다른 GPL-2.0 구성 요소에도 `GPL-2.0.txt`를 쓴다 | GPL-2.0 (커널은 시스템 콜 예외 포함) |
| `musl-MIT.txt` | musl libc | MIT |
| `Rust-MIT.txt` + `Rust-APACHE-2.0.txt` | rustc·cargo·표준 라이브러리 | MIT OR Apache-2.0 |
| `GPL-3.0.txt` + `GCC-exception-3.1.txt` | GCC, binutils, GDB, make | GPL-3.0 (GCC의 런타임 라이브러리에는 예외 적용) |
| `LGPL-2.1.txt` | glibc, strace | LGPL-2.1 이상 |
| `MPL-2.0.txt` | Servo·Stylo·cssparser·WebRender·SpiderMonkey 의 소스(`src/` 의 발췌) — Browser Lab | MPL-2.0 |
| `MINIX-LICENSE.txt` | MINIX 3.3.0 소스(`src/`)와 공식 ISO 로 만든 게스트 이미지(`images/`) — MINIX Lab. 이미지의 NetBSD 계열 사용자 공간은 각 파일 머리말의 라이선스를 따른다 | BSD 형(MINIX LICENSE) |

주의 — strace: upstream의 `COPYING`은 **LGPL-2.1-or-later**를 명시하지만 Alpine 3.24의 APKINDEX는 `BSD-3-Clause`라고 적어 두 가지 표기가 있다. 라이선스는 upstream의 `COPYING`을 따른다.

체크섬은 `SHA256SUMS`에 있다(`sha256sum -c SHA256SUMS`).

## 원문을 가져온 곳

- v86, xterm.js: 사이트에 이미 들어 있는 파일(`build/LICENSE.v86`, `vendor/xterm/LICENSE`)과 같은 내용.
- GPL-2.0·`COPYING`·시스템 콜 노트: Linux 6.12.40 소스 트리의 `LICENSES/preferred/GPL-2.0`, `COPYING`,
  `LICENSES/exceptions/Linux-syscall-note`. 커널의 `COPYING`은 496바이트짜리 안내문이며 전문은 `LICENSES/preferred/`에 있다.
- MPL-2.0: cssparser 소스의 `LICENSE`(Mozilla 의 표준 원문). MINIX LICENSE: MINIX 3.3.0 소스 clone 최상위의 `LICENSE`.
- musl: musl 1.2.6 소스의 `COPYRIGHT`. Rust: rust-src 1.97.1의 `LICENSE-MIT`, `LICENSE-APACHE`.
- LGPL-3.0, GPL-3.0, LGPL-2.1: gnu.org의 원문(파일 이름에 구성 요소를 붙이지 않았다: 같은 원문을 여러 구성 요소가 쓴다)(`https://www.gnu.org/licenses/`). GCC 예외 3.1: SPDX 라이선스 목록의 원문.

## 한계

이 디렉터리는 **원문 모음**이지 구성 요소별 라이선스 판정이 아니다. 사이트 README이 자기 이미지에 들어 있는 구성 요소와
버전을 적고, 여기서 해당 원문을 가리킨다. 원문에 들어 있는 프로그램 이름·연도는 각 구성 요소의 것이 아니라 라이선스 표준 문구다.
