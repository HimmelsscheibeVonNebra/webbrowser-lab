#!/usr/bin/env python3
"""src-index.json — 소스 뷰어(js/codeview.js)와 페이지 생성기(scripts/gen-pages.mjs)가
쓰는 인덱스를 만든다.

    python3 scripts/gen-src-index.py                 # 사이트 루트 기준
    python3 scripts/gen-src-index.py --max-refs 400  # 심볼 하나에 기록할 사용 위치의 최대 개수
    python3 scripts/gen-src-index.py --self-test     # 심볼 인식 회귀 시험 (C·Rust·asm·Python 견본)

입력
  src/                분석 대상 원본 소스 (읽기 전용)
  src.manifest.json   영역별 파일 목록 (lab-kit README §3.6). 경로는 src/ 기준 glob이고
                      하나도 맞지 않는 glob은 오류다.
출력
  src-index.json
    { "count": N,
      "areas": [ { "key", "label": {en, ko}, "files": [ { "path", "lines" } ] } ],
      "files": [ "path", ... ],                 # areas 순서대로, 중복 없음
      "symbols": { name: { "d": [[파일번호, 줄], ...], "r": [[파일번호, 줄], ...] } } }

언어는 확장자로 정한다: .c .h … → C, .s .S .asm → 어셈블리, .rs → Rust, .py → Python.
심볼 인식
  C      함수 정의(반환형이 앞 줄에 있어도 된다; 형이 서명과 '{' 사이에 있는 옛 스타일도 된다),
         #define, struct/enum/union, typedef,
         SYSCALL_DEFINEn(name, …)·__SYSCALL_DEFINEx(n, name, …) → __do_sys_n (compat → __do_compat_sys_n)
         — 주석과 문자열 내용을 지우고 본다.
  asm    레이블, ENTRY/SYM_FUNC_START(…)
  Rust   fn, struct, enum, trait, union, type, mod {…}, const, static, macro_rules!, macro
         (trait 앞의 const / unsafe / auto 수식어는 무시한다: "pub const trait Iterator")
  Python def, class
"""

import argparse
import json
import re
import sys
from collections import defaultdict
from pathlib import Path


def lang_of(path: str) -> str:
    ext = Path(path).suffix
    if ext in (".s", ".S", ".asm"):
        return "asm"
    if ext in (".c", ".h", ".cc", ".cpp", ".cxx", ".hpp", ".hh", ".hxx"):
        return "c"
    if ext == ".rs":
        return "rust"
    if ext == ".py":
        return "python"
    return "plain"


C_KEYWORDS = {
    "if", "else", "for", "while", "switch", "return", "case", "default", "do", "sizeof",
    "goto", "break", "continue", "defined", "__attribute__", "__typeof__", "alignof",
}
C_MACRO = re.compile(r"^\s*#\s*define\s+([A-Za-z_]\w*)")
C_AGG = re.compile(r"^\s*(?:typedef\s+)?(?:struct|enum|union)\s+([A-Za-z_]\w*)\s*(?:\{|$)")
C_TYPEDEF = re.compile(r"^\s*typedef\s+.*?([A-Za-z_]\w*)\s*;\s*$")
# SYSCALL_DEFINEn(name, types…) → __do_sys_name (COMPAT_ → __do_compat_sys_name).
# The name is the first word after "(", followed by "," or — for SYSCALL_DEFINE0 — ")".
# __SYSCALL_DEFINEx(n, name, types…) has the arity first, so the name is the second word.
C_SYSCALL = re.compile(r"^\s*((?:COMPAT_)?SYSCALL_DEFINE\d?)\s*\(\s*(\w+)\s*(?:,|\))")
C_SYSCALL_X = re.compile(r"^\s*(COMPAT_)?__SYSCALL_DEFINEx\s*\(\s*\w+\s*,\s*(\w+)\s*,")
# minix-lab patch (docs/kit-issues.md 3): the old (K&R) definition puts the parameter
# types between the signature and the body --
#     void do_period(m_ptr)
#     message *m_ptr;
#     {
# The lookahead for "{" used to stop at the first line ending in ";", so do_period
# was not a symbol.  Such a declaration line is now accepted (c_knr_decl).
#
# A definition has a return type: before the name on the line ("static int foo(")
# or alone on the line before ("static ssize_t" / "pipe_read(").  Without this a
# column-0 macro call that expands to a function (linux include/linux/sched.h:
# "TASK_PFA_TEST(X, x)") was recorded as a function, because the "{" of the next
# function lay within the lookahead.
C_TYPE_WORDS = {
    "void", "char", "short", "int", "long", "float", "double", "signed", "unsigned", "bool",
    "struct", "union", "enum", "const", "volatile", "static", "extern", "register", "inline",
    "typedef", "auto", "restrict", "_Bool",
}
# 라인 머리에 따로 적는 주석: fs/file.c 의 "do_dup2(…)" 다음 줄 "__releases(&files->file_lock)".
C_ANNOTATIONS = {"__attribute__", "__acquires", "__releases", "__must_hold", "__cond_lock"}

