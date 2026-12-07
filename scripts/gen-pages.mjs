// Generates the static site of a lab-kit course from site.json, chapters.json,
// examples-meta/, class-notes/, analysis/ and the example sources.  The data
// formats are described in lab-kit/README.md §3.
//
//   node scripts/gen-pages.mjs             generate, then check every page's links
//   node scripts/gen-pages.mjs --no-check  generate only
//
//   index.html                     hub: hero, how-to, a card per chapter, playground
//   <chapter>/index.html           one chapter = one machine: examples (▶ steps),
//                                  example sources, source analysis, lecture notes
//   playground.html                free practice (site.json "playground")
//   <site.json "redirects">        pages that forward an old address to a new one
//
// Everything is checked before anything is written: cited files, line ranges
// and symbols of the analysis, the tags and links of the HTML fragments, the
// machine profile of each chapter, and — after generating — every link.

import fs from "node:fs";
import path from "node:path";
import { fileURLToPath } from "node:url";
import { checkPages } from "./pages-check.mjs";

const ROOT = path.join(path.dirname(fileURLToPath(import.meta.url)), "..");
const read = (rel) => fs.readFileSync(path.join(ROOT, rel), "utf8");
const exists = (rel) => fs.existsSync(path.join(ROOT, rel));
const json = (rel) => JSON.parse(read(rel));

const problems = [];
const warnings = [];
const fail = (msg) => problems.push(msg);

