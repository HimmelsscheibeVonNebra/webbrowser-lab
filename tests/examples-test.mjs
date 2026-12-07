// Runs the steps of every example exactly as a student would: one boot per
// class, each example starting in its directory, each step typed into the
// interactive shell — the machine, profile and directories being those of the
// class's page.
//
//   node tests/examples-test.mjs [class ...]       (VERBOSE=1 shows the console)
//
// An example passes when no step hangs, nothing crashes or is missing, no
// Python Traceback appears (unless "traceback": true), no program dies with a
// signal (unless "crash": true), and every "expect" text (a string or a list;
// all must appear) is printed.  Compiler errors are not failures by
// themselves: examples may show one on purpose and list its code in "expect".
// Examples marked "manual" need typing and are not run; steps marked "manual"
// are skipped.  Full transcripts go to tests/out/<class>.log.
//
//   STEP_TIMEOUT_MS, SLOW_TIMEOUT_MS, BOOT_TIMEOUT_MS   timeouts (default 3, 10, 4 minutes)

import fs from "node:fs";
import path from "node:path";
import { fileURLToPath } from "node:url";
import { bootGuest } from "./guest.mjs";

const root = path.join(path.dirname(fileURLToPath(import.meta.url)), "..");
const metaDir = path.join(root, "examples-meta");
const outDir = path.join(root, "tests", "out");
fs.mkdirSync(outDir, { recursive: true });

const STEP_MS = Number(process.env.STEP_TIMEOUT_MS) || 180_000;
const SLOW_MS = Number(process.env.SLOW_TIMEOUT_MS) || 600_000;

const only = process.argv.slice(2);
if (!fs.existsSync(metaDir)) {
  console.error("no examples-meta/ directory");
  process.exit(2);
}
const classes = fs
  .readdirSync(metaDir)
  .filter((f) => f.endsWith(".json"))
  .map((f) => ({ ...JSON.parse(fs.readFileSync(path.join(metaDir, f), "utf8")), id: f.replace(/\.json$/, "") }))
  .filter((c) => (c.examples || []).length > 0 && (only.length === 0 || only.includes(c.id)))
  .sort((a, b) => a.id.localeCompare(b.id, "en", { numeric: true }));

// A missing command, a shell syntax error, or a crashed program.
const BROKEN = /: not found|syntax error|^(Segmentation fault|Illegal instruction|Bus error|Killed|Aborted|Trace\/BPT trap|Floating point exception)( \(core dumped\))?$/m;
const TRACEBACK = /^Traceback \(most recent call last\):$/m;
// The same without the crash lines (an example that shows a crash on purpose: "crash": true)
const BROKEN_NO_CRASH = /: not found|syntax error/m;
const CRASH = /^(Segmentation fault|Illegal instruction|Bus error|Killed|Aborted)( \(core dumped\))?$/m;
// Colored compiler output: compare plain text.
const plain = (s) => s.replace(/\x1b\[[0-9;?]*[A-Za-z]/g, "");
const clip = (s, n = 160) => (s.length > n ? s.slice(0, n - 1) + "…" : s);

const results = [];

for (const cls of classes) {
  let guest;
  try {
    guest = await bootGuest({ class: cls.id });
  } catch (err) {
    console.log(`BOOT-FAIL ${cls.id}: ${err.message}${err.tail ? `\n  console tail: ${clip(plain(err.tail).trim(), 400)}` : ""}${err.screen ? `\n  screen: ${clip(err.screen.split("\n").slice(-4).join(" | "), 400)}` : ""}`);
    for (const ex of cls.examples) results.push({ id: cls.id, name: ex.name, status: "FAIL", why: "the machine did not boot" });
    continue;
  }
  const home = guest.vm.home || "/home/student";
  let log = `### ${cls.id} (boot ${guest.bootSeconds.toFixed(1)}s, profile ${cls.machine || "default"}, dir "${guest.vm.dir}")\n`;

  for (const ex of cls.examples) {
    const result = { id: cls.id, name: ex.name, status: "PASS", why: "" };
    const dir = ex.dir !== undefined ? ex.dir : ex.source ? path.posix.dirname(ex.source).replace(/^\.$/, "") : "";
    log += `\n===== ${ex.name}${ex.manual ? " (manual)" : ""}  [${home}/${dir}]\n`;

    const present = ex.source
      ? await guest.sh(`cd ${home}/${dir} && test -f ${home}/${ex.source}`, 20_000)
      : await guest.sh(`cd ${home}/${dir}`, 20_000);
    if (present.status !== 0) {
      result.status = "FAIL";
      result.why = `${ex.source || dir || home} missing in the machine`;
    } else if (ex.manual) {
      result.status = "MANUAL";
    } else {
      let combined = "";
      for (const step of ex.steps) {
        if (step.manual) {
          log += `$ ${step.cmd}\n[manual step: skipped]\n`;
          continue;
        }
        const r = await guest.sh(step.cmd, ex.slow ? SLOW_MS : STEP_MS);
        const out = plain(r.out);
        log += `$ ${step.cmd}\n${out}[exit ${r.timedOut ? "TIMEOUT" : r.status}]\n`;
        combined += out;
        if (r.timedOut) {
          result.status = "FAIL";
          result.why = `step hung: ${clip(step.cmd, 100)}`;
          break;
        }
      }
      const broken = combined.match(ex.crash ? BROKEN_NO_CRASH : BROKEN);
      if (result.status === "PASS" && broken) {
        result.status = "FAIL";
        result.why = `output contains "${clip(broken[0], 60)}"`;
      }
      if (result.status === "PASS" && !ex.traceback && TRACEBACK.test(combined)) {
        result.status = "FAIL";
        result.why = "unexpected Python Traceback";
      }
      const missing = [ex.expect ?? []].flat().filter((text) => !combined.includes(text));
      if (result.status === "PASS" && missing.length) {
        result.status = "FAIL";
        result.why = `expected text not found: ${JSON.stringify(clip(missing[0], 80))}`;
      }
      await guest.sh("kill -9 $(jobs -p) 2>/dev/null; wait", 15_000);
    }

    console.log(`${result.status.padEnd(6)} ${cls.id}/${ex.name}${result.why ? "  -- " + result.why : ""}`);
    results.push(result);
  }

  fs.writeFileSync(path.join(outDir, `${cls.id}.log`), log);
  await guest.destroy();
}


const count = (s) => results.filter((r) => r.status === s).length;
console.log(`\n${results.length} examples: ${count("PASS")} passed, ${count("MANUAL")} manual (not run), ${count("FAIL")} failed`);
process.exit(count("FAIL") ? 1 : 0);
