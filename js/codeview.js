"use strict";

// Source analysis viewer + the top-bar source menu (lab-kit).
//
// Reads <site root>/src-index.json (scripts/gen-src-index.py: the files of
// src/ grouped in areas, and for every symbol where it is defined and used)
// and the original files under src/.  Cross references work like Elixir
// Bootlin's: click an identifier -> its definitions and uses; click one ->
// jump to that line.
//
//   #src=<path>[:<line>]   open a file in the viewer
//   #sym=<name>            open the symbol panel
//
// On a chapter page the excerpts under "소스 분석" (pre.code.excerpt, written
// by scripts/gen-pages.mjs with the file's real line numbers) are highlighted
// with the same rules, and <code>symbol</code> / <code>path/file.c:123</code>
// in the prose become links into the viewer.
//
//   <body data-root="../" data-site='{ "sourceRoot": "src" }'>
(function () {
  const root = document.body.dataset.root || "";
  const site = JSON.parse(document.body.dataset.site || "{}");
  const srcRoot = site.sourceRoot || "src";
  const t = (texts) => (window.labLang ? window.labLang.t(texts) : texts.ko ?? texts.en);
  const esc = (s) => String(s).replace(/&/g, "&amp;").replace(/</g, "&lt;").replace(/>/g, "&gt;");
  const enc = encodeURIComponent;

  const modal = document.getElementById("code-modal");
  const body = document.getElementById("code-body");
  const scroll = document.getElementById("code-scroll");
  const symPanel = document.getElementById("sym-panel");
  const hasViewer = !!(modal && body);

  // ---------------------------------------------------------------- index
  let index = null;
  let indexPromise = null;
  const files = [];              // every indexed path
  const fileSet = new Set();
  const syms = () => (index ? index.symbols : null);

  function ensureIndex() {
    if (!indexPromise) {
      indexPromise = fetch(root + "src-index.json")
        .then((res) => {
          if (!res.ok) throw new Error(`${res.status} ${res.url}`);
          return res.json();
        })
        .then((ix) => {
          index = ix;
          for (const p of ix.files || []) {
            files.push(p);
            fileSet.add(p);
          }
          return highlightExcerpts().then(() => {
            linkify();
            renderMenu((document.getElementById("src-search") || {}).value || "");
            return ix;
          });
        })
        .catch((err) => {
          indexPromise = null;
          const menu = document.getElementById("src-menu");
          if (menu) {
            menu.innerHTML = `<li class="src-none">${esc(t({ ko: "소스 인덱스를 불러오지 못했습니다", en: "Could not load the source index" }))}: ${esc(err.message)}</li>`;
          }
          throw err;
        });
    }
    return indexPromise;
  }

  // a.out convention: assembly calls C symbols with a leading underscore
  // (call _do_timer <-> do_timer)
  function resolveSym(name, isAsm) {
    const s = syms();
    if (!s) return null;
    if (s[name]) return name;
    if (isAsm || name.startsWith("_")) {
      const bare = name.replace(/^_+/, "");
      if (bare !== name && s[bare]) return bare;
    }
    if (isAsm && s["_" + name]) return "_" + name;
    return null;
  }

  // ---------------------------------------------------------------- language
  function langOf(path) {
    if (/\.(s|S|asm)$/.test(path)) return "asm";
    if (/\.(c|h|cc|cpp|cxx|hpp|hh|hxx)$/.test(path)) return "c";
    if (/\.rs$/.test(path)) return "rust";
    if (/\.py$/.test(path)) return "python";
    return "plain";
  }
  const KW = {
    c: new Set("auto bool break case char const continue default do double else enum extern false float for goto if inline int long NULL register restrict return short signed sizeof static struct switch true typedef union unsigned void volatile while _Alignas _Alignof _Bool _Static_assert _Thread_local".split(" ")),
    rust: new Set("as async await break const continue crate dyn else enum extern false fn for if impl in let loop match mod move mut pub ref return self Self static struct super trait true type union unsafe use where while".split(" ")),
    python: new Set("and as assert async await break class continue def del elif else except finally for from global if import in is lambda nonlocal not or pass raise return try while with yield None True False".split(" ")),
    asm: new Set("call cli cld cmp hlt iret jmp lea lgdt lidt mov movb movl movw out pop popf push pushf ret shl shr stosb xor".split(" ")),
  };
  const IDENT_NUM = /\b(0x[0-9a-fA-F]+|\d[\w.]*|[A-Za-z_]\w*)\b/g;
  const PY_STR = /(?:[rRbBuUfF]{0,2})"(?:[^"\\]|\\[\s\S])*"|(?:[rRbBuUfF]{0,2})'(?:[^'\\]|\\[\s\S])*'/g;

  // One line -> HTML.  state carries what stays open between lines:
  // { block: inside a /* … */ comment, py: the open Python triple quote }.
  function highlight(line, lang, state) {
    const stash = [];
    const keep = (html) => {
      stash.push(html);
      return "\u0000" + String.fromCharCode(0xe000 + stash.length - 1) + "\u0000";
    };
    const restore = (x) => {
      // A stashed piece may hold placeholders of its own: the string literals
      // of "#[stable(feature = "x")]", which is then stashed again as a whole.
      for (let n = 0; n < 8 && x.includes("\u0000"); n++) {
        x = x.replace(/\u0000(.)\u0000/g, (_, ch) => stash[ch.charCodeAt(0) - 0xe000]);
      }
      return x;
    };
    const str = (m) => keep(`<span class="c-str">${m}</span>`);
    const com = (m) => keep(`<span class="c-com">${m}</span>`);
    const isAsm = lang === "asm";

    let s = esc(line);
    if (lang === "plain" || !s.trim()) return s;
    // &lt; &gt; &amp; stay whole: read as identifiers they are "lt" "gt" "amp",
    // and lt·gt are PartialOrd's methods in the Rust index ("->" came out "&gt;").
    s = s.replace(/&(?:amp|lt|gt);/g, keep);

    if (lang === "python") {
      // triple-quoted strings may span lines
      if (state.py) {
        const end = s.indexOf(state.py);
        if (end === -1) return restore(com(s));
        state.py = null;
        s = str(s.slice(0, end + 3)) + s.slice(end + 3);
      } else {
        const m = s.match(/("""|''')/);
        if (m) {
          const at = m.index;
          const close = s.indexOf(m[1], at + 3);
          if (close === -1) {
            state.py = m[1];
            s = s.slice(0, at) + str(s.slice(at));
          } else {
            s = s.slice(0, at) + str(s.slice(at, close + 3)) + s.slice(close + 3);
          }
        }
      }
      s = s.replace(PY_STR, str);
      s = s.replace(/#.*$/, com);
    } else if (lang === "c" || lang === "rust") {
      // One pass from the left, so that a "/*" inside a string literal or a
      // "//" comment is not taken for a comment and quotes inside comments are
      // not taken for strings.  state.block is the number of block comments
      // open at the end of the line (Rust nests them, C does not).
      const rust = lang === "rust";
      let depth = state.block || 0;
      let out = "";
      let pos = 0;              // start of the text not yet emitted
      let i = 0;
      const n = s.length;
      while (i < n) {
        if (depth > 0) {
          const close = s.indexOf("*/", i);
          if (close === -1) break;                 // the comment goes on in the next line
          if (rust) {                              // a nested "/*" may come first
            const open = s.indexOf("/*", i);
            if (open !== -1 && open < close) {
              depth += 1;
              i = open + 2;
              continue;
            }
          }
          depth -= 1;
          i = close + 2;
          if (depth === 0) {
            out += com(s.slice(pos, i));
            pos = i;
          }
          continue;
        }
        const two = s.slice(i, i + 2);
        if (two === "/*") {
          depth = 1;
          out += s.slice(pos, i);
          pos = i;
          i += 2;
          continue;
        }
        if (two === "//") break;                   // a line comment
        let m;
        if (s[i] === '"') {                        // a string literal
          let j = i + 1;
          while (j < n && s[j] !== '"') j += s[j] === "\\" ? 2 : 1;
          j = Math.min(n, j + 1);
          out += s.slice(pos, i) + str(s.slice(i, j));
          pos = i = j;
          continue;
        }
        // raw strings: Rust r"…" r#"…"# br"…", C++ R"(…)" u8R"(…)"
        if (i === 0 || !/[\w$"]/.test(s[i - 1])) {
          m = rust ? /^(?:b?r)(#{0,8})"/.exec(s.slice(i))
                   : /^(?:u8|[uUL])?R"([^ ()\\\t]{0,16})\(/.exec(s.slice(i));
          if (m) {
            const close = rust ? '"' + m[1] : ")" + m[1] + '"';   // r#"…"# closes with the quote, then the hashes
            const end = s.indexOf(close, i + m[0].length);
            const stop = end === -1 ? n : end + close.length;
            out += s.slice(pos, i) + str(s.slice(i, stop));
            pos = i = stop;
            continue;
          }
        }
        if (s[i] === "'") {                        // a character, not a lifetime or 1'000
          m = /^'(?:\\.|[^'\\])'/.exec(s.slice(i));
          if (m) {
            out += s.slice(pos, i) + str(m[0]);
            pos = i += m[0].length;
            continue;
          }
        }
        i += 1;
      }
      if (depth > 0) {
        out += com(s.slice(pos));                 // the comment goes on in the next line
        pos = n;
      } else if (i < n) {                          // the line comment
        out += s.slice(pos, i) + com(s.slice(i));
        pos = n;
      }
      s = out + s.slice(pos);
      state.block = depth > 0 ? depth : false;
      if (rust) {
        s = s.replace(/^\s*(?:#\[[^\]]*\]\s*)+/, (m) => keep(`<span class="c-pre">${m}</span>`));
      } else if (/^\s*#/.test(s)) {
        s = keep(`<span class="c-pre">${s}</span>`);
      }
    } else if (isAsm) {
      s = s.replace(/\/\*[\s\S]*?\*\//g, com);
      s = s.replace(/"[^"]*"/g, str);
      // ; or // anywhere, # at the line start or after whitespace
      let at = -1;
      s.replace(/;|\/\/|#/g, (m, _p, i) => {
        if (at === -1 && (m !== "#" || i === 0 || /\s/.test(s[i - 1]))) at = i;
        return m;
      });
      if (at !== -1) s = s.slice(0, at) + com(s.slice(at));
      s = s.replace(/^(\s*)(\.[A-Za-z_][\w.]*)/, (m, sp, dir) => `${sp}<span class="c-pre">${dir}</span>`);
    }

    s = s.replace(IDENT_NUM, (m) => {
      if (!/[A-Za-z_]/.test(m[0])) return `<span class="c-num">${m}</span>`;
      const canon = resolveSym(m, isAsm);
      if (canon) return keep(`<span class="sym" data-sym="${esc(canon)}">${m}</span>`);
      if (KW[lang].has(m)) return `<span class="c-kw">${m}</span>`;
      if (isAsm && KW.asm.has(m)) return `<span class="c-asm">${m}</span>`;
      return m;
    });
    return restore(s);
  }

  // The highlighter without the viewer, for tests/highlight-test.mjs (the file
  // is loaded under Node with no viewer markup on the page).
  globalThis.labHighlight = { highlight, useIndex: (ix) => { index = ix; } };
  if (!hasViewer) return;

  // Every line of a file, highlighted (comment state carried from the top).
  // Shared by the viewer and by the excerpts, so an excerpt that starts inside
  // a comment is coloured right.
  const hlCache = new Map();
  const fileCache = new Map();
  function loadFile(path) {
    if (!fileCache.has(path)) {
      fileCache.set(path, fetch(root + srcRoot + "/" + path.split("/").map(enc).join("/")).then((res) => {
        if (!res.ok) throw new Error(`${res.status} ${res.url}`);
        return res.text();
      }));
    }
    return fileCache.get(path);
  }
  function highlightedLines(path) {
    if (!hlCache.has(path)) {
      hlCache.set(path, loadFile(path).then((text) => {
        const lang = langOf(path);
        const state = {};
        const rows = [];
        let at = 0;
        const lines = text.replace(/\t/g, "    ").split("\n");
        // Large files: yield to the page every 3000 lines
        const step = () => {
          const end = Math.min(lines.length, at + 3000);
          for (; at < end; at++) rows.push(highlight(lines[at], lang, state));
          if (at < lines.length) return new Promise((r) => setTimeout(r, 0)).then(step);
          return rows;
        };
        return step();
      }));
    }
    return hlCache.get(path);
  }

  async function highlightExcerpts() {
    const pres = Array.from(document.querySelectorAll("pre.code.excerpt[data-src]"));
    await Promise.all(pres.map(async (pre) => {
      const path = pre.dataset.src;
      const from = +pre.dataset.from;
      const rows = pre.querySelectorAll(".ln");
      let lines;
      try {
        lines = await highlightedLines(path);
      } catch (e) {
        return;                   // stays plain text
      }
      rows.forEach((ln, i) => {
        const html = lines[from - 1 + i];
        if (html != null) ln.innerHTML = html || " ";
      });
    }));
  }

  // ---------------------------------------------------------------- prose -> viewer
  const IDENT = /^[A-Za-z_]\w*$/;
  const FILE_REF = /^([\w./+-]+\.[A-Za-z0-9]+)(?::(\d+))?$/;
  function linkify() {
    if (!syms()) return;
    document.querySelectorAll(".analysis, .notes, .ex-panel, .lead, .sessions, .chapter-card").forEach((scope) => {
      scope.querySelectorAll("code").forEach((el) => {
        if (el.className || el.closest("pre") || el.closest("a")) return;
        const text = el.textContent.trim();
        if (IDENT.test(text)) {
          const canon = resolveSym(text, false);
          if (canon) {
            el.classList.add("symref");
            el.dataset.sym = canon;
            el.title = t({ ko: `정의·사용 위치 보기 (${canon})`, en: `Definitions and uses of ${canon}` });
          }
        } else if (FILE_REF.test(text)) {
          const m = FILE_REF.exec(text);
          if (fileSet.has(m[1])) {
            el.classList.add("fileref");
            el.dataset.src = m[1] + (m[2] ? ":" + m[2] : "");
            el.title = t({ ko: `${srcRoot}/${m[1]} 열기`, en: `Open ${srcRoot}/${m[1]}` });
          }
        }
      });
    });
  }

  // ---------------------------------------------------------------- hash
  // The hash is shared with the page: #ex=<example>&src=<path>:<line>
  function hashParts() {
    const out = {};
    for (const part of location.hash.replace(/^#/, "").split("&")) {
      const i = part.indexOf("=");
      if (i > 0) out[part.slice(0, i)] = part.slice(i + 1);
    }
    return out;
  }
  function writeHash(changes, drop) {
    const parts = hashParts();
    for (const k of drop || []) delete parts[k];
    Object.assign(parts, changes);
    const hash = Object.entries(parts).map(([k, v]) => `${k}=${v}`).join("&");
    history.replaceState(null, "", hash ? "#" + hash : location.pathname + location.search);
  }

  // ---------------------------------------------------------------- viewer
  let currentPath = null;
  let openSeq = 0;

  async function open(path, line) {
    const seq = ++openSeq;
    try {
      await ensureIndex();
      if (!fileSet.has(path)) {
        console.warn("codeview: not in src-index.json:", path);
        return false;
      }
      document.getElementById("code-title").textContent = `${srcRoot}/${path}`;
      document.getElementById("code-meta").textContent = "";
      body.innerHTML = `<span class="muted">${esc(t({ ko: "불러오는 중…", en: "Loading…" }))}</span>`;
      modal.hidden = false;
      document.body.style.overflow = "hidden";
      const lines = await highlightedLines(path);
      if (seq !== openSeq) return true;     // a newer open() took over
      let html = "";
      lines.forEach((l, i) => {
        html += `<div class="cl" data-line="${i + 1}"><span class="cn">${i + 1}</span><span class="cc">${l || "&nbsp;"}</span></div>`;
      });
      body.innerHTML = html;
      document.getElementById("code-meta").textContent = t({ ko: `${lines.length}줄`, en: `${lines.length} lines` });
      currentPath = path;
      writeHash({ src: path + (line ? ":" + line : "") }, ["sym"]);
      if (line) scrollToLine(line);
      else scroll.scrollTop = 0;
      return true;
    } catch (err) {
      body.innerHTML = `<span class="muted">${esc(t({ ko: `${srcRoot}/${path}를 불러올 수 없습니다`, en: `Could not load ${srcRoot}/${path}` }))} (${esc(err.message)})</span>`;
      modal.hidden = false;
      return false;
    }
  }

  function scrollToLine(line) {
    const target = body.querySelector(`.cl[data-line="${line}"]`);
    if (!target) return;
    body.querySelectorAll(".cl.target").forEach((el) => el.classList.remove("target"));
    target.classList.add("target");
    scroll.scrollTop = Math.max(0, target.offsetTop - scroll.clientHeight / 3);
  }

  function openSymbol(name) {
    ensureIndex().then(() => {
      const canon = resolveSym(name, false) || name;
      const s = (syms() || {})[canon];
      if (!s) return;
      const place = ([f, l]) => {
        const p = index.files[f];
        return `<li><a href="#src=${enc(p)}:${l}">${esc(p)}:${l}</a></li>`;
      };
      const MAX = 300;
      const list = (arr) => (arr.length <= MAX ? arr.map(place).join("")
        : arr.slice(0, MAX).map(place).join("") + `<li class="muted">… ${t({ ko: `외 ${arr.length - MAX}곳`, en: `${arr.length - MAX} more` })}</li>`);
      document.getElementById("sym-name").textContent = canon;
      document.getElementById("sym-body").innerHTML = `
        <h4>${t({ ko: "정의", en: "Definitions" })} (${s.d.length})</h4>
        <ul>${s.d.length ? list(s.d) : `<li class="muted">${t({ ko: "없음", en: "none" })}</li>`}</ul>
        <h4>${t({ ko: "사용", en: "Uses" })} (${s.r.length})</h4>
        <ul>${s.r.length ? list(s.r) : `<li class="muted">${t({ ko: "직접 참조 없음", en: "no direct references" })}</li>`}</ul>`;
      symPanel.hidden = false;
      // From the page (not from inside the viewer): show the first definition.
      if (modal.hidden && s.d.length) open(index.files[s.d[0][0]], s.d[0][1]);
    }).catch(() => {});
  }

  function closeSymbol() {
    symPanel.hidden = true;
    if (hashParts().sym) writeHash({}, ["sym"]);
  }

  function close() {
    openSeq++;                    // cancels a pending open()
    modal.hidden = true;
    symPanel.hidden = true;
    document.body.style.overflow = "";
    writeHash({}, ["src", "sym"]);
  }

  // "path/file.c:123" (or a bare path) from a link
  function parseSrc(text) {
    const m = String(text).match(/^(.+?)(?::(\d+))?$/);
    return m ? { path: m[1], line: m[2] ? +m[2] : null } : null;
  }

  function fromHash() {
    const parts = hashParts();
    if (parts.sym) {
      openSymbol(decodeURIComponent(parts.sym));
      if (parts.src) return;      // openSymbol keeps the viewer on the definition
    }
    if (parts.src) {
      const target = parseSrc(decodeURIComponent(parts.src));
      if (target) open(target.path, target.line);
    }
  }

  // ---------------------------------------------------------------- top-bar menu
  function renderMenu(query) {
    const menu = document.getElementById("src-menu");
    if (!menu || !index) return;
    menu.innerHTML = "";
    const add = (html) => {
      const li = document.createElement("li");
      li.innerHTML = html;
      menu.appendChild(li);
      return li;
    };
    const fileLink = (p, extra) => {
      const li = add(`<a href="#src=${enc(p)}"><span class="src-path" title="${esc(p)}">${esc(p)}</span>${extra}</a>`);
      li.querySelector("a").onclick = (e) => { e.preventDefault(); open(p); };
    };
    if (query) {
      const q = query.toLowerCase();
      const s = syms() || {};
      const hits = Object.keys(s).filter((n) => n.toLowerCase().includes(q))
        .sort((a, b) => a.length - b.length || a.localeCompare(b)).slice(0, 30);
      if (hits.length) {
        add(`<span class="src-group">${t({ ko: "심볼", en: "Symbols" })}</span>`);
        for (const n of hits) {
          const li = add(`<a href="#sym=${enc(n)}"><span class="src-path sym-name">${esc(n)}</span><span class="src-lines">${s[n].d.length + s[n].r.length} ${t({ ko: "곳", en: "places" })}</span></a>`);
          li.querySelector("a").onclick = (e) => { e.preventDefault(); openSymbol(n); };
        }
      }
      const found = files.filter((p) => p.toLowerCase().includes(q)).slice(0, 30);
      if (found.length) {
        add(`<span class="src-group">${t({ ko: "파일", en: "Files" })}</span>`);
        for (const p of found) fileLink(p, "");
      }
      if (!hits.length && !found.length) add(`<span class="src-none">${t({ ko: "일치하는 심볼·파일이 없습니다", en: "No matching symbol or file" })}</span>`);
      return;
    }
    for (const a of index.areas) {
      add(`<span class="src-group">${esc(t(a.label || { ko: a.key }))} (${a.files.length})</span>`);
      for (const f of a.files) fileLink(f.path, `<span class="src-lines">${f.lines}</span>`);
    }
  }

  function wire() {
    document.getElementById("code-close").onclick = close;
    document.getElementById("sym-close").onclick = closeSymbol;
    modal.addEventListener("click", (e) => {
      if (e.target === modal) close();      // the backdrop
    });
    document.addEventListener("keydown", (e) => {
      if (e.key === "Escape" && !modal.hidden) close();
    });

    // Links from the page: "open in viewer" anchors (they also set the hash
    // for sharing), symbols in prose and excerpts, file references.
    document.addEventListener("click", (e) => {
      if (e.target.closest("#srctoc")) return;
      const a = e.target.closest("a[href^='#src='], a[href^='#sym=']");
      if (a) {
        e.preventDefault();
        const href = a.getAttribute("href");
        if (href.startsWith("#sym=")) openSymbol(decodeURIComponent(href.slice(5)));
        else {
          const target = parseSrc(decodeURIComponent(href.slice(5)));
          if (target) open(target.path, target.line);
        }
        document.querySelectorAll("details.toc[open]").forEach((d) => { d.open = false; });
        return;
      }
      const sym = e.target.closest(".sym, code.symref, [data-sym]");
      if (sym && sym.dataset.sym) {
        e.preventDefault();
        openSymbol(sym.dataset.sym);
        return;
      }
      const file = e.target.closest("code.fileref");
      if (file) {
        const target = parseSrc(file.dataset.src);
        if (target) open(target.path, target.line);
      }
    });

    const toc = document.getElementById("srctoc");
    const search = document.getElementById("src-search");
    if (toc) toc.addEventListener("toggle", () => { if (toc.open) ensureIndex().catch(() => {}); });
    if (search) search.addEventListener("input", () => renderMenu(search.value.trim()));
    document.addEventListener("langchange", () => { if (index) renderMenu(search && search.value ? search.value.trim() : ""); });

    fromHash();
    window.addEventListener("hashchange", fromHash);
    // The excerpts on this page need the index: load it once the machine has started.
    if (document.querySelector("pre.code.excerpt") || !modal.hidden) ensureIndex().catch(() => {});
  }

  window.codeview = { open, openSymbol, ensureIndex, resolveSym };
  wire();
})();
