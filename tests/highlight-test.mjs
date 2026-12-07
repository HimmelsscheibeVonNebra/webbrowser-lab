// 소스 강조 규칙(js/codeview.js 의 highlight)의 회귀 시험 — 브라우저 없이 Node 에서 돈다.
//
//   node tests/highlight-test.mjs
//
// highlight() 는 줄 하나를 받아 HTML 을 돌려준다. 강조 조각은 자리 표시로 잠시 빼두었다가
// 마지막에 되살리는데, 그 안에 다른 자리 표시가 들어 있어도(문자열 조각이 든 #[…] 속성 줄) 다 돌아와야 하고,
// &lt; &gt; &amp; 는 식별자로 읽히면 안 된다(Rust 의 lt·gt 메서드), 여러 줄 주석의 중간 줄도 내용이 남아야 한다.
import path from "node:path";
import { fileURLToPath, pathToFileURL } from "node:url";

const here = path.dirname(fileURLToPath(import.meta.url));
globalThis.document = { body: { dataset: {} }, getElementById: () => null };
await import(pathToFileURL(path.join(here, "..", "js", "codeview.js")).href);
const { highlight, useIndex } = globalThis.labHighlight;

// lt·gt·amp 가 심볼인 색인(rust-lab 의 실제 상황: PartialOrd 의 메서드)
useIndex({ files: [], symbols: { gt: {}, lt: {}, amp: {}, deref: {}, Deref: {} } });

const STR = (s) => '<span class="c-str">' + s + '</span>';
const KW = (s) => '<span class="c-kw">' + s + '</span>';
const SYM = (s) => '<span class="sym" data-sym="' + s + '">' + s + '</span>';
const COM = (s) => '<span class="c-com">' + s + '</span>';
const PRE = (s) => '<span class="c-pre">' + s + '</span>';
const NUM = (s) => '<span class="c-num">' + s + '</span>';

// 한 줄: [언어, 원본 줄, 기대하는 HTML]
const lines = [
  ["c", "x = a->b && c < d;", "x = a-&gt;b &amp;&amp; c &lt; d;"],
  ["c", '#define GREET "hi <there>"', PRE("#define GREET " + STR('"hi &lt;there&gt;"'))],
  ["c", "/* a < b */ x = 1;", COM("/* a &lt; b */") + " x = " + NUM("1") + ";"],
  ["rust", '#[stable(feature = "deref", since = "1.36.0")]',
    PRE("#[stable(feature = " + STR('"deref"') + ", since = " + STR('"1.36.0"') + ")]")],
  ["rust", "fn deref(&self) -> &str {", KW("fn") + " " + SYM("deref") + "(&amp;" + KW("self") + ") -&gt; &amp;str {"],
  ["rust", "impl<T> PartialOrd for X { fn lt(&self, o: &T) {}",
    KW("impl") + "&lt;T&gt; PartialOrd " + KW("for") + " X { " + KW("fn") + " " + SYM("lt") + "(&amp;" + KW("self") + ", o: &amp;T) {}"],
  ["rust", 'let v: Vec<String> = r#"a<b"#.into();', KW("let") + " v: Vec&lt;String&gt; = " + STR('r#"a&lt;b"#') + ".into();"],
  ["python", 's = "a<b"  # x < y', "s = " + STR('"a&lt;b"') + "  " + COM("# x &lt; y")],
  // 문자열·주석 안의 다른 종류의 시작 표시는 그대로 글자다
  ["c", 'char *p = "/* not a comment"; y = p[1];', KW("char") + " *p = " + STR('"/* not a comment"') + "; y = p[" + NUM("1") + "];"],
  ["c", 'x = 1; // it\'s "fine" /* here', "x = " + NUM("1") + "; " + COM('// it\'s "fine" /* here')],
  ["c", '/* it\'s "a" */ z;', COM('/* it\'s "a" */') + " z;"],
  ["c", 'auto re = R"("/*")" + x;', KW("auto") + " re = " + STR('R"("/*")"') + " + x;"],
  ["rust", "fn f<'a>(x: &'a str) { let c = 'x'; }", KW("fn") + " f&lt;'a&gt;(x: &amp;'a str) { " + KW("let") + " c = " + STR("'x'") + "; }"],
  ["rust", 'let s = r#"He said "/* ok */""#; let t = r"a/b";',
    KW("let") + " s = " + STR('r#"He said "/* ok */""#') + "; " + KW("let") + " t = " + STR('r"a/b"') + ";"],
];