ASM_LABEL = re.compile(r"^\s*([A-Za-z_]\w*)\s*:(?:\s|$)")
ASM_ENTRY = re.compile(r"^\s*(?:SYM_FUNC_START|SYM_CODE_START|SYM_ENTRY|SYM_INNER_LABEL|ENTRY)\s*\(\s*([A-Za-z_]\w*)")

PUB = r"(?:pub(?:\([^)]*\))?\s+)?"
RUST_FN = re.compile(r"^\s*" + PUB + r"(?:const\s+)?(?:async\s+)?(?:unsafe\s+)?(?:extern\s+(?:\"[^\"]*\"\s+)?)?fn\s+([A-Za-z_]\w*)")
# rust-lab patch (docs/kit-issues.md 1): modern Rust writes "pub const trait",
# "pub unsafe trait", "pub auto trait" (core of 1.97.1: Iterator, Clone, Drop,
# FromStr, GlobalAlloc, …) and "pub macro Name(..) {".  Without the modifiers
# those traits were not symbols, and "pub const trait X" was recorded as a
# const named "trait".
RUST_MODIFIERS = r"(?:(?:const|unsafe|auto)\s+)*"
RUST_TYPE = re.compile(r"^\s*" + PUB + RUST_MODIFIERS + r"(?:struct|enum|trait|union)\s+([A-Za-z_]\w*)")
RUST_ALIAS = re.compile(r"^\s*" + PUB + r"type\s+([A-Za-z_]\w*)")
RUST_MOD = re.compile(r"^\s*" + PUB + r"mod\s+([A-Za-z_]\w*)\s*\{")
RUST_CONST = re.compile(r"^\s*" + PUB + r"(?:static|const)\s+(?:mut\s+)?([A-Za-z_]\w*)")
RUST_MACRO = re.compile(r"^\s*" + PUB + r"(?:macro_rules!\s*|macro\s+)([A-Za-z_]\w*)")

PY_DEF = re.compile(r"^\s*(?:async\s+)?def\s+([A-Za-z_]\w*)")
PY_CLASS = re.compile(r"^\s*class\s+([A-Za-z_]\w*)")

IDENT = re.compile(r"[A-Za-z_]\w*")


def c_code(line: str, in_comment: bool):
    """C 한 줄에서 주석과 문자열 내용을 지운 코드 부분과, 다음 줄이 블록 주석 안에서 시작하는지.
    문자열·문자 리터럴은 따옴표만 남긴다(줄이 비지 않게)."""
    out = []
    i, n = 0, len(line)
    while i < n:
        if in_comment:
            j = line.find("*/", i)
            if j < 0:
                break
            in_comment = False
            i = j + 2
            continue
        if line.startswith("/*", i):
            in_comment = True
            i += 2
            continue
        if line.startswith("//", i):
            break
        ch = line[i]
        if ch in "\"'":
            j = i + 1
            while j < n:
                if line[j] == "\\":
                    j += 2
                elif line[j] != ch:
                    j += 1
                else:
                    break
            out.append(ch * 2)
            i = j + 1
            continue
        out.append(ch)
        i += 1
    return "".join(out), in_comment


