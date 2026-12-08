#!/usr/bin/env python3
"""Builds images/rootfs.cpio.gz (the initramfs the browser VM boots):

    images/base.cpio.gz        Alpine base: musl, BusyBox, nano
  + rootfs/toolchain-links.tsv  links into the 9p toolchain (rustc, cargo, gcc), as a
                                list: links that point outside the repository break
                                the GitHub Pages build
  + rootfs/generated/         etc/rust-version (the login banner)
  + rootfs/overlay/            the lab's own system files (owned by root)
  + course/                    -> /home/student (owned by student; "target" dirs are skipped)

    python3 scripts/repack-initramfs.py

Run it after changing course/ or rootfs/overlay/.  It needs no Docker and no
root: the cpio archive is written directly, with a fixed modification time, so
the same inputs always give the same image.

Where the pieces come from (read docs/WORKLOG.md): images/base.cpio.gz,
images/bzImage, images/9p/, rootfs/toolchain-links.tsv and rootfs/generated/
were copied unchanged from rust-lab (rust_lang/rust-lab), whose
scripts/build-images.sh made them
from Ubuntu 26.10 i386 packages (rustc 1.97.1) and python-lab's Alpine base.
Rebuilding the toolchain from scratch is rust-lab's build-images.sh, run with
this site's directories; it was NOT re-run for this site.
"""
import gzip, hashlib, os, stat, sys

REPO = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
BASE = sys.argv[1] if len(sys.argv) > 1 else os.path.join(REPO, "images/base.cpio.gz")
DST = os.path.join(REPO, "images/rootfs.cpio.gz")
MTIME = 1795600000                      # fixed: the image does not depend on the clock
EXEC = {"init", "sbin/lab-shell", "usr/local/bin/lab-srcwatch"}   # chmod 755


def entries(data):
    i = 0
    while True:
        assert data[i:i + 6] == b"070701", i
        f = [int(data[i + 6 + 8 * k:i + 14 + 8 * k], 16) for k in range(13)]
        namesize, filesize = f[11], f[6]
        name_start = i + 110
        name = data[name_start:name_start + namesize - 1].decode()
        end_name = (name_start + namesize + 3) & ~3
        end = (end_name + filesize + 3) & ~3
        if name == "TRAILER!!!":
            return
        yield name, f, data[i:end]
        i = end


def header(ino, mode, uid, gid, nlink, mtime, size, name):
    nb = name.encode() + b"\0"
    h = b"070701" + b"".join(b"%08X" % v for v in (ino, mode, uid, gid, nlink, mtime, size, 0, 0, 0, 0, len(nb), 0))
    pad = (-(len(h) + len(nb))) % 4
    return h + nb + b"\0" * pad


def entry(ino, mode, uid, gid, mtime, name, data=b""):
    out = header(ino, mode, uid, gid, 1, mtime, len(data), name) + data
    return out + b"\0" * ((-len(out)) % 4)


def source_digest(crate):
    """Digest of the toy browser's sources; must equal scripts/toy-source-digest.mjs."""
    files = []
    for d, _, names in os.walk(os.path.join(crate, "src")):
        for n in names:
            files.append(os.path.relpath(os.path.join(d, n), crate).replace(os.sep, "/"))
    files += ["Cargo.toml", "Cargo.lock"]
    h = hashlib.sha256()
    for f in sorted(files):
        h.update(f.encode() + b"\n")
        with open(os.path.join(crate, f), "rb") as fh:
            h.update(fh.read())
    return h.hexdigest()


def check_prebuilt_target():
    """course/toybrowser/target/ must have been built from the sources we are packing.

    Inside the image every file gets MTIME, so cargo calls a stale binary "fresh" when the
    sources change after the prebuild. The stamp stops that at repack time."""
    crate = os.path.join(REPO, "course/toybrowser")
    target = os.path.join(crate, "target")
    if not os.path.isdir(target):
        return                      # no prebuilt target: the guest compiles from scratch
    stamp = os.path.join(target, ".source-sha256")
    if not os.path.isfile(stamp):
        sys.exit("repack-initramfs: course/toybrowser/target/.source-sha256 is missing; "
                 "run scripts/prebuild-toy.mjs --export course/toybrowser/target")
    saved = open(stamp).read().strip()
    now = source_digest(crate)
    if saved != now:
        sys.exit("repack-initramfs: course/toybrowser/target was built from OTHER sources "
                 f"(stamp {saved[:12]}…, sources {now[:12]}…). Run:\n"
                 "  node scripts/prebuild-toy.mjs --export course/toybrowser/target --test-fresh\n"
                 "then repack again.")