// 여러 줄(주석·문자열이 줄을 넘는다): [언어, 원본 줄들, 기대하는 HTML 들] — state 를 줄 사이에 넘긴다.
const blocks = [
  ["c", ["/**", " * do_group_exit - exit a thread group", " * @exit_code: same as for sys_exit", " */", "void do_group_exit(int exit_code)"],
    [COM("/**"), COM(" * do_group_exit - exit a thread group"), COM(" * @exit_code: same as for sys_exit"), COM(" */"),
      KW("void") + " do_group_exit(" + KW("int") + " exit_code)"]],
  ["c", ["/* \"unterminated here", "still comment 'x' and /* too", "*/ code(); // done"],
    [COM('/* "unterminated here'), COM("still comment 'x' and /* too"), COM("*/") + " code(); " + COM("// done")]],
  ["rust", ["/* outer", "   /* nested <comment> */ still outer", " */", "fn f() {}"],
    [COM("/* outer"), COM("   /* nested &lt;comment&gt; */ still outer"), COM(" */"), KW("fn") + " f() {}"]],
  ["python", ['"""doc <text>', "second line", '"""', "def f():", '    """a""" # c'],
    [STR('"""doc &lt;text&gt;'), COM("second line"), STR('"""'), KW("def") + " f():", "    " + STR('"""a"""') + " " + COM("# c")]],
  ["c", ["/* a /* b */", "x = 1;", "y = p[1]; /* then a comment \"with quotes\" */ z = 2;"],
    [COM("/* a /* b */"), "x = " + NUM("1") + ";", "y = p[" + NUM("1") + "]; " + COM("/* then a comment \"with quotes\" */") + " z = " + NUM("2") + ";"]],
];

const leftover = (s) => /[\u0000-\u0008\u000b\u000c\u000e-\u001f\uE000-\uF8FF]/.test(s);
let failed = 0;
const check = (name, got, want) => {
  const ok = JSON.stringify(got) === JSON.stringify(want) && ![].concat(got).some(leftover);
  if (ok) {
    console.log("PASS " + name);
  } else {
    failed++;
    console.log("FAIL " + name + "\n  got  " + JSON.stringify(got) + "\n  want " + JSON.stringify(want));
  }
};
for (const [lang, line, want] of lines) check(lang + " " + JSON.stringify(line), highlight(line, lang, {}), want);
for (const [lang, src, want] of blocks) {
  const state = {};
  check(lang + " " + src.length + " lines (" + src[0] + ")", src.map((l) => highlight(l, lang, state)), want);
}
console.log((lines.length + blocks.length - failed) + "/" + (lines.length + blocks.length) + " highlight checks passed");

// 이 사이트의 분석 발췌(사이트 루트에 analysis/ 가 있을 때만): 분석이 인용하는 원본 파일을 처음부터 끝까지
// 강조해 본다. 태그를 걷고 엔티티를 풀면 모든 줄이 원본과 글자까지 같아야 하고, 주석·문자열이 열린 채로
// 끝나는 파일이 있으면 안 된다(문자열 속의 "/*" 를 주석 시작으로 보면 그 뒤가 전부 주석 색이 된다).
import fs from "node:fs";
const site = path.join(here, "..");
const analysis = path.join(site, "analysis");
if (fs.existsSync(analysis) && fs.existsSync(path.join(site, "src-index.json"))) {
  useIndex(JSON.parse(fs.readFileSync(path.join(site, "src-index.json"), "utf8")));
  const langOf = (f) => (f.endsWith(".rs") ? "rust" : /\.(c|h|cc|cpp|cxx|hpp|hh|hxx)$/.test(f) ? "c" : f.endsWith(".py") ? "python" : "plain");
  const unesc = (s) => s.replace(/<[^>]+>/g, "").replace(/&lt;/g, "<").replace(/&gt;/g, ">").replace(/&amp;/g, "&");
  const files = new Set();
  let items = 0, excerptLines = 0, bad = 0;
  for (const f of fs.readdirSync(analysis).filter((n) => n.endsWith(".json")).sort()) {
    for (const it of JSON.parse(fs.readFileSync(path.join(analysis, f), "utf8")).reading || []) {
      const m = /^(\d+)(?:-(\d+))?$/.exec(String(it.lines));
      if (!m) continue;
      items++;
      excerptLines += +(m[2] || m[1]) - +m[1] + 1;
      files.add(it.file);
    }
  }
  let fileLines = 0, open = 0;
  for (const file of files) {
    const src = fs.readFileSync(path.join(site, "src", file), "utf8").replace(/\t/g, "    ").split("\n");
    const state = {};
    src.forEach((l, n) => {
      const html = highlight(l, langOf(file), state);
      fileLines++;
      if (unesc(html) !== l || leftover(html)) {
        bad++;
        if (bad <= 5) console.log("FAIL " + file + ":" + (n + 1) + "  got " + JSON.stringify(unesc(html).slice(0, 80)) + "  want " + JSON.stringify(l.slice(0, 80)));
      }
    });
    if (state.block || state.py) {
      open++;
      console.log("FAIL " + file + " ends inside an open comment or string");
    }
  }
  console.log("site excerpts: " + items + " items / " + excerptLines + " excerpt lines; " + files.size + " quoted files, " + fileLines +
    " lines highlighted: " + (bad + open) + " problems");
  failed += bad + open;
}
process.exit(failed ? 1 : 0);
