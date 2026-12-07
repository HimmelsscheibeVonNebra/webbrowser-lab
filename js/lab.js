"use strict";

// Shared by every lab page (lab-kit): boots the site's machine in v86 and
// connects it to the page.  The page tells us where the site root is and how
// to boot:
//
//   <body data-root="../" data-vm='{ "display": "serial", "memoryMb": 256, … }'>
//
// data-vm is the site's machine profile (site.json "machine", lab-kit README
// §3.2) plus "dir", the start directory of the first example.
//
//   display "serial": the guest's serial console (ttyS0) is the xterm.js
//                     terminal on the page; readiness = the profile's "ready"
//                     text (or its "prompt" regular expression).
//   display "screen": the guest's VGA screen is drawn in #screen_container;
//                     keys go to the guest while the screen has focus,
//                     readiness = "screenReady" matched against the last
//                     non-empty line of the screen (or "readyAfterMs").
//
// Chapter pages hold several examples that share the one machine:
// <section class="ex-panel" data-ex="id" data-dir="…">.  #ex=<id> picks the
// one to start with; choosing another runs the profile's "cd" command.
(function () {
  const root = document.body.dataset.root || "";
  const vm = Object.assign(
    { memoryMb: 256, vgaMemoryMb: 2, display: "serial", home: "/home/student", cd: "cd ~/{dir}", bootSeconds: "10–30", term: { cols: 100, rows: 30 } },
    JSON.parse(document.body.dataset.vm || "{}"),
  );
  const r = (rel) => root + rel;
  const screen = vm.display === "screen";
  const t = (texts) => (window.labLang ? window.labLang.t(texts) : texts.ko ?? texts.en);

  // ---------------------------------------------------------------- examples
  const panels = Array.from(document.querySelectorAll(".ex-panel"));
  const sourceSets = Array.from(document.querySelectorAll(".ex-sources"));
  const pickButtons = Array.from(document.querySelectorAll("button[data-pick]"));
  const hashExample = () => {
    const m = location.hash.match(/[#&]ex=([^&]+)/);
    return m ? decodeURIComponent(m[1]) : null;
  };
  const panelOf = (id) => panels.find((p) => p.dataset.ex === id) || null;
  let currentPanel = panelOf(hashExample()) || panels[0] || null;
  function showPanel(panel) {
    currentPanel = panel;
    const id = panel.dataset.ex;
    panels.forEach((p) => { p.hidden = p !== panel; });
    sourceSets.forEach((s) => { s.hidden = s.dataset.ex !== id; });
    pickButtons.forEach((b) => b.setAttribute("aria-pressed", String(b.dataset.pick === id)));
  }
  if (currentPanel) showPanel(currentPanel);
  // The directory the machine boots in (also after Reboot): vm.dir from the page
  const bootDir = vm.dir || "";

  const statusEl = document.getElementById("status");
  const BOOTING = { en: `Booting… (${vm.bootSeconds} s)`, ko: `부팅 중… (${vm.bootSeconds}초)` };
  const READY = { en: "Ready — type in the terminal or press a ▶ button", ko: "준비됨 — 터미널에 입력하거나 ▶ 버튼을 누르세요" };
  const runButtons = Array.from(document.querySelectorAll("button[data-cmd]"));

  // Status line in the page's language; re-drawn when the reader switches.
  let ready = false;            // the guest shell is up
  let lastStatus = null;
  function setStatus(texts) {
    lastStatus = texts;
    statusEl.dataset.state = ready ? "ready" : "booting";
    statusEl.textContent = t(texts);
  }
  document.addEventListener("langchange", () => {
    if (lastStatus) setStatus(lastStatus);
    const input = document.getElementById("download-name");
    if (input) {
      input.placeholder = t({ en: "/mnt/host/file name", ko: "/mnt/host/파일 이름" });
      input.setAttribute("aria-label", t({ en: "File to download (in /mnt/host)", ko: "받을 파일 이름 (/mnt/host 안)" }));
    }
  });

  // ---------------------------------------------------------------- terminal (serial mode)
  let term = null;
  if (!screen) {
    // Size must match "stty rows 30 cols 100" in the guest's profile.
    term = new Terminal({
      cols: vm.term.cols,
      rows: vm.term.rows,
      fontSize: 14,
      fontFamily: '"SF Mono", Menlo, Consolas, "DejaVu Sans Mono", "D2Coding", monospace',
      cursorBlink: true,
      scrollback: 5000,
      theme: { background: "#0f141b", foreground: "#d6dbe4" },
    });
    term.open(document.getElementById("terminal"));
  }

  // ---------------------------------------------------------------- machine
  const screenWrap = document.getElementById("screen_container");
  const emulator = new V86(globalThis.labVm.options(vm, r, { screenContainer: screenWrap }));
  globalThis.labVm.afterCreate(vm, emulator);   // machine hooks (e.g. modemLines) — same as tests/guest.mjs
  window.labEmulator = emulator;          // for diagnostics in the browser console

  // Keys go to the guest only while the screen has focus (v86's own adapter
  // is switched with its "emu_enabled" flag).
  if (screen && screenWrap) {
    const capture = (on) => {
      if (emulator.keyboard_adapter) emulator.keyboard_adapter.emu_enabled = on;
      screenWrap.parentElement.classList.toggle("focused", on);
    };
    screenWrap.addEventListener("mousedown", (ev) => {
      if (vm.mouse !== true) ev.preventDefault();
      screenWrap.focus({ preventScroll: true });
    });
    screenWrap.addEventListener("touchstart", () => screenWrap.focus({ preventScroll: true }), { passive: true });
    screenWrap.addEventListener("focus", () => capture(true));
    screenWrap.addEventListener("blur", () => capture(false));
  }

  const readyRe = vm.prompt ? new RegExp(vm.prompt) : null;
  const screenReadyRe = vm.screenReady ? new RegExp(vm.screenReady) : null;
  const plain = (s) => s.replace(/\x1b\[[0-9;?]*[A-Za-z]/g, "");
  let recent = "";              // the last serial output, to see whether the shell waits at its prompt

  let pending = [];
  let tail = "";

  function screenText() {
    const a = emulator.screen_adapter;
    if (a && typeof a.get_text_screen === "function") {
      try {
        const rows = a.get_text_screen();
        if (rows) return rows.join("\n");
      } catch (e) {
        /* graphics mode */
      }
    }
    return "";
  }
  const lastScreenLine = () => screenText().replace(/\s+$/, "").split("\n").pop() || "";

  emulator.add_listener("serial0-output-byte", (byte) => {
    if (term) {
      if (pending.length === 0) {
        requestAnimationFrame(() => {
          term.write(new Uint8Array(pending));
          pending = [];
        });
      }
      pending.push(byte);
    }
    recent = (recent + String.fromCharCode(byte)).slice(-400);

    if (!ready && !screen) {
      // The text printed by the guest's login profile ends the boot.
      tail = (tail + String.fromCharCode(byte)).slice(-64);
      if ((vm.ready && tail.includes(vm.ready)) || (!vm.ready && readyRe && readyRe.test(plain(recent)))) markReady();
    }
  });

  function markReady() {
    ready = true;
    runButtons.forEach((b) => { b.disabled = false; });
    setStatus(screen
      ? { en: "Ready — click the screen and type, or press a ▶ button", ko: "준비됨 — 화면을 클릭해 입력하거나 ▶ 버튼을 누르세요" }
      : READY);
    // An example chosen during the boot (or before Reboot) is somewhere else.
    // Wait for the prompt (up to ~5 s), then change directory.
    if (currentPanel && (currentPanel.dataset.dir || "") !== bootDir) {
      let tries = 0;
      const later = () => (atPrompt() || ++tries > 50 ? changeDir(currentPanel) : setTimeout(later, 100));
      later();
    }
  }

  // Screen mode has no serial line to watch: look at the screen.
  let watchTimer = null;
  let started = Date.now();
  function watchScreen() {
    clearInterval(watchTimer);
    watchTimer = setInterval(() => {
      if (ready) return clearInterval(watchTimer);
      const last = lastScreenLine();
      if ((screenReadyRe && screenReadyRe.test(last)) || (!screenReadyRe && Date.now() - started > (vm.readyAfterMs || 20000))) {
        markReady();
      }
    }, 500);
  }

  // Terminal -> guest
  const encoder = new TextEncoder();
  function sendToGuest(text) {
    if (!screen) {
      emulator.serial_send_bytes(0, encoder.encode(text));
      return;
    }
    // Typed as key presses through v86's keyboard adapter.
    const keys = emulator.keyboard_adapter;
    if (!keys || !emulator.keyboard_send_text) {
      setStatus({ en: "This v86 build cannot type into the screen", ko: "이 v86 빌드는 화면으로 입력을 보낼 수 없습니다" });
      return;
    }
    const was = keys.emu_enabled;
    keys.emu_enabled = true;
    try {
      emulator.keyboard_send_text(text);
    } finally {
      setTimeout(() => { keys.emu_enabled = was; }, 0);
    }
  }
  if (term) term.onData(sendToGuest);

  const atPrompt = () => {
    if (screen) return screenReadyRe ? screenReadyRe.test(lastScreenLine()) : true;
    return !readyRe || readyRe.test(plain(recent));
  };

  function changeDir(panel) {
    const dir = panel.dataset.dir || "";
    const label = "~/" + dir;
    if (!atPrompt()) {
      setStatus({
        en: `A program is still running — finish it (Ctrl+C), then run: cd ${label}`,
        ko: `실행 중인 프로그램이 있습니다 — 끝낸 뒤(Ctrl+C) 직접 실행하세요: cd ${label}`,
      });
      return;
    }
    sendToGuest(vm.cd.replace("{dir}", dir) + "\n");
    setStatus({ en: `Now in ${label}`, ko: `${label}로 이동했습니다` });
  }
  function pick(id, fromHash) {
    const panel = panelOf(id);
    if (!panel || panel === currentPanel) return;
    showPanel(panel);
    if (!fromHash) history.replaceState(null, "", "#ex=" + encodeURIComponent(id));
    if (ready) changeDir(panel);
  }
  pickButtons.forEach((b) => b.addEventListener("click", () => pick(b.dataset.pick, false)));
  window.addEventListener("hashchange", () => {
    const id = hashExample();
    if (id) pick(id, true);
  });

  runButtons.forEach((button) => {
    button.disabled = true;
    button.addEventListener("click", () => {
      sendToGuest(button.dataset.cmd + "\n");
      if (term) term.focus(); else if (screenWrap) screenWrap.focus({ preventScroll: true });
    });
  });

  emulator.add_listener("download-progress", (e) => {
    const name = (e.file_name || "").split("/").pop();
    if (e.total) {
      const pct = Math.floor((e.loaded / e.total) * 100);
      setStatus({ en: `Downloading: ${name} ${pct}%`, ko: `내려받는 중: ${name} ${pct}%` });
    } else {
      setStatus({ en: `Downloading: ${name}`, ko: `내려받는 중: ${name}` });
    }
  });
  emulator.add_listener("download-error", (e) => {
    setStatus({ en: `Could not download: ${e.file_name}`, ko: `파일을 내려받지 못했습니다: ${e.file_name}` });
  });
  emulator.add_listener("emulator-started", () => {
    started = Date.now();
    if (!ready) setStatus(BOOTING);
    if (screen) watchScreen();
  });

  document.getElementById("reset").addEventListener("click", () => {
    ready = false;
    tail = "";
    recent = "";
    runButtons.forEach((b) => { b.disabled = true; });
    if (term) term.reset();
    setStatus(BOOTING);
    started = Date.now();
    emulator.restart();
    if (term) term.focus();
  });

  // ---------------------------------------------------------------- file exchange (9p guests)
  const upload = document.getElementById("upload");
  if (upload) {
    // Page -> guest: files land in /mnt/host
    upload.addEventListener("change", async (ev) => {
      const files = Array.from(ev.target.files);
      ev.target.value = "";
      try {
        for (const file of files) {
          const data = new Uint8Array(await file.arrayBuffer());
          await emulator.create_file("/host/" + file.name, data);
        }
        const list = files.map((f) => "/mnt/host/" + f.name).join(", ");
        setStatus({ en: `Uploaded: ${list}`, ko: `올림: ${list}` });
      } catch (err) {
        setStatus({ en: `Could not upload: ${err.message || err}`, ko: `파일을 올리지 못했습니다: ${err.message || err}` });
      }
    });
  }

  // Guest -> page: save a file from /mnt/host to the student's computer
  const downloadForm = document.getElementById("download-form");
  if (downloadForm) {
    downloadForm.addEventListener("submit", async (ev) => {
      ev.preventDefault();
      const input = document.getElementById("download-name");
      const name = input.value.trim().replace(/^\/?mnt\/host\//, "").replace(/^\/+/, "");
      if (!name) {
        setStatus({ en: "Type the name of the file to download (first: cp file /mnt/host/)", ko: "받을 파일 이름을 입력하세요 (먼저 cp 파일 /mnt/host/)" });
        input.focus();
        return;
      }
      try {
        const data = await emulator.read_file("/host/" + name);
        const url = URL.createObjectURL(new Blob([data]));
        const a = document.createElement("a");
        a.href = url;
        a.download = name.split("/").pop();
        document.body.appendChild(a);
        a.click();
        a.remove();
        setTimeout(() => URL.revokeObjectURL(url), 1000);
        setStatus({ en: `Downloaded: /mnt/host/${name}`, ko: `받음: /mnt/host/${name}` });
      } catch (err) {
        const base = name.split("/").pop();
        setStatus({
          en: `No file /mnt/host/${name} — run cp ${base} /mnt/host/ in the terminal, then try again`,
          ko: `/mnt/host/${name} 파일이 없습니다 — 터미널에서 cp ${base} /mnt/host/ 후 다시 받으세요`,
        });
      }
    });
  }

  // ---------------------------------------------------------------- live sources
  //
  // The "Source" listings come from the course files.  When a file is edited
  // in the terminal (nano, sed, cat > ...), lab-srcwatch in the guest copies
  // it to the shared 9p folder and the listing is redrawn here:
  //   /host/.srcwatch     the paths of the listings in view   (we write)
  //   /host/.src/index    "<N> <mtime>.<size>|missing <path>"  (guest writes)
  //   /host/.src/f<N>     a copy of file N                    (guest writes)
  const sourceEls = Array.from(document.querySelectorAll("details.source[data-path]"));
  if (sourceEls.length && vm.filesystem && vm.liveSource !== false) {
    const textDecoder = new TextDecoder();
    const pause = (ms) => new Promise((res) => setTimeout(res, ms));
    const escText = (x) => x.replace(/&/g, "&amp;").replace(/</g, "&lt;").replace(/>/g, "&gt;");
    // A listing as the page shows it: one line per <span class="ln">, " " for empty lines.
    const keyOf = (text) => text.replace(/\n$/, "").split("\n").map((l) => l || " ").join("\n");
    const originals = new Map(sourceEls.map((el) => {
      const code = el.querySelector("pre.code code");
      const lines = Array.from(code.querySelectorAll(".ln"), (ln) => ln.textContent);
      return [el, { html: code.innerHTML, key: lines.join("\n"), count: lines.length }];
    }));
    const applied = new Map();     // path -> signature last drawn
    let lastWatch = null;
    let lastIndex = null;

    const setCount = (el, n) => {
      el.querySelector(".src-lines").innerHTML = `<span lang="en">${n} lines</span><span lang="ko">${n}줄</span>`;
    };
    function draw(el, text) {
      const code = el.querySelector("pre.code code");
      const badge = el.querySelector(".src-edited");
      const orig = originals.get(el);
      if (text !== null && keyOf(text) === orig.key) {
        if (badge.hidden) return;  // unchanged
        code.innerHTML = orig.html;
        badge.hidden = true;
        setCount(el, orig.count);
      } else {
        const lines = text === null
          ? ["(deleted in the terminal / 터미널에서 지워짐)"]
          : text.replace(/\n$/, "").split("\n");
        code.innerHTML = lines.map((l) => `<span class="ln">${escText(l) || " "}</span>`).join("\n");
        badge.hidden = false;
        setCount(el, text === null ? 0 : lines.length);
      }
      el.classList.remove("flash");
      void el.offsetWidth;         // restart the highlight animation
      el.classList.add("flash");
    }
    function restoreAll() {
      sourceEls.forEach((el) => {
        const orig = originals.get(el);
        el.querySelector("pre.code code").innerHTML = orig.html;
        el.querySelector(".src-edited").hidden = true;
        setCount(el, orig.count);
      });
      applied.clear();
      lastWatch = null;
      lastIndex = null;
    }
    document.getElementById("reset").addEventListener("click", restoreAll);

    (async function watchSources() {
      for (;;) {
        await pause(1500);
        if (!ready) continue;
        // Watch the listings in view (the current example's).
        const list = sourceEls.filter((el) => !el.closest("[hidden]")).map((el) => el.dataset.path).join("\n") + "\n";
        if (list !== lastWatch) {
          try {
            await emulator.create_file("/host/.srcwatch", encoder.encode(list));
            lastWatch = list;
          } catch (e) {
            continue;
          }
        }
        let index;
        try {
          index = textDecoder.decode(await emulator.read_file("/host/.src/index"));
        } catch (e) {
          continue;                // not written yet
        }
        if (index === lastIndex) continue;
        lastIndex = index;
        for (const line of index.split("\n")) {
          const m = line.match(/^(\d+) (\S+) (.+)$/);
          if (!m || applied.get(m[3]) === m[2]) continue;
          let text = null;
          if (m[2] !== "missing") {
            try {
              text = textDecoder.decode(await emulator.read_file(`/host/.src/f${m[1]}`));
            } catch (e) {
              continue;
            }
          }
          applied.set(m[3], m[2]);
          sourceEls.filter((el) => el.dataset.path === m[3]).forEach((el) => draw(el, text));
        }
      }
    })();
  }
})();