def main():
    if not os.path.isfile(BASE):
        sys.exit(f"repack-initramfs: no {BASE}")
    check_prebuilt_target()
    generated = os.path.join(REPO, "rootfs/generated")
    if not os.path.isdir(generated):
        sys.exit("rootfs/generated is missing: it holds etc/rust-version (copied from rust-lab)")
    links_file = os.path.join(REPO, "rootfs/toolchain-links.tsv")
    if not os.path.isfile(links_file):
        sys.exit("rootfs/toolchain-links.tsv is missing: it holds the links into the 9p toolchain (copied from rust-lab)")
    with open(links_file, encoding="utf-8") as f:
        links = [line.rstrip("\n").split("\t") for line in f if line.strip() and not line.startswith("#")]
    overlay = os.path.join(REPO, "rootfs/overlay")
    course = os.path.join(REPO, "course")

    base = gzip.decompress(open(BASE, "rb").read())
    replace = {path for path, _ in links}
    for top in (overlay, generated):
        for d, dirs, files in os.walk(top):
            for n in files + [x for x in dirs if os.path.islink(os.path.join(d, x))]:
                replace.add(os.path.relpath(os.path.join(d, n), top))

    out = []
    max_kept = 0
    kept_names = set()      # the kernel does not create parent directories: keep the base's
    kept = dropped = 0
    for name, f, raw in entries(base):
        name2 = name[2:] if name.startswith("./") else name
        if name2.startswith("home/student/") or name2 in replace:
            dropped += 1
            continue
        out.append(raw)
        kept += 1
        kept_names.add(name2)
        max_kept = max(max_kept, f[0])
    ino = max_kept + 1
    added = 0

    def add_tree(src, dst_prefix, uid, gid, skip=None):
        nonlocal ino, added
        if not os.path.isdir(src):
            return
        for d, dirs, files in os.walk(src):
            # symlinks to directories (the toolchain links) are entries, not trees
            files = files + [x for x in dirs if os.path.islink(os.path.join(d, x))]
            dirs[:] = sorted(x for x in dirs if not os.path.islink(os.path.join(d, x)))
            files.sort()
            rel = os.path.relpath(d, src)
            if skip and skip(rel):
                dirs[:] = []
                continue
            dname = dst_prefix if rel == "." else (rel if dst_prefix == "" else f"{dst_prefix}/{rel}")
            if rel != "." and dname not in kept_names:
                kept_names.add(dname)
                out.append(entry(ino, stat.S_IFDIR | 0o755, uid, gid, MTIME, dname))
                ino += 1
                added += 1
            for n in files:
                if n in (".DS_Store", ".gitkeep"):
                    continue
                p = os.path.join(d, n)
                st = os.lstat(p)
                name = n if dname == "" else f"{dname}/{n}"
                if stat.S_ISLNK(st.st_mode):
                    out.append(entry(ino, stat.S_IFLNK | 0o777, uid, gid, MTIME, name, os.readlink(p).encode()))
                else:
                    perm = 0o755 if (st.st_mode & 0o111 or name in EXEC) else 0o644
                    with open(p, "rb") as fh:
                        data = fh.read()
                    out.append(entry(ino, stat.S_IFREG | perm, uid, gid, MTIME, name, data))
                ino += 1
                added += 1

    def add_dirs(path):
        """Adds the directories above an entry: the kernel does not create them."""
        nonlocal ino, added
        parts = path.split("/")[:-1]
        for i in range(1, len(parts) + 1):
            dname = "/".join(parts[:i])
            if dname not in kept_names:
                kept_names.add(dname)
                out.append(entry(ino, stat.S_IFDIR | 0o755, 0, 0, MTIME, dname))
                ino += 1
                added += 1

    # the toolchain links (root), then overlay without home/student (root), then
    # home/student from course + overlay (student).
    # course/toybrowser/target/ is KEPT on purpose: it is the prebuilt target/ made inside the
    # guest by scripts/prebuild-toy.mjs, so an unmodified `cargo run` is fresh (~1 s).
    for path, target in links:
        add_dirs(path)
        out.append(entry(ino, stat.S_IFLNK | 0o777, 0, 0, MTIME, path, target.encode()))
        ino += 1
        added += 1
    add_tree(generated, "", 0, 0)
    add_tree(overlay, "", 0, 0, skip=lambda rel: rel == "home" or rel.startswith("home/"))
    add_tree(
        course, "home/student", 1000, 1000,
        skip=lambda rel: os.path.basename(rel) == "target" and rel != "toybrowser/target"
        or rel.startswith("toybrowser/target/debug/incremental"),
    )
    add_tree(os.path.join(overlay, "home/student"), "home/student", 1000, 1000)
    out.append(header(0, 0, 0, 0, 1, 0, 0, "TRAILER!!!"))
    blob = b"".join(out)
    blob += b"\0" * ((-len(blob)) % 512)
    tmp = DST + ".tmp"
    with gzip.GzipFile(tmp, "wb", compresslevel=9, mtime=0) as g:
        g.write(blob)
    os.replace(tmp, DST)
    print(f"kept {kept}, dropped {dropped}, added {added} entries -> "
          f"images/rootfs.cpio.gz ({os.path.getsize(DST)} bytes)")


if __name__ == "__main__":
    main()