const esc = (s) => String(s).replace(/&/g, "&amp;").replace(/</g, "&lt;").replace(/>/g, "&gt;").replace(/"/g, "&quot;");
const escAttr = (s) => esc(s).replace(/'/g, "&apos;");
const posix = path.posix;

// ---------------------------------------------------------------- languages and text

const site = json("site.json");
const SITE = site.site || site.id || "Lab";
const LANGS = Array.isArray(site.langs) && site.langs.length ? site.langs : ["ko"];
const LANG_KEY = `${site.id || SITE}-lang`;

// { en, ko } from a string (Korean) or an object; a missing side falls back to the other.
function txt(v) {
  if (v == null) return null;
  if (typeof v === "string") return { en: v, ko: v };
  const ko = v.ko ?? v.en ?? "";
  return { en: v.en ?? ko, ko };
}
function T(v, where) {
  const r = txt(v);
  if (!r || (!r.ko && !r.en)) {
    fail(`missing text${where ? ` (${where})` : ""}`);
    return { en: "", ko: "" };
  }
  return r;
}
// Plain text that is escaped on output (titles, summaries).  An HTML entity
// written in it shows as "&lt;": 20 analysis titles came pre-escaped (2026-12-07).
const ENTITY = /&(?:lt|gt|amp|quot|apos|#\d+|#x[\da-f]+);/i;
function plainText(v, where) {
  const r = T(v, where);
  for (const l of LANGS) {
    if (r[l] && ENTITY.test(r[l])) {
      fail(`${where}: plain text, escaped on output — write "<" and "&", not "&lt;" and "&amp;" (got ${JSON.stringify(r[l]).slice(0, 70)})`);
    }
  }
  return r;
}
// Plain text in the page's language(s), escaped.
function both(v, tag = "span") {
  const t = txt(v);
  if (!t) return "";
  if (LANGS.length === 1) return esc(t[LANGS[0]]);
  if (t.en === t.ko) return esc(t.ko);
  return LANGS.map((l) => `<${tag} lang="${l}">${esc(t[l])}</${tag}>`).join("");
}
const bothText = (en, ko, tag) => both({ en, ko }, tag);
// An HTML fragment in the page's language(s), as it is.
function bothHtml(v) {
  const t = txt(v);
  if (!t) return "";
  if (LANGS.length === 1) return t[LANGS[0]];
  if (t.en === t.ko) return t.ko;
  return LANGS.map((l) => `<div lang="${l}">\n${t[l]}\n</div>`).join("\n");
}
const one = (v) => {                // a single-language string, the site's first language
  const t = txt(v);
  return t ? t[LANGS[0]] ?? t.ko ?? t.en ?? "" : "";
};
const LOGO = site.logo || "&gt;_";

// ---------------------------------------------------------------- machine profiles

const machineBase = site.machine || {};
const profiles = site.machineProfiles || {};
if (typeof machineBase !== "object") fail("site.json: machine must be an object");
function resolveMachine(name) {
  if (name === "default") return { ...machineBase };
  if (!profiles[name]) return null;
  return { ...machineBase, ...profiles[name] };
}

// ---------------------------------------------------------------- HTML fragments

const NOTE_TAGS = new Set("h2 h3 h4 p ul ol li pre code table thead tbody tfoot tr th td strong em a blockquote br kbd img dl dt dd sup sub hr".split(" "));
const VOID = new Set(["br", "hr", "img"]);

// A link inside an HTML fragment: http(s)/mailto, a hash of this page, or a
// relative path (resolved against the page the fragment is on, checked later).
function checkFragmentLink(href, from) {
  if (/^(https?:\/\/|mailto:)/.test(href)) return;
  if (href.startsWith("#")) {
    if (/^#(ex|src|sym)=.+$/.test(href) || /^#[A-Za-z][\w-]*$/.test(href)) return;
    fail(`${from}: strange link "${href}"`);
    return;
  }
  if (/^(\/|\w+:)/.test(href)) fail(`${from}: link "${href}" must be relative (the site is served under a sub-path on GitHub Pages)`);
}

// class-notes/<class>.html and the text fields of analysis/*.json are HTML
// fragments inlined as they are, so check them: allowed tags only, properly
// nested, no attributes except a href / img src+alt, no stray < or &.
function checkFragment(html, from) {
  if (typeof html !== "string") return;
  const found = new Set();
  const bad = (m) => found.add(m);
  const stack = [];
  for (const m of html.matchAll(/<(\/?)([a-zA-Z][a-zA-Z0-9]*)([^>]*)>/g)) {
    const [, close, rawTag, attrs] = m;
    const tag = rawTag.toLowerCase();
    if (!NOTE_TAGS.has(tag)) {
      bad(`tag <${tag}> is not allowed`);
      continue;
    }
    if (close) {
      if (!VOID.has(tag)) {
        const open = stack.pop();
        if (open !== tag) bad(`</${tag}> closes <${open ?? "nothing"}>`);
      }
      continue;                 // a closing tag has no attributes
    }
    if (!VOID.has(tag)) stack.push(tag);
    const attrText = attrs.trim().replace(/\/$/, "");
    if (tag === "a") {
      const href = attrText.match(/^href="([^"]*)"$/);
      if (!href) bad(`<a> must have exactly one attribute, href: "${attrText}"`);
      else checkFragmentLink(href[1], from);
    } else if (tag === "img") {
      const src = attrText.match(/^(?:src="([^"]*)")?(?: alt="([^"]*)")?$|^alt="([^"]*)"$/);
      const file = src && (src[1] || "");
      if (!src) bad(`<img> may only have src and alt: "${attrText}"`);
      else if (file && !/^(https?:\/\/|data:)/.test(file) && !exists(posix.join("images", file)) && !exists(file)) {
        bad(`img src not found: ${file}`);
      }
    } else if (attrText) {
      bad(`<${tag}> has attributes: ${attrText}`);
    }
  }
  if (stack.length) bad(`unclosed: ${stack.join(", ")}`);
  const text = html.replace(/<!--[\s\S]*?-->|<\/?[a-zA-Z][^>]*>/g, "");
  if (/</.test(text)) bad('unescaped "<" in text');
  if (/&(?!(amp|lt|gt|quot|apos|nbsp|#\d+|#x[0-9a-fA-F]+|[a-zA-Z][a-zA-Z0-9]*);)/.test(text)) bad('unescaped "&" in text');
  for (const m of found) fail(`${from}: ${m}`);
  if (html.includes("<h1") || html.includes("<H1")) fail(`${from}: use h2–h4 inside a fragment (h1 is the page title)`);
}

// ---------------------------------------------------------------- example sources

// Example files are looked up in these directories, in order (site.json "courseDirs").
const COURSE_DIRS = Array.isArray(site.courseDirs) && site.courseDirs.length ? site.courseDirs : ["course", "rootfs/overlay/home/student"];
function courseFile(rel) {
  const hit = COURSE_DIRS.find((d) => exists(posix.join(d, rel)));
  return hit ? posix.join(hit, rel) : null;
}

const slugOf = (ex) => ex.name.replace(/[^A-Za-z0-9_.-]+/g, "-");
const dirOf = (ex) => (ex.dir === undefined ? (ex.source ? posix.dirname(ex.source).replace(/^\.$/, "") : "") : ex.dir);

// ---------------------------------------------------------------- content

const chapterDefs = json("chapters.json");
if (!Array.isArray(chapterDefs) || !chapterDefs.length) fail("chapters.json: no chapters");

const metaDir = "examples-meta";
const allClasses = new Map(
  fs.readdirSync(path.join(ROOT, metaDir)).filter((f) => f.endsWith(".json"))
    .map((f) => {
      const id = f.replace(/\.json$/, "");
      const cls = json(posix.join(metaDir, f));
      if (cls.class && cls.class !== id) fail(`examples-meta/${f}: "class" is "${cls.class}" but the file is ${id}.json`);
      cls.id = id;
      cls.examples = Array.isArray(cls.examples) ? cls.examples : [];
      return [id, cls];
    }),
);

const srcIndexPath = "src-index.json";
const srcIndex = exists(srcIndexPath) ? json(srcIndexPath) : null;
if (!srcIndex && site.source !== false) warnings.push("src-index.json not found: symbols are not checked and the hub shows no source chips (run scripts/gen-src-index.py first)");
const SRC_ROOT = (site.source && site.source.root) || "src";
const srcLines = (file) => read(posix.join(SRC_ROOT, file)).split("\n").length;

const untranslated = [];

function loadEnglish(cls) {
  const rel = `examples-meta/en/${cls.id}.json`;
  const en = exists(rel) ? json(rel) : null;
  if (!en) return;
  const enExamples = en.examples || {};
  for (const name of Object.keys(enExamples)) {
    if (!cls.examples.some((ex) => ex.name === name)) fail(`${rel}: unknown example "${name}"`);
  }
  for (const ex of cls.examples) {
    const e = enExamples[ex.name];
    if (!e) continue;
    if (e.summary) ex.summary = { ko: ex.summary, en: e.summary };
    if (e.notes) ex.notes = { ko: ex.notes, en: e.notes };
    const notes = e.steps || [];
    if (notes.length && notes.length !== ex.steps.length) {
      fail(`${rel}: ${ex.name} has ${notes.length} step notes, the Korean file has ${ex.steps.length} steps`);
    }
    ex.steps.forEach((s, k) => {
      if (s.note && notes[k]) s.note = { ko: s.note, en: notes[k] };
    });
  }
  if (en.title) cls.title = { ko: cls.title, en: en.title };
  if (en.summary) cls.summary = { ko: cls.summary, en: en.summary };
}

function loadAnalysis(cls) {
  const rel = `analysis/${cls.id}.json`;
  if (!exists(rel)) return null;
  const a = json(rel);
  const w = `${rel}:`;
  if (!Array.isArray(a.reading) || !a.reading.length) {
    fail(`${w} no "reading" items`);
    return null;
  }
  a.title = a.title ? plainText(a.title, `${w} title`) : { en: "Source analysis", ko: "소스 분석" };
  a.intro = a.intro ? txt(a.intro) : null;
  if (a.intro) {
    checkFragment(a.intro.ko, `${w} intro (ko)`);
    if (a.intro.en !== a.intro.ko) checkFragment(a.intro.en, `${w} intro (en)`);
  }
  a.reading.forEach((item, i) => {
    const wv = `${w} reading[${i}]`;
    if (!item.file || typeof item.file !== "string") return fail(`${wv}: no "file"`);
    const file = posix.normalize(item.file);
    if (file.startsWith("..")) return fail(`${wv}: file outside ${SRC_ROOT}/: ${item.file}`);
    if (!exists(posix.join(SRC_ROOT, file))) return fail(`${wv}: no such file ${SRC_ROOT}/${file}`);
    item.file = file;
    const m = String(item.lines ?? "").match(/^(\d+)(?:-(\d+))?$/);
    if (!m) return fail(`${wv}: "lines" must be "N" or "N-M" (got ${JSON.stringify(item.lines)})`);
    const from = +m[1];
    const to = m[2] ? +m[2] : from;
    const total = srcLines(file);
    if (from < 1 || to < from || to > total) {
      return fail(`${wv}: lines ${item.lines} are outside ${file} (1-${total})`);
    }
    item.from = from;
    item.to = to;
    item.title = item.title ? plainText(item.title, `${wv} title`) : { en: file, ko: file };
    item.text = item.text ? txt(item.text) : null;
    if (item.text) {
      checkFragment(item.text.ko, `${wv} text (ko)`);
      if (item.text.en !== item.text.ko) checkFragment(item.text.en, `${wv} text (en)`);
    }
    for (const s of item.symbols || []) {
      if (typeof s !== "string") fail(`${wv}: symbol names must be strings`);
      else if (srcIndex && !srcIndex.symbols[s]) fail(`${wv}: symbol "${s}" is not in src-index.json`);
    }
  });
  return a;
}

for (const cls of allClasses.values()) {
  loadEnglish(cls);            // merges examples-meta/en/ onto the raw Korean fields
  cls.title = cls.title ? plainText(cls.title, `examples-meta/${cls.id}.json title`) : { en: cls.id, ko: cls.id };
  cls.summary = cls.summary ? plainText(cls.summary, `examples-meta/${cls.id}.json summary`) : { en: "", ko: "" };
  cls.analysis = loadAnalysis(cls);
  cls.notes = { ko: exists(`class-notes/${cls.id}.html`) ? read(`class-notes/${cls.id}.html`).trim() : "", en: "" };
  if (exists(`class-notes/en/${cls.id}.html`)) cls.notes.en = read(`class-notes/en/${cls.id}.html`).trim();
  checkFragment(cls.notes.ko, `class-notes/${cls.id}.html`);
  checkFragment(cls.notes.en, `class-notes/en/${cls.id}.html`);

  cls.examples.forEach((ex, i) => {
    const w = `examples-meta/${cls.id}.json: example ${ex.name ?? i}`;
    if (typeof ex.name !== "string" || !/^[A-Za-z0-9][A-Za-z0-9_.-]*$/.test(ex.name)) fail(`${w}: "name" must match [A-Za-z0-9][A-Za-z0-9_.-]*`);
    if (!Array.isArray(ex.steps) || !ex.steps.length) {
      if (!ex.source) fail(`${w}: no steps and no source — nothing to show`);
      ex.steps = [];
    } else {
      ex.steps.forEach((s, k) => {
        if (!s || typeof s.cmd !== "string" || !s.cmd.trim()) fail(`${w}: step ${k + 1} has no cmd`);
      });
    }
    ex.dir = dirOf(ex);
    ex.summary = ex.summary ? T(ex.summary, `${w} summary`) : null;
    ex.notes = ex.notes ? T(ex.notes, `${w} notes`) : null;
    ex.files = [ex.source, ...(ex.also || [])].filter(Boolean);
    ex.files.forEach((f) => {
      if (!courseFile(f)) fail(`${w}: no ${f} in ${COURSE_DIRS.join(", ")}`);
    });
    if (ex.dir && !ex.manual) {
      // the start directory must exist in the image's course tree
      const base = courseFile(ex.files[0] || "");
      if (base && !ex.files.some((f) => !posix.relative(ex.dir, f).startsWith(".."))) {
        warnings.push(`${w}: dir "${ex.dir}" is not the directory of its files`);
      }
    }
    for (const e of [ex.expect].flat().filter(Boolean)) {
      if (typeof e !== "string") fail(`${w}: expect entries must be strings`);
    }
  });
  if (!cls.examples.length && !cls.analysis) fail(`examples-meta/${cls.id}.json: neither examples nor analysis/${cls.id}.json`);
}

// A chapter whose classes are not written yet is left out (python-lab).
const listed = new Set();
const chapters = chapterDefs
  .filter((c) => c && typeof c.id === "string" && /^[A-Za-z0-9_-]+$/.test(c.id))
  .map((c) => ({ ...c, classes: (c.classes || []).map((id) => allClasses.get(id)).filter((cls) => cls && (cls.examples.length || cls.analysis)) }))
  .filter((c) => c.classes.length);
chapterDefs.forEach((c) => c && (c.classes || []).forEach((id) => listed.add(id)));
for (const id of allClasses.keys()) {
  if (!listed.has(id)) fail(`examples-meta/${id}.json belongs to no chapter in chapters.json`);
}
chapters.forEach((c, i) => {
  c.num = String(i + 1).padStart(2, "0");
  c.nav = c.nav ? T(c.nav, `chapters.json: nav of "${c.id}"`) : { en: c.id, ko: c.id };
  c.title = T(c.title, `chapters.json: title of "${c.id}"`);
  const names = new Set(c.classes.map((cls) => cls.machine || "default"));
  if (names.size > 1) fail(`chapter "${c.id}": its classes use different machine profiles (${[...names].join(", ")}) — a chapter is one machine`);
  c.machineName = [...names][0];
  c.vm = resolveMachine(c.machineName);
  if (!c.vm) {
    fail(`chapter "${c.id}": machine profile "${c.machineName}" is not in site.json machineProfiles`);
    c.vm = { ...machineBase };
  }
});
if (new Set(chapters.map((c) => c.id)).size !== chapters.length) fail("chapters.json: duplicate chapter id");
const classes = chapters.flatMap((c) => c.classes);
const chapterOf = new Map(classes.map((cls) => [cls.id, cls]));

// Machine sanity
for (const c of chapters) {
  const vm = c.vm || {};
  const w = `site.json machine (chapter "${c.id}")`;
  if (vm.display === "screen") {
    if (!vm.screenReady && !vm.readyAfterMs) warnings.push(`${w}: display "screen" without screenReady — the page assumes the guest is up after 20 s`);
  } else {
    if (!vm.ready && !vm.prompt) fail(`${w}: serial display needs "ready" or "prompt"`);
  }
  if (!vm.kernel && !vm.disk && !vm.cdrom && !vm.floppy) fail(`${w}: nothing to boot (kernel, disk, cdrom or floppy)`);
  if (vm.memoryMb != null && !(vm.memoryMb >= 16 && vm.memoryMb <= 4096)) fail(`${w}: memoryMb ${vm.memoryMb}`);
}

// ---------------------------------------------------------------- templates

const CHAPTER_DIR_DEPTH = 1;     // pages live in <chapter>/index.html

function themeCss(theme) {
  const light = {};
  const dark = {};
  for (const [k, v] of Object.entries(theme || {})) {
    if (!/^#[0-9a-fA-F]{3,8}$/.test(String(v))) {
      fail(`site.json theme: ${k} must be a colour like #1f6feb`);
      continue;
    }
    (k.startsWith("dark-") ? dark : light)[k.replace(/^dark-/, "")] = v;
  }
  const decl = (o) => Object.entries(o).map(([k, v]) => `--${k.replace(/[A-Z]/g, (c) => "-" + c.toLowerCase())}: ${v};`).join(" ");
  if (!decl(light) && !decl(dark)) return "";
  return `<style>:root{${decl(light)}}${decl(dark) ? `@media (prefers-color-scheme: dark){:root{${decl(dark)}}}` : ""}</style>`;
}

function topbar(root, current) {
  const here = chapters.find((c) => c.id === current);
  const firstLang = LANGS[0];
  return `  <div class="topbar">
    <div class="topbar-inner">
      <a class="brand" href="${root}index.html"><span class="logo" aria-hidden="true">${LOGO}</span><span>${esc(SITE)}</span></a>
      <details class="toc">
        <summary>${here
          ? `<span class="toc-num">${here.num}</span>${both(here.title)}`
          : bothText("Chapters", "목차")}<span class="toc-caret" aria-hidden="true">▾</span></summary>
        <ol class="toc-menu">
${chapters
  .map((c) => `          <li><a href="${root}${c.id}/index.html"${c.id === current ? ' aria-current="page"' : ""}><span class="toc-num">${c.num}</span>${both(c.title)}</a></li>`)
  .join("\n")}
${site.playground ? `          <li class="toc-extra"><a href="${root}playground.html"${current === "playground" ? ' aria-current="page"' : ""}><span class="toc-num">&gt;_</span>${bothText("Playground", "자유 실습")}</a></li>` : ""}
        </ol>
      </details>
      <details class="toc src-toc" id="srctoc">
        <summary>${both(site.source && site.source.label ? site.source.label : { en: "Source", ko: "소스 분석" })}<span class="toc-caret" aria-hidden="true">▾</span></summary>
        <div class="toc-menu src-menu">
          <input id="src-search" type="search" placeholder="${escAttr(one({ en: "Search symbols or files (e.g. do_fork, fork.c)", ko: "심볼·파일 검색 (예: do_fork, fork.c)" }))}" autocomplete="off" spellcheck="false" aria-label="${escAttr(one({ en: "Search source", ko: "소스 검색" }))}">
          <ol id="src-menu"></ol>
        </div>
      </details>
      <nav class="chapnav" aria-label="${escAttr(one({ en: "Chapters", ko: "장 바로가기" }))}">
${chapters
  .map((c) => `        <a href="${root}${c.id}/index.html"${c.id === current ? ' aria-current="page"' : ""} title="${escAttr(one(c.title))}">${both(c.nav)}</a>`)
  .join("\n")}
      </nav>
${LANGS.length > 1 ? `      <div class="lang-switch" role="group" aria-label="Language / 언어">
        <button type="button" data-set-lang="en" aria-pressed="true">EN</button><button type="button" data-set-lang="ko" aria-pressed="false">한국어</button>
      </div>` : ""}
    </div>
  </div>`;
}

const viewer = () => `  <div id="code-modal" hidden>
    <div class="code-win" role="dialog" aria-modal="true" aria-label="${escAttr(one({ en: "Source viewer", ko: "소스 뷰어" }))}">
      <div class="term-bar">
        <span class="dots"><i></i><i></i><i></i></span>
        <span id="code-title">${esc(SRC_ROOT)}/</span>
        <span id="code-meta"></span>
        <button id="code-close" class="ghost-btn" type="button" aria-label="${escAttr(one({ en: "Close", ko: "닫기" }))}">✕ ${esc(one({ en: "Close", ko: "닫기" }))}</button>
      </div>
      <div class="code-main">
        <div id="code-scroll"><pre id="code-body"></pre></div>
        <aside id="sym-panel" hidden>
          <header><b id="sym-name"></b><button id="sym-close" class="ghost-btn" type="button" aria-label="${escAttr(one({ en: "Close", ko: "닫기" }))}">✕</button></header>
          <div id="sym-body"></div>
        </aside>
      </div>
    </div>
  </div>`;

// title: { en, ko } plain text.  vm: the page's machine (with dir), or null for pages without a machine.
function layout({ title, root, vm, current, body, withLab, extraHead = "", extraBody = "" }) {
  const serial = vm && vm.display !== "screen";
  const withViewer = !!vm || !!site.source;
  const full = (s) => (s === SITE ? SITE : `${s} · ${SITE}`);
  const scripts = withLab
    ? `${serial ? `  <link rel="stylesheet" href="${root}vendor/xterm/xterm.css">
  <script src="${root}vendor/xterm/xterm.js"></script>
` : ""}  <script src="${root}build/libv86.js"></script>
  <script src="${root}js/vm.js"></script>
` : "";
  const tail = `${withLab ? `  <script src="${root}js/lab.js"></script>\n` : ""}${withViewer ? `  <script src="${root}js/codeview.js"></script>\n` : ""}`;
  const favicon = site.favicon || "data:image/svg+xml,%3Csvg xmlns='http://www.w3.org/2000/svg' viewBox='0 0 32 32'%3E%3Crect width='32' height='32' rx='7' fill='%23306998'/%3E%3Ctext x='5' y='22' font-family='monospace' font-size='16' font-weight='700' fill='%23ffd43b'%3E%3E_%3C/text%3E%3C/svg%3E";
  return `<!DOCTYPE html>
<html lang="${escAttr(LANGS[0])}" data-lang="${escAttr(LANGS[0])}" data-langs="${escAttr(LANGS.join(","))}" data-lang-key="${escAttr(LANG_KEY)}" data-title-en="${escAttr(full(title.en))}" data-title-ko="${escAttr(full(title.ko))}">
<head>
  <meta charset="UTF-8">
  <meta name="viewport" content="width=device-width, initial-scale=1">
  <title>${esc(full(title[LANGS[0]] ?? title.ko))}</title>
  <link rel="icon" href="${favicon}">
  <script src="${root}js/lang.js"></script>
  <link rel="stylesheet" href="${root}css/style.css">
${themeCss(site.theme)}
${scripts}${extraHead ? extraHead + "\n" : ""}</head>
<body data-root="${escAttr(root)}" data-site="${escAttr(JSON.stringify({ sourceRoot: SRC_ROOT, langs: LANGS }))}"${vm ? ` data-vm="${escAttr(JSON.stringify(vm))}"` : ""}>
${topbar(root, current)}
  <div class="page">
${body}
  </div>
${withViewer ? viewer() : ""}
${extraBody ? extraBody + "\n" : ""}${tail}</body>
</html>
`;
}

const HINT = site.hint ? T(site.hint, "site.json hint") : null;
function machine(vm, hint) {
  const serial = vm.display !== "screen";
  const exchange = vm.filesystem && vm.exchange !== false;
  return `    <section class="machine">
      <div class="toolbar">
        <button id="reset" type="button">${bothText("Reboot", "재부팅")}</button>
${exchange ? `        <label class="upload">${bothText("Upload files", "파일 올리기")}<input id="upload" type="file" multiple hidden></label>
        <form id="download-form" class="download">
          <input id="download-name" type="text" placeholder="/mnt/host/file name" aria-label="File to download (in /mnt/host)" spellcheck="false" autocomplete="off">
          <button type="submit">${bothText("Download", "받기")}</button>
        </form>
` : ""}        <span id="status" role="status">${bothText("Loading…", "준비 중…")}</span>
      </div>
      <div class="term-window">
        <div class="term-bar" aria-hidden="true"><span class="dots"><i></i><i></i><i></i></span><span>${esc(vm.termBar || SITE)}</span></div>
${serial
    ? `        <div class="terminal-wrap"><div id="terminal"></div></div>`
    : `        <div class="terminal-wrap screen"><div id="screen_container" tabindex="0" role="application" aria-label="${escAttr(one({ en: "Virtual machine screen — click, then type", ko: "가상 머신 화면 — 클릭한 뒤 입력하세요" }))}"></div></div>`}
      </div>
${HINT ? `      <div class="hint">${bothHtml(HINT)}</div>\n` : ""}${hint ? `      <div class="hint">${bothHtml(hint)}</div>\n` : ""}    </section>`;
}

const DEFAULT_SLOW = {
  en: "This one takes a while inside the emulator. Wait until the prompt comes back.",
  ko: "에뮬레이터 안에서 오래 걸리는 예제입니다. 프롬프트가 다시 나올 때까지 기다리세요.",
};
const MANUAL_NOTE = {
  en: "Some steps need your own typing. Click the terminal and type (stop: <kbd>Ctrl</kbd>+<kbd>C</kbd>).",
  ko: "직접 입력해야 하는 단계가 있습니다. 터미널을 클릭한 뒤 입력하세요 (중단: <kbd>Ctrl</kbd>+<kbd>C</kbd>).",
};
const MANUAL_NOTE_SCREEN = {
  en: "Some steps need your own typing. Click the screen and type.",
  ko: "직접 입력해야 하는 단계가 있습니다. 화면을 클릭한 뒤 입력하세요.",
};

// steps: [{ cmd, note: { en, ko } | null }]
function stepsHtml(steps) {
  return `<ol class="steps">
${steps
  .map((s) => `        <li>
          <div class="cmd"><button type="button" data-cmd="${escAttr(s.cmd)}" title="Run in the terminal / 터미널에서 실행" aria-label="Run: ${escAttr(s.cmd)}">▶</button><code>${esc(s.cmd)}</code></div>
${s.note ? `          <p>${both(s.note)}</p>\n` : ""}        </li>`)
  .join("\n")}
      </ol>`;
}

// A source file shown under an example.  guestPath: the file in the guest
// (js/lab.js redraws the listing when it is edited there, on 9p guests).
function sourceHtml(name, text, open, guestPath) {
  const lines = text.replace(/\n$/, "").split("\n");
  return `    <details class="source"${open ? " open" : ""}${guestPath ? ` data-path="${escAttr(guestPath)}"` : ""}>
      <summary>${esc(name)} <span class="muted src-lines" data-lines="${lines.length}">${bothText(`${lines.length} lines`, `${lines.length}줄`)}</span><span class="src-edited" hidden>${bothText("edited in the terminal", "터미널에서 수정됨")}</span></summary>
      <pre class="code"><code>${lines.map((l) => `<span class="ln">${esc(l) || " "}</span>`).join("\n")}</code></pre>
    </details>`;
}

// Files shown under an example: its source, then "also" (path relative to the
// start directory when it is below it, otherwise relative to the home).
function shownName(rel, dir) {
  if (!dir) return rel;
  const r = posix.relative(dir, rel);
  return r.startsWith("..") ? rel : r;
}

const callout = (v) => `      <div class="callout">${bothHtml(v)}</div>\n`;

// Example ids within a chapter page (#ex=<id>): the slug, or class-slug when
// two sessions use the same name.
function exampleIds(chapter) {
  const all = chapter.classes.flatMap((cls) => cls.examples.map((ex) => ({ cls, ex, slug: slugOf(ex) })));
  const count = {};
  all.forEach((e) => { count[e.slug] = (count[e.slug] || 0) + 1; });
  all.forEach((e) => { e.id = count[e.slug] > 1 ? `${e.cls.id}-${e.slug}` : e.slug; });
  return all;
}

function examplePanel(vm, { cls, ex, id }, first) {
  const dir = ex.dir;
  const steps = ex.steps.map((s) => ({ cmd: s.cmd, note: s.note ? txt(s.note) : null }));
  const manualNote = vm && vm.display === "screen" ? MANUAL_NOTE_SCREEN : MANUAL_NOTE;
  const slow = ex.slow ? (site.slowNote ? txt(site.slowNote) : DEFAULT_SLOW) : null;
  const panel = `      <section class="ex-panel" data-ex="${escAttr(id)}" data-dir="${escAttr(dir)}"${first ? "" : " hidden"}>
        <h2>${esc(ex.name)}${dir ? ` <span class="muted">~/${esc(dir)}</span>` : ""}</h2>
${ex.summary ? `        <p>${both(ex.summary)}</p>\n` : ""}        <h3>${bothText("Steps", "실행 순서")}</h3>
        ${stepsHtml(steps)}
${ex.manual && manualNote ? callout(manualNote) : ""}${slow ? callout(slow) : ""}${ex.notes ? `      <p class="callout">${both(ex.notes)}</p>\n` : ""}      </section>`;
  const sources = ex.files.length
    ? `    <div class="ex-sources" data-ex="${escAttr(id)}"${first ? "" : " hidden"}>
${ex.files.map((f, k) => sourceHtml(shownName(f, dir), read(courseFile(f)), k === 0, ex.guestPath || (vm && vm.home ? `${vm.home}/${f}` : null))).join("\n")}
    </div>`
    : "";
  return { panel, sources };
}

function readHtml(item, n) {
  const lines = read(posix.join(SRC_ROOT, item.file)).split("\n").slice(item.from - 1, item.to);
  const range = item.from === item.to ? `${item.from}` : `${item.from}–${item.to}`;
  const rows = lines.map((l, i) => `<span class="ln" data-n="${item.from + i}">${esc(l) || " "}</span>`).join("\n");
  return `      <article class="read">
        <div class="read-head">
          <span class="read-n">${n + 1}</span>
          <h3>${both(item.title)}</h3>
          <a class="read-where" href="#src=${escAttr(`${item.file}:${item.from}`)}" title="${escAttr(one({ en: "Open in the source viewer", ko: "소스 뷰어에서 열기" }))}"><code>${esc(item.file)}</code> ${range} ↗</a>
${item.symbols && item.symbols.length ? `          <span class="read-syms">${item.symbols.map((s) => `<a href="#sym=${escAttr(s)}"><code>${esc(s)}</code></a>`).join("")}</span>\n` : ""}        </div>
${item.text ? `        <div class="read-text">${bothHtml(item.text)}</div>\n` : ""}        <details class="read-excerpt"${item.open === false ? "" : " open"}>
          <summary>${bothText(`Excerpt ${range}`, `원본 발췌 ${range}`)} · ${bothText(`${lines.length} lines`, `${lines.length}줄`)}</summary>
          <pre class="code excerpt" data-src="${escAttr(item.file)}" data-from="${item.from}" data-to="${item.to}"><code>${rows}</code></pre>
        </details>
      </article>`;
}

function analysisSection(cls) {
  const a = cls.analysis;
  return `    <section class="analysis" id="analysis-${esc(cls.id)}">
      <h2>${both(a.title)}</h2>
${a.intro ? `      <div class="analysis-intro">${bothHtml(a.intro)}</div>\n` : ""}${a.reading.map((item, i) => readHtml(item, i)).join("\n")}
    </section>`;
}

// The one-line summary of a single-class chapter, shortened for a card.
function summary0(chapter) {
  const cut = (t) => {
    const first = t.split(/(?<=[.!?。])\s|(?<=다\.)\s/)[0];
    return first.length > 160 ? first.slice(0, 157) + "…" : first;
  };
  const s = chapter.classes[0].summary;
  return { en: cut(s.en), ko: cut(s.ko) };
}

const filesOf = (chapter) => {
  const seen = new Set();
  const out = [];
  for (const cls of chapter.classes) {
    for (const item of (cls.analysis ? cls.analysis.reading : [])) {
      if (!seen.has(item.file)) {
        seen.add(item.file);
        out.push(item.file);
      }
    }
  }
  return out;
};
const shortName = (p) => p.split("/").slice(-2).join("/");

// ---------------------------------------------------------------- write

// Pages are collected first and written only when every check passed.
const outbox = new Map();
function write(rel, content) {
  outbox.set(rel, content);
}
function flush() {
  for (const [rel, content] of outbox) {
    const file = path.join(ROOT, rel);
    fs.mkdirSync(path.dirname(file), { recursive: true });
    fs.writeFileSync(file, content);
  }
  return outbox.size;
}

function generate() {
  let exampleTotal = 0;
  let readTotal = 0;

  for (const chapter of chapters) {
    const entries = exampleIds(chapter);
    exampleTotal += entries.length;
    const single = chapter.classes.length === 1;
    const built = entries.map((e, i) => ({ ...e, ...examplePanel(chapter.vm, e, i === 0) }));
    // Links between examples in the notes (<a href="name.html">) pick the example.
    const linkExamples = (html, cls) =>
      html.replace(/href="([A-Za-z0-9_.-]+)\.html"/g, (m, slug) => {
        const e = entries.find((x) => x.slug === slug && x.cls === cls) || entries.find((x) => x.slug === slug);
        return e ? `href="#ex=${e.id}"` : m;
      });

    const first = entries[0];
    const vm = { ...chapter.vm, dir: first ? first.ex.dir : "" };
    const at = chapters.indexOf(chapter);
    const prev = chapters[at - 1];
    const next = chapters[at + 1];
    const pagerLink = (c, dir) => (c
      ? `<a class="${dir}" href="../${c.id}/index.html" title="${escAttr(one(c.title))}">${dir === "prev" ? "← " : ""}${c.num} ${both(c.nav)}${dir === "next" ? " →" : ""}</a>`
      : "<span></span>");
    const counts = {
      en: `${single ? "" : `${chapter.classes.length} parts · `}${entries.length} example${entries.length === 1 ? "" : "s"}`,
      ko: `${single ? "" : `${chapter.classes.length}부분 · `}예제 ${entries.length}개`,
    };
    const notesOf = (cls) => (LANGS.length > 1 ? cls.notes.en || cls.notes.ko : cls.notes[LANGS[0]] || cls.notes.ko || cls.notes.en);
    const hasNotes = chapter.classes.some((cls) => notesOf(cls));
    const hasAnalysis = chapter.classes.some((cls) => cls.analysis);
    readTotal += chapter.classes.reduce((n, cls) => n + (cls.analysis ? cls.analysis.reading.length : 0), 0);
    const jump = [
      hasAnalysis ? `<a href="#analysis-${esc(chapter.classes.find((cls) => cls.analysis).id)}">${bothText("Source analysis ↓", "소스 분석 ↓")}</a>` : "",
      hasNotes ? `<a href="#notes-${esc(chapter.classes.find((cls) => notesOf(cls)).id)}">${bothText("Lecture notes ↓", "강의 내용 ↓")}</a>` : "",
    ].filter(Boolean).join(" · ");

    const intro = single
      ? `<div class="lead"><p>${both(chapter.classes[0].summary)}${jump ? ` <span class="muted">·</span> ${jump}` : ""}</p></div>`
      : `    <ul class="sessions">
${chapter.classes
  .map((cls) => `      <li><a href="${notesOf(cls) ? `#notes-${esc(cls.id)}` : cls.analysis ? `#analysis-${esc(cls.id)}` : "#"}"><strong>${both(cls.title)}</strong><span class="sess-sum">${both(cls.summary)}</span></a>
        <p class="sess-links">${cls.analysis ? `<a href="#analysis-${esc(cls.id)}">${bothText("Source analysis ↓", "소스 분석 ↓")}</a>` : ""}${notesOf(cls) ? `<a href="#notes-${esc(cls.id)}">${bothText("Lecture notes ↓", "강의 내용 ↓")}</a>` : ""}</p></li>`)
  .join("\n")}
    </ul>`;

    const picker = chapter.classes
      .map((cls) => `      <div class="ex-group">
${single ? "" : `        <h3>${both(cls.title)}</h3>\n`}        <div class="ex-buttons">
${entries
  .filter((e) => e.cls === cls)
  .map((e) => `          <button type="button" data-pick="${escAttr(e.id)}" aria-pressed="${e === entries[0]}">${esc(e.ex.name)}</button>`)
  .join("\n")}
        </div>
      </div>`)
      .join("\n");

    const notes = chapter.classes
      .filter((cls) => notesOf(cls))
      .map((cls) => `    <article class="notes" id="notes-${esc(cls.id)}">
      <h2 class="notes-title">${both(cls.title)}</h2>
${LANGS.length > 1
      ? `<div lang="en">\n${linkExamples(cls.notes.en || cls.notes.ko, cls)}\n</div>\n<div lang="ko">\n${linkExamples(cls.notes.ko, cls)}\n</div>`
      : linkExamples(notesOf(cls), cls)}
    </article>`)
      .join("\n");

    const commonHint = {
      en: `One machine for the whole page: choosing another example runs <code>cd</code> to its directory in the same terminal, and the files you changed stay as they are (Reboot to start over).${vm.display === "screen" ? " Click the screen to give it focus before typing." : ""}`,
      ko: `이 페이지의 예제는 모두 한 가상 머신에서 실행합니다. 다른 예제를 고르면 같은 머신에서 그 디렉터리로 이동하며, 고친 파일은 그대로 남습니다 (처음 상태로 돌리려면 재부팅).${vm.display === "screen" ? " 입력하기 전에 화면을 클릭해 포커스를 주세요." : ""}`,
    };

    write(
      `${chapter.id}/index.html`,
      layout({
        title: chapter.title,
        root: "../",
        vm,
        withLab: true,
        current: chapter.id,
        body: `  <header class="page-head">
    <div class="page-head-top">
      <span class="eyebrow">${bothText(`Chapter ${chapter.num} · ${counts.en}`, `${chapter.num}장 · ${counts.ko}`)}</span>
      <nav class="pager" aria-label="Previous and next chapter / 이전·다음 장">${pagerLink(prev, "prev")}${pagerLink(next, "next")}</nav>
    </div>
    <h1>${both(chapter.title)}</h1>
    ${intro}
  </header>
  <main>
${machine(vm, { en: `All example code is under the machine's home directory. ${commonHint.en}`, ko: `예제 코드는 모두 가상 머신의 홈 디렉터리에 있습니다. ${commonHint.ko}` })}
    <aside class="guide">
${entries.length ? `      <nav class="ex-picker" aria-label="Examples / 예제">
        <h2>${bothText("Examples", "예제")}</h2>
${picker}
      </nav>` : ""}
${built.map((b) => b.panel).join("\n")}
${entries.length ? "" : `      <p class="muted">${bothText("This chapter has no runnable example: read the source analysis below.", "이 장에는 실행 예제가 없습니다. 아래 소스 분석을 읽으세요.")}</p>`}
    </aside>
  </main>
${built.some((b) => b.sources) ? `  <section class="sources">
    <h2>${bothText("Source", "소스")}</h2>
${built.map((b) => b.sources).filter(Boolean).join("\n")}
  </section>` : ""}
${chapter.classes.filter((cls) => cls.analysis).map(analysisSection).join("\n")}
${notes}`,
      }),
    );
  }

  // ---------------------------------------------------------------- playground

  if (site.playground) {
    const pg = site.playground;
    const vm = { ...(resolveMachine(pg.machine || "default") || machineBase), dir: pg.dir || "" };
    if (!vm.kernel && !vm.disk && !vm.cdrom && !vm.floppy) fail('site.json playground: nothing to boot (site.json has no "machine")');
    const groups = (pg.groups || []).map((g) => ({
      title: T(g.title, "site.json playground groups title"),
      summary: g.summary ? txt(g.summary) : null,
      steps: (g.steps || []).map((s) => ({ cmd: s.cmd, note: s.note ? txt(s.note) : null })),
    }));
    const sources = (pg.sources || []).map((f, i) => {
      if (!courseFile(f)) fail(`site.json playground: no ${f} in ${COURSE_DIRS.join(", ")}`);
      return sourceHtml(f, courseFile(f) ? read(courseFile(f)) : "", i === 0, vm.home ? `${vm.home}/${f}` : null);
    });
    write(
      "playground.html",
      layout({
        title: T(pg.title, "site.json playground title"),
        root: "",
        vm,
        withLab: true,
        current: "playground",
        body: `  <header class="page-head">
    <h1>${both(pg.title)}</h1>
${pg.lead ? `    <div class="lead">${bothHtml(txt(pg.lead))}</div>\n` : ""}  </header>
  <main>
${machine(vm, pg.hint ? T(pg.hint, "site.json playground hint") : null)}
    <aside class="guide">
${groups
  .map((g, i) => `      <details${i === 0 ? " open" : ""}>
        <summary>${both(g.title)}</summary>
${g.summary ? `        <p>${both(g.summary)}</p>\n` : ""}        ${stepsHtml(g.steps)}
      </details>`)
  .join("\n")}
${pg.callout ? callout(T(pg.callout, "site.json playground callout")) : ""}    </aside>
  </main>
${sources.length ? `  <section class="sources">
    <h2>${bothText("Example source", "예제 소스")}</h2>
${sources.join("\n")}
  </section>` : ""}`,
      }),
    );
  }

  // ---------------------------------------------------------------- hub

  const hero = site.heroTerm || {};
  const heroLines = (hero.lines || []).map((l) => {
    const out = (l.out || []).map(esc).join("\n");
    return l.cmd ? `<span class="p">${esc(hero.host || SITE)}:~$</span> ${esc(l.cmd)}${out ? `\n${out}` : ""}` : `<span class="p">${esc(hero.host || SITE)}:~$</span> <span class="cursor"> </span>`;
  });
  const heroPre = [...heroLines];
  if (!heroLines.some((l) => l.includes('class="cursor"'))) heroPre.push(`<span class="p">${esc(hero.host || SITE)}:~$</span> <span class="cursor"> </span>`);
  const howto = site.howto && site.howto.length
    ? site.howto
    : [
        { title: { en: "Pick a chapter", ko: "장 고르기" }, text: { en: "Use the chapter menu at the top of every page, or the cards below.", ko: "모든 페이지 맨 위의 장 메뉴나 아래 카드를 누릅니다." } },
        { title: { en: "Choose an example", ko: "예제 고르기" }, text: { en: "All of the chapter's examples share one machine; switching just changes directory.", ko: "그 장의 예제는 한 머신을 같이 씁니다. 바꾸면 디렉터리만 옮겨 갑니다." } },
        { title: { en: "Press ▶", ko: "▶ 누르기" }, text: { en: "Each step's command is typed into the terminal. Read the real source under “Source analysis” — click any identifier for its definitions and uses.", ko: "단계마다 명령이 터미널에 입력됩니다. “소스 분석”에서 실제 소스를 읽을 수 있습니다 — 식별자를 누르면 정의·사용 위치가 열립니다." } },
      ];
  const hubVm = site.hubMachine === false ? null : (chapters[0] ? { ...chapters[0].vm, dir: "" } : null);
  const totalFiles = srcIndex ? srcIndex.count : new Set(chapters.flatMap(filesOf)).size;
  const stats = {
    en: `${chapters.length} chapter${chapters.length === 1 ? "" : "s"} · ${exampleTotal} example${exampleTotal === 1 ? "" : "s"} · ${totalFiles} source files`,
    ko: `${chapters.length}장 · 예제 ${exampleTotal}개 · 소스 파일 ${totalFiles}개`,
  };
  write(
    "index.html",
    layout({
      title: { en: SITE, ko: SITE },
      root: "",
      vm: site.hubMachine === false ? null : hubVm,
      withLab: site.hubMachine === true,
      current: "home",
      body: `  <header class="hero">
    <div class="hero-text">
      <p class="eyebrow">${both(T(site.eyebrow, "site.json eyebrow"))}</p>
      <h1>${both(T(site.headline, "site.json headline"))}</h1>
      <div class="lead">${bothHtml(T(site.lead, "site.json lead"))}</div>
      <div class="hero-actions">
        <a class="btn primary" href="#chapters">${bothText("Browse the chapters", "목차 보기")}</a>
${site.playground ? `        <a class="btn" href="playground.html">${bothText("Open the playground", "자유 실습 열기")}</a>\n` : ""}      </div>
      <p class="hero-stats">${both(stats)}</p>
    </div>
    <div class="hero-term" aria-hidden="true">
      <div class="term-bar"><span class="dots"><i></i><i></i><i></i></span><span>${esc(hero.host || SITE)}</span></div>
      <pre>${heroPre.join("\n")}</pre>
    </div>
  </header>

  <section class="howto" aria-label="How to use / 사용법">
    <ol>
${howto
  .map((h, i) => `      <li><span class="n">${i + 1}</span><div><strong>${both(T(h.title, `site.json howto[${i}].title`))}</strong><div class="howto-text">${bothHtml(T(h.text, `site.json howto[${i}].text`))}</div></div></li>`)
  .join("\n")}
    </ol>
${site.tip ? `    <div class="tip">${bothHtml(T(site.tip, "site.json tip"))}</div>\n` : ""}  </section>

  <main class="list" id="chapters">
    <div class="chapter-grid">
${chapters
  .map((chapter) => {
    const entries = exampleIds(chapter);
    const single = chapter.classes.length === 1;
    const files = filesOf(chapter);
    const shown = files.slice(0, 6);
    return `      <article class="chapter-card">
        <a class="chapter-card-head" href="${chapter.id}/index.html">
          <span class="ch-num">${chapter.num}</span>
          <span class="ch-name">${both(chapter.title)}<small>${both({ en: `${entries.length} example${entries.length === 1 ? "" : "s"}`, ko: `예제 ${entries.length}개` })}</small></span>
          <span class="ch-go" aria-hidden="true">→</span>
        </a>
${single ? `        <p class="ch-sum">${both(summary0(chapter))}</p>`
    : `        <ul class="ch-parts">
${chapter.classes.map((cls) => `          <li>${both(cls.title)}</li>`).join("\n")}
        </ul>`}        <ul class="chips">
${entries.map((e) => `          <li><a href="${chapter.id}/index.html#ex=${escAttr(e.id)}">${esc(e.ex.name)}</a></li>`).join("\n")}
        </ul>
${shown.length ? `        <ul class="chips src" aria-label="${escAttr(one({ en: "Source files read in this chapter", ko: "이 장이 읽는 소스" }))}">
${shown.map((f) => `          <li><a href="#src=${escAttr(f)}" title="${escAttr(f)}">${esc(shortName(f))}</a></li>`).join("\n")}${files.length > shown.length ? `          <li><a href="${chapter.id}/index.html#analysis-${escAttr(chapter.classes.find((cls) => cls.analysis).id)}">+${files.length - shown.length}</a></li>` : ""}
        </ul>` : ""}
        <p class="ch-short"><code>${chapter.id}/</code></p>
      </article>`;
  })
  .join("\n")}
${site.playground ? `      <article class="chapter-card special">
        <a class="chapter-card-head" href="playground.html">
          <span class="ch-num">&gt;_</span>
          <span class="ch-name">${both(site.playground.title)}<small>${bothText("free practice", "자유 실습")}</small></span>
          <span class="ch-go" aria-hidden="true">→</span>
        </a>
        <p class="ch-sum">${site.playground.lead ? both(site.playground.lead) : ""}</p>
      </article>` : ""}
    </div>
  </main>`,
    }),
  );

  // ---------------------------------------------------------------- redirects

  for (const r of site.redirects || []) {
    const from = String(r.from || "");
    const hashAt = String(r.to || "").indexOf("#");
    const target = hashAt === -1 ? String(r.to || "") : String(r.to).slice(0, hashAt);
    const hash = hashAt === -1 ? "" : String(r.to).slice(hashAt);
    const href = posix.relative(posix.dirname(from), target) + hash;
    write(from, `<!DOCTYPE html>
<html lang="${escAttr(LANGS[0])}">
<head>
  <meta charset="UTF-8">
  <meta name="robots" content="noindex">
  <title>${esc(SITE)}</title>
  <meta http-equiv="refresh" content="0; url=${escAttr(href)}">
  <link rel="canonical" href="${escAttr(href)}">
</head>
<body>
  <p>${esc(one({ en: "This page moved to", ko: "이 주소는 아래로 옮겨졌습니다" }))}: <a href="${escAttr(href)}">${escAttr(href)}</a></p>
  <script>location.replace(${JSON.stringify(href)});</script>
</body>
</html>
`);
  }

  return { exampleTotal, readTotal };
}

// ---------------------------------------------------------------- go

if (!exists("site.json")) {
  console.error("site.json not found — run this from a lab-kit site (see lab-kit/README.md)");
  process.exit(2);
}
if (!exists(".nojekyll")) {
  try {
    fs.writeFileSync(path.join(ROOT, ".nojekyll"), "");
  } catch (e) {
    /* read-only? the link check will not need it */
  }
}

if (warnings.length) console.log(`warnings:\n  ${warnings.join("\n  ")}`);
if (problems.length) {
  console.error(`gen-pages: ${problems.length} problem${problems.length === 1 ? "" : "s"} — nothing was written:\n  ${problems.map(esc).slice(0, 200).join("\n  ")}`);
  process.exit(1);
}

let result = { exampleTotal: 0, readTotal: 0 };
try {
  result = generate();
} catch (err) {
  fail(`unexpected error: ${err.stack || err}`);
}
if (problems.length) {
  console.error(`gen-pages: ${problems.length} problem${problems.length === 1 ? "" : "s"} — nothing was written:\n  ${problems.map(esc).slice(0, 200).join("\n  ")}`);
  process.exit(1);
}
const written = flush();

const files = srcIndex ? srcIndex.count : new Set(chapters.flatMap(filesOf)).size;
console.log(
  `generated ${written} pages: ${chapters.length} chapter pages from ${classes.length} classes (${result.exampleTotal} examples, ${result.readTotal} source-analysis items, ${files} source files)${site.playground ? ", playground.html" : ""}, index.html${site.redirects ? `, ${site.redirects.length} redirects` : ""}`,
);

if (!process.argv.includes("--no-check")) {
  const broken = checkPages(ROOT);
  if (broken.length) {
    console.error(`link check: ${broken.length} problem${broken.length === 1 ? "" : "s"}:\n  ${broken.slice(0, 200).join("\n  ")}`);
    process.exit(1);
  }
  console.log("link check: every local link, example id and excerpt resolves");
}
