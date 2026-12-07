// Checks the generated pages of a lab-kit site (run at the end of
// scripts/gen-pages.mjs and by tests/pages-test.mjs):
//
//   - every local link, script, stylesheet and image resolves to a file
//   - #ex=<id> names an example of the page it points to
//   - #<id> names an element id of the page it points to
//   - #src=<path>[:<line>] names a file (and line) under src/
//   - #sym=<name> names a symbol of src-index.json
//   - every excerpt (pre.code.excerpt) still quotes the lines of its file
//
// checkPages(root) returns a list of problems ([] = fine).

import fs from "node:fs";
import path from "node:path";

const SKIP_DIRS = new Set([
  ".git", "node_modules", "src", "images", "build", "bios", "vendor", "tests", "scripts",
  "course", "rootfs", "docs", "examples-meta", "analysis", "class-notes",
]);

function walk(dir, depth, out) {
  if (depth > 3) return out;
  for (const e of fs.readdirSync(dir, { withFileTypes: true })) {
    if (e.name.startsWith(".")) continue;
    const p = path.join(dir, e.name);
    if (e.isDirectory()) {
      if (SKIP_DIRS.has(e.name)) continue;
      if (fs.existsSync(path.join(p, "index.html"))) {
        out.push(path.join(p, "index.html"));
      } else {
        walk(p, depth + 1, out);
      }
    } else if (/\.html$/.test(e.name)) {
      out.push(p);
    }
  }
  return out;
}

// the same escaping as scripts/gen-pages.mjs
const esc = (s) => String(s).replace(/&/g, "&amp;").replace(/</g, "&lt;").replace(/>/g, "&gt;").replace(/"/g, "&quot;");

export function checkPages(root) {
  const problems = [];
  const rel = (p) => path.relative(root, p) || ".";
  const pages = walk(root, 0, []).concat(
    fs.existsSync(path.join(root, "index.html")) ? [path.join(root, "index.html")] : [],
  );
  let index = null;
  const indexPath = path.join(root, "src-index.json");
  if (fs.existsSync(indexPath)) {
    try {
      index = JSON.parse(fs.readFileSync(indexPath, "utf8"));
    } catch (e) {
      problems.push(`src-index.json: ${e.message}`);
    }
  }
  const lineCount = new Map();
  const linesOf = (file) => {
    if (!lineCount.has(file)) {
      lineCount.set(file, fs.readFileSync(path.join(root, file), "utf8").split("\n").length);
    }
    return lineCount.get(file);
  };

  for (const page of pages) {
    const html = fs.readFileSync(page, "utf8");
    const where = rel(page);
    const dir = path.dirname(page);
    const ids = new Set();
    for (const m of html.matchAll(/\sid="([^"]+)"/g)) ids.add(m[1]);
    for (const m of html.matchAll(/\sdata-ex="([^"]+)"/g)) ids.add(`ex=${m[1]}`);

    for (const m of html.matchAll(/\s(?:href|src)="([^"]*)"/g)) {
      const url = m[1].replace(/&amp;/g, "&");
      if (/^(https?:|mailto:|data:|javascript:)/.test(url)) continue;
      const hashAt = url.indexOf("#");
      const target = hashAt === -1 ? url : url.slice(0, hashAt);
      const hash = hashAt === -1 ? "" : decodeURIComponent(url.slice(hashAt + 1));
      let file = page;
      if (target) {
        file = path.resolve(dir, target);
        if (!fs.existsSync(file)) {
          if (fs.existsSync(file + ".html")) file += ".html";
          else {
            problems.push(`${where}: broken link "${url}"`);
            continue;
          }
        }
        if (fs.statSync(file).isDirectory()) {
          file = path.join(file, "index.html");
          if (!fs.existsSync(file)) {
            problems.push(`${where}: broken link "${url}" (no index.html)`);
            continue;
          }
        }
      }
      if (!hash || !/\.html$/.test(file)) continue;
      const onPage = file === page ? html : fs.readFileSync(file, "utf8");
      const onIds = new Set();
      if (file !== page) {
        for (const m of onPage.matchAll(/\sid="([^"]+)"/g)) onIds.add(m[1]);
        for (const m of onPage.matchAll(/\sdata-ex="([^"]+)"/g)) onIds.add(`ex=${m[1]}`);
      }
      const known = file === page ? ids : onIds;
      const label = `${where} -> ${rel(file)}#${hash}`;
      if (/^ex=.+/.test(hash)) {
        if (!known.has(hash)) problems.push(`${label}: no such example on that page`);
      } else if (/^src=.+/.test(hash)) {
        const m = hash.match(/^src=(.+?)(?::(\d+))?$/);
        if (m) {
          if (!fs.existsSync(path.join(root, "src", m[1]))) problems.push(`${label}: no such file under src/`);
          else if (m[2] && +m[2] > linesOf(`src/${m[1]}`)) problems.push(`${label}: beyond the end of the file`);
        }
      } else if (/^sym=.+/.test(hash)) {
        const name = hash.slice(4);
        if (index && !index.symbols[name] && !index.symbols[name.replace(/^_+/, "")] && !index.symbols[`_${name}`]) {
          problems.push(`${label}: no such symbol in src-index.json`);
        }
      } else if (!known.has(hash)) {
        problems.push(`${label}: no such id on that page`);
      }
    }

    // excerpts quote their file
    for (const m of html.matchAll(/<pre class="code excerpt" data-src="([^"]+)" data-from="(\d+)" data-to="(\d+)">([\s\S]*?)<\/pre>/g)) {
      const [, file, from, to, rows] = m;
      const full = path.join(root, "src", file);
      if (!fs.existsSync(full)) {
        problems.push(`${where}: excerpt of a missing file ${file}`);
        continue;
      }
      const lines = fs.readFileSync(full, "utf8").split("\n");
      const shown = Array.from(rows.matchAll(/<span class="ln" data-n="(\d+)">([\s\S]*?)<\/span>/g));
      if (shown.length !== +to - +from + 1) {
        problems.push(`${where}: excerpt ${file}:${from}-${to} has ${shown.length} rows`);
        continue;
      }
      shown.forEach(([, n, text]) => {
        if (+n < 1 || +n > lines.length || (esc(lines[+n - 1]) !== text && !(text === " " && lines[+n - 1] === ""))) {
          problems.push(`${where}: excerpt ${file}:${n} differs from the file`);
        }
      });
    }
  }
  return problems;
}
