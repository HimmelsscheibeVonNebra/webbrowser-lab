// Boots the site's machine in v86 under Node.js and drives the guest shell
// over the serial port — the same console the web pages attach xterm.js to.
// The machine is the one described by site.json ("machine" + "machineProfiles")
// booted exactly as the pages boot it (js/vm.js):
//
//   import { bootGuest, machineOfClass, startDirOf } from "./guest.mjs";
//
//   const guest = await bootGuest();                       // default profile, home directory
//   const guest = await bootGuest({ dir: "w03" });         // default profile, start in a directory
//   const guest = await bootGuest({ profile: "root" });    // a named profile
//   const guest = await bootGuest({ class: "class03-01" });  // the profile and start directory of a class
//
//   const { out, status, timedOut } = await guest.sh("ls -l");
//   await guest.typeText("root\n");                        // machines whose console is the screen
//   console.log(guest.screenText());                       // what the VGA screen shows
//   await guest.destroy();
//
// VERBOSE=1 prints the guest's serial console.

import fs from "node:fs";
import path from "node:path";
import { fileURLToPath } from "node:url";
import { V86 } from "../build/libv86.mjs";
import "../js/vm.js";

const root = path.join(path.dirname(fileURLToPath(import.meta.url)), "..");
const p = (rel) => path.join(root, rel);
const site = JSON.parse(fs.readFileSync(p("site.json"), "utf8"));

export const BOOT_TIMEOUT_MS = Number(process.env.BOOT_TIMEOUT_MS) || 240_000;
const sleep = (ms) => new Promise((r) => setTimeout(r, ms));

// The machine of a profile: site.json "machine" with the profile's fields over it.
export function machineOf(profile = "default") {
  const base = site.machine || {};
  if (profile === "default") return { ...base };
  const over = (site.machineProfiles || {})[profile];
  if (!over) throw new Error(`site.json has no machineProfiles.${profile}`);
  return { ...base, ...over };
}

const metaOf = (classId) => {
  const file = p(`examples-meta/${classId}.json`);
  if (!fs.existsSync(file)) throw new Error(`no examples-meta/${classId}.json`);
  return JSON.parse(fs.readFileSync(file, "utf8"));
};

export function machineOfClass(classId) {
  return machineOf(metaOf(classId).machine || "default");
}

// Where a class's first example starts (the directory of its first example's
// source, or the example's "dir"; "" = the home directory).
export function startDirOf(classId) {
  const ex = (metaOf(classId).examples || [])[0];
  if (!ex) return "";
  if (ex.dir !== undefined) return ex.dir;
  return ex.source ? path.posix.dirname(ex.source).replace(/^\.$/, "") : "";
}

