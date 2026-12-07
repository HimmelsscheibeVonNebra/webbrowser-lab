// Builds the toy browser INSIDE THE GUEST (the same machine as the chapter pages) and exports
// course/toybrowser/target/ so it can be baked into the initramfs (scripts/repack-initramfs.py).
//
//   node scripts/prebuild-toy.mjs [--export course/toybrowser/target] [--test-fresh]
//
// Why: a full compile of the crate takes minutes in the emulator. With the prebuilt target/
// inside the image an unmodified `cargo run` is fresh (~1 s); an edited source recompiles for real.
//
//   1) python3 scripts/repack-initramfs.py          (image with the current sources, no target/)
//   2) node scripts/prebuild-toy.mjs --export course/toybrowser/target --test-fresh
//   3) python3 scripts/repack-initramfs.py          (image with sources + target/)
//
// --test-fresh: give sources the image's fixed mtime (1795600000) and target/ +1000 s, the way the
//               initramfs will have them, run `cargo build` again and report whether it was fresh.
import path from "node:path";
import fs from "node:fs";
import os from "node:os";

const SITE = path.resolve(path.dirname(new URL(import.meta.url).pathname), "..");
const rest = process.argv.slice(2);
const out = rest.includes("--export") ? rest[rest.indexOf("--export") + 1] : null;
const testFresh = rest.includes("--test-fresh");

const { bootGuest } = await import(path.join(SITE, "tests/guest.mjs"));
const guest = await bootGuest({ dir: "toybrowser" });
console.log(`boot ${guest.bootSeconds.toFixed(1)} s`);

const run = async (cmd, ms = 1_800_000) => {
  const t0 = Date.now();
  const r = await guest.sh(cmd, ms);
  const lines = r.out.trim().split("\n").filter((l) => !l.includes("__DONE_") && l.trim());
  console.log(`[${((Date.now() - t0) / 1000).toFixed(1)} s, exit ${r.timedOut ? "TIMEOUT" : r.status}] $ ${cmd}`);
  for (const l of lines.slice(0, 12)) console.log("    " + l);
  return r;
};

await run("cd ~/toybrowser && cargo build 2>&1 | tail -3");
if (testFresh) {
  await run("cd ~/toybrowser && find src Cargo.toml Cargo.lock target -type f -exec touch -d @1795600000 {} + && cargo build 2>&1 | tail -3");
  await run("cd ~/toybrowser && find src Cargo.toml Cargo.lock -type f -exec touch -d @1795600000 {} + && find target -type f -exec touch -d @1795601000 {} + && cargo build 2>&1 | tail -3");
}
if (out) {
  // The guest has no network: the only way out is the 9p share. Write a tarball into it and read
  // it back through the emulator (writes to the share live in the emulator's memory only).
  await run("cd ~/toybrowser && tar czf /mnt/host/target.tgz target && ls -la /mnt/host/target.tgz && find target -type f | wc -l");
  const data = await guest.emulator.read_file("/host/target.tgz");
  const tmp = path.join(os.tmpdir(), `webbrowser-lab-target-${process.pid}.tgz`);
  fs.writeFileSync(tmp, Buffer.from(data));
  fs.mkdirSync(path.dirname(out), { recursive: true });
  fs.rmSync(out, { recursive: true, force: true });
  fs.mkdirSync(out, { recursive: true });
  const { execFileSync } = await import("node:child_process");
  execFileSync("tar", ["xzf", tmp, "-C", path.dirname(out)]);
  fs.rmSync(tmp);
  const n = execFileSync("find", [out, "-type", "f"]).toString().trim().split("\n").length;
  // Stamp the sources these artifacts were built from (checked by repack-initramfs.py).
  const { toySourceDigest } = await import("./toy-source-digest.mjs");
  fs.writeFileSync(path.join(out, ".source-sha256"), toySourceDigest(SITE) + "\n");
  console.log(`exported ${Buffer.from(data).length} bytes (tar.gz) -> ${out} (${n} files)`);
  console.log("next: python3 scripts/repack-initramfs.py");
}
await guest.destroy();