def c_type_line(code: str) -> bool:
    """반환형만 있는 줄인가 — 'static ssize_t', 'asmlinkage long', 'static __printf(6, 0) struct device *'.
    서명이 아니면서(c_signature 가 None) 괄호 친 묶음을 지우면 식별자·'*'·빈칸만 남는 줄.
    서명('int foo(struct a *p)')이나 매크로 호출('TASK_PFA_TEST(X, x)')은 묶음이 줄의 끝이라 서명이 된다."""
    if c_signature(code) is not None:
        return False
    rest = code.strip()
    while True:  # 안쪽 묶음부터 지운다. 닫히지 않은 '(' 는 남는다 → 형 줄이 아니다.
        t = re.sub(r"\([^()]*\)", " ", rest)
        if t == rest:
            break
        rest = t
    return re.fullmatch(r"[A-Za-z_][\w \*]*", rest) is not None \
        and not any(w in C_KEYWORDS for w in IDENT.findall(rest))


def c_annotations(rest: str) -> bool:
    """서명의 ')' 뒤에 어노테이션만 있는가 — '', ' __attribute__((noreturn))', ' __init', ' { … '(한 줄짜리
    몸통).  형이 이어지면(' struct device *', ' void foo(int x)') 거짓이다."""
    rest = rest.split("{", 1)[0]
    while True:  # 안쪽 묶음부터 지운다(__attribute__((…)))
        t = re.sub(r"\([^()]*\)", " ", rest)
        if t == rest:
            break
        rest = t
    return all(t.isspace() or (t.isidentifier() and t not in C_TYPE_WORDS) for t in re.findall(r"\w+|\s+|\W", rest))


C_CALL = re.compile(r"([A-Za-z_]\w*)\s*\(")


def c_top_level(code: str, depth: int):
    """괄호 깊이 depth 에서 줄을 지나며 (새 깊이, 괄호 밖의 '{' 위치, 괄호 밖의 '=' 위치) 를 돌려준다.
    없는 위치는 -1.  괄호 밖의 '=' 는 초기화다('DEFINE_PER_CPU(T, x) = {'); 괄호 안의 '=' 는
    C++ 의 기본 인자다('int n = 0')."""
    brace = eq = -1
    for k, ch in enumerate(code):
        if ch == "(":
            depth += 1
        elif ch == ")":
            depth -= 1
        elif depth == 0:
            if ch == "{" and brace < 0:
                brace = k
            elif ch == "=" and eq < 0:
                eq = k
    return depth, brace, eq


def c_signature(code: str):
    """서명 줄에서 함수 이름과 그 위치 — ('foo', 위치), 없으면 None.
    괄호 밖에서 '(' 앞에 오는 식별자 가운데 ')' 뒤에 어노테이션만 따르는 첫 번째 것:
    'static inline __printf(1, 2) void foo(int x) __attribute__((cold))' → foo.
    반환형만 적힌 줄('static __printf(6, 0) struct device *')과 초기화('DEFINE_PER_CPU(T, x) = {')는 None."""
    for m in C_CALL.finditer(code):
        head = code[:m.start()]
        if head.count("(") != head.count(")"):
            continue  # 괄호 안이다(매개변수 목록의 함수 포인터 등)
        if head.strip() and not c_type_line(head):
            continue
        i, depth = m.end(), 1
        while i < len(code) and depth:
            depth += (code[i] == "(") - (code[i] == ")")
            i += 1
        if c_annotations(code[i:]):
            return m.group(1), m.start()
    return None


def c_knr_decl(code: str) -> bool:
    """옛 스타일(K&R) 매개변수 선언행인가 — 'message *m_ptr;', 'register struct proc *rc;',
    'unsigned long a, b;', 'char *argv[];'.  식별자·'*'·'[…]'·',' 로만 이루어지고 ';' 로 끝나야 한다."""
    body = code.strip()
    if not body.endswith(";"):
        return False
    parts = [p.strip() for p in body[:-1].split(",")]
    if len(IDENT.findall(parts[0])) < 2:  # 형 이름 + 변수 이름
        return False
    return all(re.fullmatch(r"[\w \t\*\[\]]+", p) and IDENT.search(p) for p in parts)


