"use strict";

// Language switch shared by every page (lab-kit).  Pages that have two
// languages carry both as <span lang="en">…</span><span lang="ko">…</span>;
// css/style.css shows the one named by <html data-lang>.  The reader's choice
// is remembered in this browser.  Loaded in <head> (before the body is drawn)
// so the page never flashes the other language.
//
//   <html lang="ko" data-lang="ko" data-langs="ko,en" data-lang-key="minix-lab-lang">
//
// data-langs lists the site's languages (site.json "langs"); the first is the
// default.  A site with one language has no switch buttons.
(function () {
  const html = document.documentElement;
  const KEY = html.dataset.langKey || "lab-kit-lang";
  const langs = (html.dataset.langs || "ko").split(",").filter(Boolean);

  function stored() {
    try {
      const v = localStorage.getItem(KEY);
      return langs.includes(v) ? v : null;
    } catch (e) {
      return null;
    }
  }

  function apply(lang) {
    html.dataset.lang = lang;
    html.lang = lang;
    const title = html.dataset["title" + (lang === "ko" ? "Ko" : "En")];
    if (title) document.title = title;
    document.querySelectorAll("[data-set-lang]").forEach((b) => {
      b.setAttribute("aria-pressed", String(b.dataset.setLang === lang));
    });
    document.dispatchEvent(new CustomEvent("langchange", { detail: lang }));
  }

  // Text in the current language, for scripts: labLang.t({ ko, en }).
  window.labLang = {
    get: () => html.dataset.lang || langs[0] || "ko",
    t: (texts) => texts[html.dataset.lang] || texts.ko || texts.en,
  };

  apply(stored() || html.dataset.lang || langs[0] || "ko");

  document.addEventListener("DOMContentLoaded", () => {
    apply(html.dataset.lang);
    document.querySelectorAll("[data-set-lang]").forEach((b) => {
      b.addEventListener("click", () => {
        try {
          localStorage.setItem(KEY, b.dataset.setLang);
        } catch (e) {
          /* private mode: the choice lasts for this page only */
        }
        apply(b.dataset.setLang);
      });
    });
  });
})();

// The dropdowns in the top bar (<details class="toc">): close on a click
// outside, on Escape, and after choosing an entry on the same page.
(function () {
  document.addEventListener("click", (ev) => {
    document.querySelectorAll("details.toc[open]").forEach((d) => {
      if (!d.contains(ev.target) || ev.target.closest(".toc-menu a")) d.open = false;
    });
  });
  document.addEventListener("keydown", (ev) => {
    if (ev.key !== "Escape") return;
    document.querySelectorAll("details.toc[open]").forEach((d) => {
      d.open = false;
      d.querySelector("summary").focus();
    });
  });
})();
