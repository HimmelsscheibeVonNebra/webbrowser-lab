#!/usr/bin/env python3
"""Curate $SITE/src/ from the pinned upstream sources and write src.manifest.json.

    python3 -I scripts/curate-src.py <cited.json> <scratch-dir> <site-dir>

<cited.json> is the list of files the slide designs cite (scripts/parse_slides.py in
the build scratch).  Every cited file is copied byte-for-byte from the RELEASE Servo's
Cargo.lock builds (docs/sources.md); nothing is edited.  Slides that were filled
against a later GitHub main commit (html5ever, cssparser, ipc-channel) therefore get
line numbers that this site re-derives (docs/errata.md).

The script also adds each repository's licence file(s), Servo's Cargo.lock and a few
files the analysis needs although no slide cites them (EXTRA).  It then writes
src.manifest.json with explicit per-area file lists, so re-running is reproducible.
"""
import collections, fnmatch, hashlib, json, os, shutil, sys

cited_path, SCRATCH, SITE = sys.argv[1], sys.argv[2].rstrip("/"), sys.argv[3].rstrip("/")
SRC = os.path.join(SITE, "src")

VERS = {"html5ever": "0.40.1", "markup5ever": "0.40.0", "web_atoms": "0.3.0", "tendril": "0.5.1",
        "cssparser": "0.38.0", "taffy": "0.15.1", "webrender": "0.70.1", "ipc-channel": "0.23.1"}

def X(name, ver):      # extracted crates.io tarball root
    return f"{SCRATCH}/crates/{name}/x/{name}-{ver}"

# repo tag used by the slides -> (dest directory, list of (prefix, source root))
ROOTS = {
    "servo":       ("servo",        [("", f"{SCRATCH}/servo/servo")]),
    "stylo":       ("stylo",        [("", f"{SCRATCH}/stylo/stylo")]),
    "mozjs":       ("mozjs",        [("", f"{SCRATCH}/mozjs/mozjs")]),
    "html5ever":   (None, [        # the GitHub workspace layout -> the crates Servo builds
        ("html5ever/",   X("html5ever", "0.40.1")),
        ("markup5ever/", X("markup5ever", "0.40.0")),
        ("web_atoms/",   X("web_atoms", "0.3.0")),
        ("tendril/",     X("tendril", "0.5.1")),
        ("rcdom/",       f"{SCRATCH}/html5ever/html5ever/rcdom"),   # tag html5ever-v0.40.1, reference only
    ]),
    "cssparser":   ("cssparser",    [("", X("cssparser", "0.38.0"))]),
    "taffy":       ("taffy",        [("", X("taffy", "0.15.1"))]),
    "webrender":   ("webrender",    [("", X("webrender", "0.70.1"))]),
    "ipc-channel": ("ipc-channel",  [("", X("ipc-channel", "0.23.1"))]),
}

# (dest relative to src/, source file) -- licence files, the lock file, and files the
# analysis reads although no slide cites them.
EXTRA = [
    ("servo/LICENSE", f"{SCRATCH}/servo/servo/LICENSE"),
    ("servo/Cargo.lock", f"{SCRATCH}/servo/servo/Cargo.lock"),
    # Stylo has no licence file: style/Cargo.toml and selectors/Cargo.toml say license = "MPL-2.0".
    ("stylo/Cargo.toml", f"{SCRATCH}/stylo/stylo/Cargo.toml"),
    ("mozjs/mozjs/LICENSE", f"{SCRATCH}/mozjs/mozjs/mozjs/LICENSE"),            # MPL-2.0 text
    ("mozjs/mozjs-sys/LICENSE", f"{SCRATCH}/mozjs/mozjs/mozjs-sys/mozjs/LICENSE"),
    ("mozjs/mozjs-sys/Cargo.toml", f"{SCRATCH}/mozjs/mozjs/mozjs-sys/Cargo.toml"),
]
for crate in ("html5ever", "markup5ever", "web_atoms", "tendril",
              "cssparser", "taffy", "webrender", "ipc-channel"):
    d = f"{SCRATCH}/crates/{crate}/x/{crate}-{VERS[crate]}"
    if os.path.isdir(d):
        # Cargo.toml carries the version and the declared licence (taffy, webrender and
        # webrender_api ship no licence file in their tarballs)
        EXTRA.append((f"{crate}/Cargo.toml", f"{d}/Cargo.toml"))
        for f in sorted(os.listdir(d)):
            if f.upper().startswith(("LICENSE", "COPYING", "COPYRIGHT", "UNLICENSE", "AUTHORS")):
                EXTRA.append((f"{crate}/{f}", f"{d}/{f}"))
