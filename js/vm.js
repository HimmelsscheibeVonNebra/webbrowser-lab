"use strict";

// The machine of a lab page as v86 options (lab-kit).  Shared by the pages
// (js/lab.js) and the headless tests (tests/guest.mjs), so that both boot the
// same machine from the same description:
//
//   site.json "machine" (+ "machineProfiles", see lab-kit/README.md §3.2)
//     -> <body data-vm='{ …machine fields…, "dir": "<start directory>" }'>
//     -> labVm.options(vm, resolve, extra)   -> new V86(…)
//
// resolve(rel) turns a site-relative path into a URL (browser) or an absolute
// file path (Node).  extra.screenContainer: element v86 draws the VGA screen
// into (display "screen").
(function () {
  const MB = 1024 * 1024;

  function options(vm, resolve, extra) {
    extra = extra || {};
    const opts = {
      wasm_path: resolve("build/v86.wasm"),
      memory_size: (vm.memoryMb || 256) * MB,
      vga_memory_size: (vm.vgaMemoryMb || 2) * MB,
      bios: { url: resolve(vm.bios || "bios/seabios.bin") },
      vga_bios: { url: resolve(vm.vgaBios || "bios/vgabios.bin") },
      autostart: true,
    };
    const screen = vm.display === "screen";
    if (screen && extra.screenContainer) {
      opts.screen_container = extra.screenContainer;
    }
    // "screen": the guest is typed into through the screen (keyboard adapter
    // on).  "serial": input goes through xterm.js only (js/lab.js), except in
    // the headless tests, which use the adapter for keyboard_send_text.
    opts.disable_keyboard = screen ? false : !extra.headless;
    opts.disable_mouse = screen ? vm.mouse !== true : true;

    if (vm.kernel) opts.bzimage = { url: resolve(vm.kernel) };
    if (vm.initrd) opts.initrd = { url: resolve(vm.initrd) };
    let cmdline = vm.cmdline || "";
    if (vm.dir && vm.dirArg) cmdline += (cmdline ? " " : "") + vm.dirArg.replace("{dir}", vm.dir);
    if (cmdline) opts.cmdline = cmdline;

    const media = (urlKey, sizeKey) => {
      if (!vm[urlKey]) return null;
      const m = { url: resolve(vm[urlKey]) };
      if (vm[sizeKey]) m.size = vm[sizeKey];
      return m;
    };
    const disk = media("disk", "diskSize");
    if (disk) opts.hda = disk;
    const cdrom = media("cdrom", "cdromSize");
    if (cdrom) opts.cdrom = cdrom;
    const floppy = media("floppy", "floppySize");
    if (floppy) opts.fda = floppy;
    if (vm.bootOrder != null) opts.boot_order = vm.bootOrder;
    if (vm.filesystem) {
      opts.filesystem = { basefs: resolve(vm.filesystem.basefs), baseurl: resolve(vm.filesystem.baseurl) };
    }
    if (vm.acpi) opts.acpi = true;
    return opts;
  }

  // Called right after the emulator is created (js/lab.js, tests/guest.mjs) so
  // that the page and the headless tests drive the same machine.
  //
  // modemLines: v86's UART leaves the modem status lines (CTS, DSR, DCD) low.
  // Linux guests do not look at them, but MINIX's RS232 driver does not
  // transmit without CTS (devready in drivers/tty/tty/arch/i386/rs232.c), so
  // nothing appears on the serial console.  The lines are raised when the
  // emulator is created and again whenever it is (re)started.
  function afterCreate(vm, emulator) {
    if (!vm || !vm.modemLines || !emulator || !emulator.bus) return;
    const raise = () => {
      for (const l of ["clear-to-send", "data-set-ready", "carrier-detect"]) emulator.bus.send("serial0-" + l + "-input", true);
    };
    emulator.add_listener("emulator-started", raise);
    raise();
  }

  globalThis.labVm = { options, afterCreate };
})();