// The serial log is kept one byte per character; programs print UTF-8.
const utf8 = (bytes) => Buffer.from(bytes, "latin1").toString("utf8").replace(/\r/g, "");
const plain = (s) => s.replace(/\x1b\[[0-9;?]*[A-Za-z]/g, "");

export async function bootGuest({ dir = "", profile = "default", class: classId = null } = {}) {
  if (classId) {
    profile = metaOf(classId).machine || "default";
    dir = startDirOf(classId);
  }
  const vm = { ...machineOf(profile), dir };

  const emulator = new V86(globalThis.labVm.options(vm, p, { headless: true }));
  globalThis.labVm.afterCreate(vm, emulator);   // machine hooks (e.g. modemLines) — same as js/lab.js

  let serial = "";
  emulator.add_listener("serial0-output-byte", (byte) => {
    const ch = String.fromCharCode(byte);
    serial += ch;
    if (process.env.VERBOSE) process.stdout.write(ch);
  });

  const screenText = () => {
    const a = emulator.screen_adapter;
    if (!a || typeof a.get_text_screen !== "function") return "";
    try {
      const rows = a.get_text_screen();
      return rows ? rows.join("\n") : "";
    } catch (e) {
      return "";
    }
  };

  async function waitFor(needle, timeoutMs, from = 0) {
    const started = Date.now();
    for (;;) {
      const idx = serial.indexOf(needle, from);
      if (idx !== -1) return idx;
      if (Date.now() - started > timeoutMs) {
        const err = new Error(`timeout waiting for ${JSON.stringify(needle)}`);
        err.tail = serial.slice(-1500);
        err.screen = screenText().replace(/\s+$/, "");
        throw err;
      }
      await sleep(25);
    }
  }

  // Keystrokes as UTF-8, like the page's TextEncoder (serial0_send would
  // send one byte per UTF-16 code unit and mangle Korean).
  const send = (text) => emulator.serial_send_bytes(0, Buffer.from(text, "utf8"));

  let seq = 0;
  // Runs one command line in the guest's interactive shell.
  // Returns { out, status }; on timeout sends Ctrl+C and returns timedOut.
  async function sh(cmd, timeoutMs = 30_000) {
    const marker = `__DONE_${++seq}__`;
    const from = serial.length;
    // "prog &; echo" is a syntax error, "prog & echo" is fine.
    // A multi-line command (a heredoc ends with its EOF line) gets the
    // marker on a line of its own.
    const sep = cmd.includes("\n") ? "\n" : /&\s*$/.test(cmd) ? " " : "; ";
    send(`${cmd}${sep}echo ${marker}$?\n`);
    try {
      // The tty echoes the command line (marker followed by "$?"); the real
      // marker is followed by the exit status digit.
      let idx;
      for (let at = from; ; at = idx + 1) {
        idx = await waitFor(marker, timeoutMs, at);
        await waitFor("\n", 5_000, idx);
        if (/\d/.test(serial[idx + marker.length])) break;
      }
      const status = parseInt(serial.slice(idx + marker.length), 10);
      const echoEnd = serial.indexOf("\n", from) + 1;
      return { out: utf8(serial.slice(echoEnd, idx)), status, timedOut: false };
    } catch (err) {
      emulator.serial0_send("\x03");
      await sleep(500);
      emulator.serial0_send("\x03\n");
      await sleep(1000);
      return { out: utf8(serial.slice(from)), status: -1, timedOut: true };
    }
  }

  // Waits until the guest's shell is up, the way the page does (js/lab.js):
  // the serial "ready" text, or the prompt regex; on a screen-only machine the
  // "screenReady" regex on the last screen line, or a fixed delay.
  const t0 = Date.now();
  const screen = vm.display === "screen";
  if (!screen) {
    if (vm.ready) await waitFor(Buffer.from(vm.ready, "utf8").toString("latin1"), BOOT_TIMEOUT_MS);
    else if (vm.prompt) {
      const re = new RegExp(vm.prompt);
      const started = Date.now();
      while (!re.test(plain(serial))) {
        if (Date.now() - started > BOOT_TIMEOUT_MS) {
          const err = new Error(`timeout waiting for the prompt /${vm.prompt}/`);
          err.tail = serial.slice(-1500);
          throw err;
        }
        await sleep(50);
      }
    }
  } else if (vm.screenReady) {
    const re = new RegExp(vm.screenReady);
    const started = Date.now();
    for (;;) {
      const last = screenText().replace(/\s+$/, "").split("\n").pop() || "";
      if (re.test(last)) break;
      if (Date.now() - started > BOOT_TIMEOUT_MS) {
        const err = new Error(`timeout waiting on the screen for /${vm.screenReady}/`);
        err.screen = screenText().replace(/\s+$/, "");
        throw err;
      }
      await sleep(200);
    }
  } else {
    await sleep(vm.readyAfterMs || 20_000);
  }
  await sleep(300);
  const bootSeconds = (Date.now() - t0) / 1000;

  // Typing as key presses, for guests whose console is the screen
  // (the same call the page's ▶ buttons make).
  const typeText = (text) => {
    if (!emulator.keyboard_adapter || !emulator.keyboard_send_text) throw new Error("this v86 build cannot type");
    return emulator.keyboard_send_text(text);
  };

  return {
    emulator,
    vm,
    sh,
    send,
    typeText,
    screenText,
    // Waits for text printed after `from` (a position from serialLength()).
    // The log holds raw bytes, so a UTF-8 needle is matched as its bytes.
    waitFor: (needle, timeoutMs = 30_000, from = 0) =>
      waitFor(Buffer.from(needle, "utf8").toString("latin1"), timeoutMs, from),
    serialLength: () => serial.length,
    output: (from = 0) => utf8(serial.slice(from)),
    bootSeconds,
    createFile: (name, data) => emulator.create_file(name, data),
    readFile: (name) => emulator.read_file(name),
    destroy: () => emulator.destroy(),
  };
}