# webrender_api: the display-list builder the paint component hands to WebRender (ch27)
WAPI = X("webrender_api", "0.70.0")
for f in ("src/lib.rs", "src/display_list.rs", "src/display_item.rs", "src/units.rs", "src/font.rs",
          "src/color.rs", "src/image.rs", "src/gradient.rs", "src/clip.rs", "src/spatial_tree.rs",
          "src/common.rs", "src/channel.rs", "src/stacking_context.rs", "src/visibility.rs",
          "src/finalize.rs", "src/transaction.rs", "src/commands.rs", "LICENSE", "Cargo.toml"):
    if os.path.isfile(f"{WAPI}/{f}"):
        EXTRA.append((f"webrender_api/{f}", f"{WAPI}/{f}"))

# ---- areas: (key, Korean label, list of fnmatch patterns against the dest path)
AREAS = [
    ("servo-base", "Servo — 뼈대: servo · constellation · shared · servoshell (1부)",
     ["servo/Cargo.*", "servo/README.md", "servo/LICENSE", "servo/rust-toolchain.toml", "servo/mach",
      "servo/servobuild.example", "servo/ports/*", "servo/components/servo/*",
      "servo/components/constellation/*", "servo/components/shared/*"]),
    ("ipc-channel", "ipc-channel 0.23.1 — 프로세스 간 채널 (1부 4장)", ["ipc-channel/*"]),
    ("servo-net", "Servo — net: Fetch · HTTP · 캐시 (2부 7장)", ["servo/components/net/*"]),
    ("servo-script", "Servo — script: 스크립트 스레드 · 내비게이션 · DOM · 이벤트 · 파서 접합부 (2부·3부·4부·7부)",
     ["servo/components/script/*", "servo/components/dom_struct/*", "servo/components/deny_public_fields/*"]),
    ("servo-bindings", "Servo — script_bindings · jstraceable_derive: Web IDL · GC 루트 (7부 32–33장)",
     ["servo/components/script_bindings/*", "servo/components/jstraceable_derive/*"]),
    ("servo-layout", "Servo — layout · fonts: 박스 트리 · flow · flex · table · taffy 접합부 (5부)",
     ["servo/components/layout/*", "servo/components/fonts/*"]),
    ("servo-paint", "Servo — paint: 디스플레이 리스트를 WebRender 로 (6부 26–27장)", ["servo/components/paint/*"]),
    ("html5ever", "html5ever 0.40.1 — HTML 토크나이저 · 트리 빌더 (3부 11–12장)", ["html5ever/*"]),
    ("markup5ever", "markup5ever 0.40.0 — TreeSink · Tokenizer 트레이트 · 버퍼 큐 (3부 10장)", ["markup5ever/*"]),
    ("html5ever-aux", "web_atoms 0.3.0 · tendril 0.5.1 · rcdom (3부 참고)", ["web_atoms/*", "tendril/*", "rcdom/*"]),
    ("cssparser", "cssparser 0.38.0 — CSS 토큰화 · 구문 파서 (4부 14장)", ["cssparser/*"]),
    ("stylo", "Stylo rev 53f67a4d — style: 스타일 시스템 (4부 13–18장)", ["stylo/Cargo.toml", "stylo/style/*"]),
    ("stylo-selectors", "Stylo — selectors: 셀렉터 파싱 · 매칭 (4부 16장)", ["stylo/selectors/*"]),
    ("stylo-derive", "Stylo — style_derive · style_traits", ["stylo/style_derive/*", "stylo/style_traits/*"]),
    ("taffy", "taffy 0.15.1 — Grid 트랙 크기 · 배치 (5부 24장)", ["taffy/*"]),
    ("webrender_api", "webrender_api 0.70.0 — 디스플레이 리스트 직렬화 (6부 27장)", ["webrender_api/*"]),
    ("webrender", "WebRender 0.70.1 — 씬 빌딩 · 프레임 빌딩 · 배칭 (6부 28–30장)", ["webrender/src/*", "webrender/Cargo.toml", "webrender/LICENSE*"]),
    ("webrender-res", "WebRender 0.70.1 — GLSL 셰이더 (6부 30장)", ["webrender/res/*"]),
    ("mozjs", "mozjs 0.27.1 — SpiderMonkey Rust 래퍼 (7부 31장)",
     ["mozjs/mozjs/*", "mozjs/mozjs-sys/src/*", "mozjs/mozjs-sys/build.rs", "mozjs/mozjs-sys/Cargo.toml", "mozjs/mozjs-sys/LICENSE"]),
    ("spidermonkey", "SpiderMonkey 153.7.0 — frontend · vm · gc · jit (7부 31–37장)",
     ["mozjs/mozjs-sys/mozjs/*"]),
    ("toybrowser", "toy browser — 이 수업을 위해 만든 미니 브라우저 (교재용)", ["toybrowser/*"]),
]

