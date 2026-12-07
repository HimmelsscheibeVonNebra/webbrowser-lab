// Checks the generated pages without a browser: every local link, script,
// stylesheet and image resolves; #ex=<id> names an example of its page; #<id>
// names an element of its page; #src= / #sym= name a file / a symbol; every
// excerpt still quotes the lines of its file.
//
//   node tests/pages-test.mjs

import path from "node:path";
import { fileURLToPath } from "node:url";
import { checkPages } from "../scripts/pages-check.mjs";

const root = path.join(path.dirname(fileURLToPath(import.meta.url)), "..");
const problems = checkPages(root);
if (problems.length) {
  console.error(`pages-test: ${problems.length} problem${problems.length === 1 ? "" : "s"}:\n  ${problems.slice(0, 200).join("\n  ")}`);
  process.exit(1);
}
console.log("pages-test: every local link, example id, symbol and excerpt resolves");