def definitions(path: str, text: str):
    """(name, line) for every symbol defined in the file."""
    lang = lang_of(path)
    lines = text.split("\n")
    out = []
    directive = False  # C: 이 줄이 전처리기 지시행(#… 과 '\' 로 잇는 몸통)인가
    in_comment = False  # C: 이 줄이 블록 주석 /* … */ 안에서 시작하는가
    prev = ""  # C: 그 전의 마지막 코드 줄(빈 줄·주석·전처리기 지시행은 건너뛴다)
    for i, line in enumerate(lines):
        if lang == "c":
            code, in_comment = c_code(line, in_comment)
            in_directive = directive
            if line.lstrip().startswith("#"):
                in_directive = directive = True
            if directive and not line.rstrip().endswith("\\"):
                directive = False
            # 반환형은 바로 앞의 마지막 코드 줄에 있을 수 있다(매크로·형 줄이 그 앞에 올 수 있다).
            before = prev
            if code.strip() and not in_directive:
                prev = code
            if not in_directive:
                m = C_SYSCALL.match(line) or C_SYSCALL_X.match(line)
                if m:
                    prefix = "__do_compat_sys_" if m.group(1) and m.group(1).startswith("COMPAT_") else "__do_sys_"
                    out.append((prefix + m.group(2), i + 1))
                    continue
            m = C_MACRO.match(code)
            if m:
                out.append((m.group(1), i + 1))
                continue
            m = C_AGG.match(code) or C_TYPEDEF.match(code)
            if m:
                out.append((m.group(1), i + 1))
                continue
            # 선언은 열 0 에서 시작한다. 들여쓰기된 줄은 함수 안이다.
            sig = None if in_directive or code[:1].isspace() else c_signature(code)
            if sig and sig[0] not in C_KEYWORDS and sig[0] not in C_TYPE_WORDS \
                    and not code.rstrip().endswith(";"):
                typed = bool(code[:sig[1]].strip()) or c_type_line(before)
                # 함수 정의: 서명 줄(한 줄짜리 정의 'static inline void f(void) { }') 또는 그 뒤
                # 최대 12줄 안에 '{' 가 나온다.  그 앞의 줄은 ';' 로 끝나지 않는다(서명이 여러 줄에
                # 걸친 것, 그 줄의 어노테이션) — 예외는 옛 스타일의 매개변수 선언행(c_knr_decl) —
                # '=' 도 없다('static DEFINE_PER_CPU(T, x) = {' 는 초기화).  주석 안의 코드는 code 가 비어 있다.
                depth, brace, eq = c_top_level(code, 0)
                defined = brace >= 0 and (eq < 0 or eq > brace)
                comment = in_comment
                for l in lines[i + 1:i + 13] if not defined else []:
                    c, comment = c_code(l, comment)
                    depth, brace, eq = c_top_level(c, depth)
                    if eq >= 0:
                        break
                    if brace >= 0:
                        defined = True
                        break
                    if c.rstrip().endswith(";") and not c_knr_decl(c):
                        break
                    # 줄 머리(들여쓰기 없이)에서 다음 선언이 시작됐다 — 서명이 아니었다.
                    # 예외는 서명 다음 줄에 따로 적는 sparse 주석이다.
                    sig2 = c_signature(c) if not c[:1].isspace() else None
                    if sig2 and sig2[0] not in C_ANNOTATIONS:
                        break
                if typed and defined:
                    out.append((sig[0], i + 1))
        elif lang == "asm":
            m = ASM_ENTRY.match(line) or ASM_LABEL.match(line)
            if m and m.group(1) not in C_KEYWORDS:
                out.append((m.group(1), i + 1))
        elif lang == "rust":
            for rx in (RUST_FN, RUST_TYPE, RUST_ALIAS, RUST_MOD, RUST_CONST, RUST_MACRO):
                m = rx.match(line)
                if m:
                    out.append((m.group(1), i + 1))
                    break
        elif lang == "python":
            m = PY_DEF.match(line) or PY_CLASS.match(line)
            if m:
                out.append((m.group(1), i + 1))
    return out