# ------------------------------------------------------------------ collect
cited = json.load(open(cited_path, encoding="utf-8"))
wanted = collections.OrderedDict()     # dest path -> source path
by_ch = collections.defaultdict(set)   # dest path -> chapters citing it
unresolved = []

def resolve(repo, path):
    dest, roots = ROOTS[repo]
    if dest is not None:
        for pre, root in roots:
            if path.startswith(pre) and os.path.isfile(f"{root}/{path[len(pre):]}"):
                return f"{dest}/{path}", f"{root}/{path[len(pre):]}"
        return None
    for pre, root in roots:     # html5ever workspace layout: first component names the crate
        comp = path.split("/")[0] + "/"
        for p, r in roots:
            if comp == p and os.path.isfile(f"{r}/{path[len(p):]}"):
                return f"{comp[:-1]}/{path[len(p):]}", f"{r}/{path[len(p):]}"
    return None

for ch, d in cited.items():
    for kind in ("open", "points"):
        for e in d[kind]:
            repo, path = (e[0], e[1]) if kind == "open" else (e["repo"], e["path"])
            r = resolve(repo, path)
            if r is None:
                if path not in unresolved:
                    unresolved.append((ch, repo, path))
                continue
            wanted.setdefault(r[0], r[1])
            by_ch[r[0]].add(ch)

for dest, src in EXTRA:
    if not os.path.isfile(src):
        print("EXTRA missing (skipped):", src)
        continue
    wanted.setdefault(dest, src)

# ------------------------------------------------------------------ copy
if os.path.isdir(SRC):
    for d, _, fs in os.walk(SRC):
        for f in fs:
            os.remove(os.path.join(d, f))
    for d, _, _ in os.walk(SRC, topdown=False):
        if d != SRC:
            os.rmdir(d)
sizes = collections.Counter()
for dest, src in wanted.items():
    if os.path.islink(src) or not os.path.isfile(src):
        sys.exit(f"not a regular file: {src}")
    with open(src, "rb") as f:
        head = f.read(8192)
    if b"\0" in head:
        print("SKIP binary:", dest)
        continue
    out = os.path.join(SRC, dest)
    os.makedirs(os.path.dirname(out), exist_ok=True)
    shutil.copyfile(src, out)
    sizes[dest] = os.path.getsize(out)

# ------------------------------------------------------------------ manifest
areas, assigned = [], set()
for key, label, patterns in AREAS:
    files = sorted(p for p in sizes if any(fnmatch.fnmatchcase(p, pat) for pat in patterns))
    files = [p for p in files if p not in assigned]
    if not files:
        continue
    assigned.update(files)
    areas.append({"key": key, "label": {"ko": label}, "files": files})
left = sorted(p for p in sizes if p not in assigned)
if left:
    sys.exit("files in no area: " + ", ".join(left[:20]))
json.dump({"areas": areas}, open(os.path.join(SITE, "src.manifest.json"), "w", encoding="utf-8"),
          ensure_ascii=False, indent=1)
json.dump({p: sorted(c) for p, c in by_ch.items()}, open(os.path.join(SITE, "docs/src-chapters.json"), "w"),
          ensure_ascii=False, indent=0)

# ------------------------------------------------------------------ report
total = sum(sizes.values())
print(f"src/: {len(sizes)} files, {total/1e6:.2f} MB, sha256 of all files: "
      + hashlib.sha256(b"".join(hashlib.sha256(open(os.path.join(SRC, p), 'rb').read()).digest()
                                for p in sorted(sizes))).hexdigest()[:16])
for a in areas:
    n = len(a["files"]); b = sum(sizes[p] for p in a["files"])
    print(f"  {a['key']:16s} {n:4d} files {b/1e6:6.2f} MB  {a['label']['ko'][:60]}")
if unresolved:
    print(f"unresolved citations ({len(unresolved)}):")
    for ch, repo, path in unresolved:
        print(f"   {ch} {repo} {path}")
