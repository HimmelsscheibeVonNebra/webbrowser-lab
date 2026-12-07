// Boots the site's machine once, reports how long the boot took and runs the
// commands of tests/boot.json:
//
//   [{ "cmd": "gcc --version", "expect": "gcc" }, { "cmd": "uname -r", "expect": ["6.12"] }]
//
//   node tests/boot-test.mjs                 the default machine profile
//   node tests/boot-test.mjs root            a named profile (site.json machineProfiles)
//   node tests/boot-test.mjs class=w03       the profile of a class
//
// VERBOSE=1 shows the guest's console.  "expect" is a string or a list; every
// entry must appear in the command's output (all of it must be printed within
// one command — for interactive programs use tests/examples-test.mjs).

import fs from "node:fs";
import path from "node:path";
import { fileURLToPath } from "node:url";
import { bootGuest } from "./guest.mjs";

const root = path.join(path.dirname(fileURLToPath(import.meta.url)), "..");
const arg = process.argv[2] || "";
const opt = arg.startsWith("class=") ? { class: arg.slice(6) } : { profile: arg || "default" };

const t0 = Date.now();
let guest;
try {
  guest = await bootGuest(opt);
} catch (err) {
  console.error(`boot failed after ${((Date.now() - t0) / 1000).toFixed(1)} s: ${err.message}`);
  if (err.tail) console.error(`console tail:\n${err.tail}`);
  if (err.screen) console.error(`screen:\n${err.screen}`);
  process.exit(1);
}
console.log(`booted in ${guest.bootSeconds.toFixed(1)} s (profile ${guest.vm.profile || opt.profile || "default"}, ${(guest.vm.memoryMb || 256)} MB, display ${guest.vm.display || "serial"})`);

const checksFile = path.join(root, "tests", "boot.json");
const checks = fs.existsSync(checksFile) ? JSON.parse(fs.readFileSync(checksFile, "utf8")) : [];
const plain = (s) => s.replace(/\x1b\[[0-9;?]*[A-Za-z]/g, "").trim();

let failed = 0;
for (const c of checks) {
  const expects = [c.expect ?? []].flat();
  let out;
  if (c.screen) {
    await guest.typeText(c.cmd + "\n");
    await new Promise((r) => setTimeout(r, c.waitMs || 2000));
    out = guest.screenText();
  } else {
    out = plain((await guest.sh(c.cmd, c.timeoutMs || 60_000)).out);
  }
  const missing = expects.filter((e) => !out.includes(e));
  const ok = !missing.length;
  if (missing.length) failed++;
  console.log(`${ok ? "PASS" : "FAIL"} ${c.cmd}${missing.length ? `  -- not printed: ${JSON.stringify(missing[0]).slice(0, 120)}` : ""}`);
  if (process.env.SHOW_OUTPUT || missing.length) console.log(out.split("\n").map((l) => "    " + l).join("\n"));
}
await guest.destroy();
if (checks.length) console.log(`${checks.length - failed}/${checks.length} checks passed`);
process.exit(failed ? 1 : 0);