def self_test() -> int:
    """gen-src-index.py --self-test — 심볼 인식 회귀 시험 (키트·사이트 어디서나 실행)."""
    c = "\n".join([
        "SYSCALL_DEFINE3(open, const char __user *, filename, int, flags, umode_t, mode)",
        "{",
        "SYSCALL_DEFINE0(fork)",
        "{",
        "COMPAT_SYSCALL_DEFINE2(stat, const char __user *, filename, struct compat_stat __user *, statbuf)",
        "{",
        "__SYSCALL_DEFINEx(5, clone, unsigned long, clone_flags)",
        "{",
        "#define __SYSCALL_DEFINEx(x, name, ...) \\",
        "\tasmlinkage long sys##name(__MAP(x,__SC_DECL,__VA_ARGS__)); \\",
        "\tstatic inline long not_a_function_in_a_macro(struct file *f) \\",
        "\t{ return 0; }",
        "",
        "static ssize_t",
        "pipe_read(struct kiocb *iocb, struct iov_iter *to)",
        "{",
        "int declared_only(int a);",
        "void real_fn(void)",
        "{",
        "#define MAX(a, b) ((a) > (b) ? (a) : (b))",
        "typedef struct { int a; } foo_t;",
        "struct point { int x; int y; };",
        "enum mode { A, B };",
        "union u { int i; float f; };",
        "unsigned long sys_open(const char __user * filename, int flags)",
        "{",
        "EXPORT_SYMBOL(real_fn);",
        "static struct file *alloc_file(const struct path *path, int flags)",
        "{",
        "",
        "void do_period(m_ptr)",
        "message *m_ptr;",
        "{",
        "int get_priv(rc, priv_id)",
        "register struct proc *rc;",
        "int priv_id;  /* privilege id */",
        "{",
        "void with_comment(void)  /* explains",
        "   the function */",
        "{",
        "/* commented out",
        "void old_fn(void)",
        "{",
        "}",
        "*/",
        "int only_declared(void); /* comment */",
        "int global_var;",
        "void after_it(void)",
        "{",
        "",
        "static inline void one_line(void) { }",
        "static int",
        "second_line(void) { }",
        "TASK_PFA_TEST(SPEC_SSB_NOEXEC, spec_ssb_noexec)",
        "TASK_PFA_SET(SPEC_SSB_NOEXEC, spec_ssb_noexec)",
        "",
        "static inline void",
        "after_macros(unsigned long a, unsigned long b)",
        "{",
        "int (*returns_fn(void))(int)",
        "{",
        "static void",
        "with_acquires(void)",
        "\t__acquires(&lock)",
        "{",
        "/* static inline void hidden(void) { } */",
        "EXPORT_SYMBOL_GPL(after_macros); /* GPL-only?  This?  Really? */",
        "core_initcall(sock_init); /* early initcall */",
        "",
        "static __printf(6, 0) struct device *",
        "device_create_groups_vargs(const struct class *class, void *drvdata)",
        "{",
        "static DEFINE_PER_CPU(struct sock_bh_locked, ipv4_tcp_sk) = {",
        "\t.bh_lock = 0,",
        "};",
        "static DEFINE_PER_CPU(",
        "\t\tstruct foo, bar) = {",
        "};",
        "enum skb_drop_reason",
        "prefix_less(struct sock *sk, int family)",
        "{",
        "int fn(",
        "other(void)",
        "{",
        "static int multi_line(int a,",
        "int b)",
        "{",
        "static struct file *file_open_root_mnt(struct vfsmount *mnt)",
        "{",
        "\treturn file_open_root(&(struct path){.mnt = mnt, .dentry = mnt->mnt_root},",
        "\t\t\t      name, flags, mode);",
        "}",
        "\t\tint indented_call(void)",
        "\t\t{",
        "\treturn returns_fn(1) { };",
        "static bool with_default(JSContext* cx, int n = 0, gc::Kind k = gc::Kind::A) {",
        "static bool default_next_line(NativeObject* obj,",
        "\t\t\t\t   jsbytecode* pc = nullptr) {",
        "static inline bool spacetab(char c) { return c == ' ' || c == '\\t'; }",
    ])
    rust = "\n".join([
        "pub const trait Iterator { fn next(&mut self) -> Option<Self::Item>; }",
        "pub unsafe auto trait Send {}",
        "pub(crate) unsafe trait GlobalAlloc { }",
        "pub macro derive($item:item) { }",
        "pub struct Vec<T> { }",
        "pub const SIZE: usize = 3;",
        "const trait_like: u8 = 1;",
        "macro_rules! vec { () => {} }",
        "trait Plain { }",
        "pub const fn new() -> Self { }",
        "pub async unsafe extern \"C\" fn raw();",
        "pub type Alias<T> = std::result::Result<T, E>;",
        "pub mod inner { }",
        "pub static NAME: &str = \"x\";",
        "impl Display for Foo { }",
        "    fn method(&self) { }",
    ])
    asm = "\n".join(["startup_32:", "ENTRY(sys_call_table)", "SYM_FUNC_START(copy_user)", "\tmovl $1, %eax"])
    py = "\n".join(["def main():", "class Foo:", "async def go():", "    def inner():"])
    cases = [
        ("c", definitions("x.c", c), [
            ("__do_sys_open", 1), ("__do_sys_fork", 3), ("__do_compat_sys_stat", 5), ("__do_sys_clone", 7),
            ("__SYSCALL_DEFINEx", 9), ("pipe_read", 15), ("real_fn", 18), ("MAX", 20), ("foo_t", 21),
            ("point", 22), ("mode", 23), ("u", 24), ("sys_open", 25), ("alloc_file", 28),
            ("do_period", 31), ("get_priv", 34), ("with_comment", 38), ("after_it", 48),
            ("one_line", 51), ("second_line", 53), ("after_macros", 58), ("with_acquires", 63),
            ("device_create_groups_vargs", 71),
            ("skb_drop_reason", 79),  # C_AGG 는 줄 끝에서 끝나는 'enum X' 를 enum 정의의 시작으로 본다
            ("prefix_less", 80), ("multi_line", 85), ("file_open_root_mnt", 88),
            ("with_default", 96), ("default_next_line", 97), ("spacetab", 99),
        ]),
        ("rust", definitions("x.rs", rust), [
            ("Iterator", 1), ("Send", 2), ("GlobalAlloc", 3), ("derive", 4), ("Vec", 5), ("SIZE", 6),
            ("trait_like", 7), ("vec", 8), ("Plain", 9), ("new", 10), ("raw", 11), ("Alias", 12),
            ("inner", 13), ("NAME", 14), ("method", 16),
        ]),
        ("asm", definitions("x.S", asm), [("startup_32", 1), ("sys_call_table", 2), ("copy_user", 3)]),
        ("python", definitions("x.py", py), [("main", 1), ("Foo", 2), ("go", 3), ("inner", 4)]),
    ]
    ok = True
    for lang, got, want in cases:
        if got != want:
            ok = False
            print(f"FAIL {lang}: got {got}\n     want {want}")
    print("gen-src-index self-test: ok" if ok else "gen-src-index self-test: FAILED")
    return 0 if ok else 1


