// Prints one digest for the toy browser's sources (everything cargo compiles from):
//   course/toybrowser/src/**, Cargo.toml, Cargo.lock
//
//   node scripts/toy-source-digest.mjs          -> <hex>
//
// scripts/prebuild-toy.mjs stores it in course/toybrowser/target/.source-sha256 after exporting
// the guest-built target/, and scripts/repack-initramfs.py refuses to bake a target/ whose stamp
// does not match the sources. Why: inside the image every file gets the same modification time, so
// cargo cannot notice by itself that a source changed after the prebuild was made.
// The same digest is computed in Python by repack-initramfs.py: keep both in sync
// (sorted POSIX paths; for each file: path + "\n" + bytes).
import path from "node:path";
import fs from "node:fs";
import crypto from "node:crypto";

export const SITE = path.resolve(path.dirname(new URL(import.meta.url).pathname), "..");

export function toySourceDigest(site = SITE) {
  const crate = path.join(site, "course/toybrowser");
  const files = [];
  const walk = (rel) => {
    for (const ent of fs.readdirSync(path.join(crate, rel), { withFileTypes: true })) {
      const r = rel ? `${rel}/${ent.name}` : ent.name;
      if (ent.isDirectory()) walk(r);
      else if (ent.isFile()) files.push(r);
    }
  };
  walk("src");
  files.push("Cargo.toml", "Cargo.lock");
  files.sort();
  const h = crypto.createHash("sha256");
  for (const f of files) {
    h.update(f + "\n");
    h.update(fs.readFileSync(path.join(crate, f)));
  }
  return h.digest("hex");
}

if (process.argv[1] && path.resolve(process.argv[1]) === path.resolve(new URL(import.meta.url).pathname)) {
  console.log(toySourceDigest());
}