def expand(manifest_dir: Path, patterns):
    files = []
    seen = set()
    missing = []
    for pat in patterns:
        matched = sorted(p for p in manifest_dir.glob(pat) if p.is_file())
        # Path.glob("*") does not cross "/", "**" does — both are what the manifest means
        if not matched:
            missing.append(pat)
        for p in matched:
            rel = p.relative_to(manifest_dir).as_posix()
            if rel not in seen:
                seen.add(rel)
                files.append(rel)
    return files, missing


def main():
    if "--self-test" in sys.argv[1:]:
        sys.exit(self_test())
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument("--root", default=str(Path(__file__).resolve().parents[1]), help="사이트 루트 (기본: scripts/ 의 상위)")
    ap.add_argument("--src", default=None, help="원본 디렉터리 (기본: <root>/src)")
    ap.add_argument("--manifest", default=None, help="파일 목록 (기본: <root>/src.manifest.json)")
    ap.add_argument("--out", default=None, help="출력 (기본: <root>/src-index.json)")
    ap.add_argument("--max-refs", type=int, default=400, help="심볼 하나에 기록할 사용 위치 수 (기본 400)")
    args = ap.parse_args()

    root = Path(args.root).resolve()
    src = Path(args.src) if args.src else root / "src"
    manifest_path = Path(args.manifest) if args.manifest else root / "src.manifest.json"
    out_path = Path(args.out) if args.out else root / "src-index.json"
    if not src.is_dir():
        sys.exit(f"gen-src-index: no source directory {src}")
    if not manifest_path.is_file():
        sys.exit(f"gen-src-index: no {manifest_path} (see lab-kit README §3.6)")
    manifest = json.loads(manifest_path.read_text(encoding="utf-8"))
    areas_def = manifest.get("areas")
    if not isinstance(areas_def, list) or not areas_def:
        sys.exit("gen-src-index: src.manifest.json has no \"areas\"")

    files, errors = [], []
    areas = []
    for n, area in enumerate(areas_def):
        key = area.get("key") or f"area{n}"
        label = area.get("label") if isinstance(area.get("label"), dict) else {"ko": str(area.get("label", key))}
        rel_files, missing = expand(src, area.get("files", []))
        errors += [f"area \"{key}\": pattern matches nothing: {pat}" for pat in missing]
        entries = []
        for rel in rel_files:
            if rel not in files:
                files.append(rel)
            entries.append(rel)
        if entries:
            areas.append({"key": key, "label": label, "files": entries})
    if errors:
        sys.exit("gen-src-index:\n  " + "\n  ".join(errors))

    index_of = {p: i for i, p in enumerate(files)}
    texts = {}
    lines_count = {}
    for rel in files:
        text = (src / rel).read_text(errors="replace")
        texts[rel] = text
        lines_count[rel] = len(text.split("\n")) - (1 if text.endswith("\n") else 0)

    defs = defaultdict(list)
    for rel in files:
        for name, line in definitions(rel, texts[rel]):
            defs[name].append([index_of[rel], line])
    names = set(defs)
    def_lines = {name: {(f, l) for f, l in defs[name]} for name in names}

    refs = defaultdict(list)
    max_refs = max(1, args.max_refs)
    for rel in files:
        asm = lang_of(rel) == "asm"
        fidx = index_of[rel]
        for lineno, line in enumerate(texts[rel].split("\n"), 1):
            for m in IDENT.finditer(line):
                n = m.group(0)
                # a.out 관례: 어셈블리가 C 심볼을 _접두로 부른다 (call _do_timer)
                if n not in names:
                    if asm and n.startswith("_") and n.lstrip("_") in names:
                        n = n.lstrip("_")
                    elif asm and "_" + n in names:
                        n = "_" + n
                    else:
                        continue
                lst = refs[n]
                if len(lst) < max_refs and (fidx, lineno) not in def_lines[n]:
                    lst.append([fidx, lineno])

    symbols = {}
    for name in sorted(names):
        symbols[name] = {"d": defs[name], "r": refs.get(name, [])}

    out = {
        "count": len(files),
        "areas": [
            {"key": a["key"], "label": a["label"], "files": [{"path": p, "lines": lines_count[p]} for p in a["files"]]}
            for a in areas
        ],
        "files": files,
        "symbols": symbols,
    }
    out_path.write_text(json.dumps(out, ensure_ascii=False, separators=(",", ":")) + "\n", encoding="utf-8")
    total_lines = sum(lines_count.values())
    print(f"{out_path.name}: {len(files)} files, {len(areas)} areas, {total_lines} lines, "
          f"{len(symbols)} symbols, {out_path.stat().st_size // 1024} KB")


if __name__ == "__main__":
    main()
