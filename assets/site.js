(() => {
  "use strict";

  const root = document.documentElement;
  const themeButton = document.querySelector("[data-theme-toggle]");
  const menuButton = document.querySelector("[data-menu-toggle]");
  const mobileMenu = document.getElementById("mobile-menu");
  const toast = document.querySelector("[data-toast]");
  const year = document.querySelector("[data-year]");
  const reducedMotion = window.matchMedia("(prefers-reduced-motion: reduce)");
  let toastTimer = 0;

  if (year) year.textContent = String(new Date().getFullYear());

  // Theme preference: explicit choice wins; otherwise follow the OS.
  let savedTheme = "";
  try { savedTheme = localStorage.getItem("ditch-theme") || ""; } catch (_) {}
  const systemTheme = window.matchMedia("(prefers-color-scheme: dark)");
  function setTheme(theme, persist = true) {
    root.dataset.theme = theme;
    root.style.colorScheme = theme;
    if (themeButton) {
      const dark = theme === "dark";
      themeButton.setAttribute("aria-pressed", String(dark));
      themeButton.setAttribute("aria-label", dark ? "Switch to light theme" : "Switch to dark theme");
      themeButton.setAttribute("title", dark ? "Switch to light theme" : "Switch to dark theme");
    }
    if (persist) {
      try { localStorage.setItem("ditch-theme", theme); } catch (_) {}
    }
  }
  setTheme(savedTheme || (systemTheme.matches ? "dark" : "light"), Boolean(savedTheme));
  if (themeButton) {
    themeButton.addEventListener("click", () => {
      setTheme(root.dataset.theme === "dark" ? "light" : "dark");
    });
  }
  systemTheme.addEventListener?.("change", event => {
    let explicit = "";
    try { explicit = localStorage.getItem("ditch-theme") || ""; } catch (_) {}
    if (!explicit) setTheme(event.matches ? "dark" : "light", false);
  });

  // Mobile navigation stays keyboard-operable and returns focus on dismissal.
  function closeMenu({ restoreFocus = false } = {}) {
    if (!menuButton || !mobileMenu) return;
    menuButton.setAttribute("aria-expanded", "false");
    menuButton.setAttribute("aria-label", "Open navigation menu");
    mobileMenu.hidden = true;
    if (restoreFocus) menuButton.focus();
  }
  if (menuButton && mobileMenu) {
    menuButton.addEventListener("click", () => {
      const open = menuButton.getAttribute("aria-expanded") !== "true";
      menuButton.setAttribute("aria-expanded", String(open));
      menuButton.setAttribute("aria-label", open ? "Close navigation menu" : "Open navigation menu");
      mobileMenu.hidden = !open;
      if (open) mobileMenu.querySelector("a")?.focus();
    });
    mobileMenu.querySelectorAll("a").forEach(link => {
      link.addEventListener("click", () => closeMenu());
    });
    document.addEventListener("keydown", event => {
      if (event.key === "Escape" && menuButton.getAttribute("aria-expanded") === "true") {
        closeMenu({ restoreFocus: true });
      }
    });
    document.addEventListener("click", event => {
      if (menuButton.getAttribute("aria-expanded") === "true" &&
          !mobileMenu.contains(event.target) && !menuButton.contains(event.target)) {
        closeMenu();
      }
    });
    window.addEventListener("resize", () => {
      if (window.innerWidth > 760) closeMenu();
    }, { passive: true });
  }

  function announce(message) {
    if (!toast) return;
    toast.textContent = message;
    toast.classList.add("is-visible");
    window.clearTimeout(toastTimer);
    toastTimer = window.setTimeout(() => toast.classList.remove("is-visible"), 2200);
  }
  async function copyText(value, message) {
    try {
      if (!navigator.clipboard?.writeText) throw new Error("Clipboard API unavailable");
      await navigator.clipboard.writeText(value);
      announce(message);
    } catch (_) {
      announce("Clipboard access is unavailable in this browser.");
    }
  }
  document.querySelector("[data-copy-repository]")?.addEventListener("click", () => {
    copyText("https://github.com/tirthsaraiya29/ditch-dgpu", "Repository URL copied.");
  });
  document.querySelector("[data-copy-clone]")?.addEventListener("click", () => {
    copyText("git clone https://github.com/tirthsaraiya29/ditch-dgpu.git", "Clone command copied.");
  });

  // Native anchor semantics plus focus transfer for keyboard and assistive tech.
  document.querySelectorAll('a[href^="#"]').forEach(link => {
    link.addEventListener("click", event => {
      const hash = link.getAttribute("href");
      if (!hash || hash === "#") return;
      const target = document.getElementById(decodeURIComponent(hash.slice(1)));
      if (!target) return;
      event.preventDefault();
      target.scrollIntoView({
        behavior: reducedMotion.matches ? "auto" : "smooth",
        block: "start"
      });
      if (!target.hasAttribute("tabindex")) target.setAttribute("tabindex", "-1");
      target.focus({ preventScroll: true });
      if (window.location.hash !== hash) history.pushState(null, "", hash);
    });
  });

  // Scroll chrome is updated once per animation frame, not on every scroll event.
  const progress = document.createElement("div");
  progress.className = "scroll-progress";
  progress.setAttribute("aria-hidden", "true");
  progress.innerHTML = "<span></span>";
  document.body.appendChild(progress);
  const progressBar = progress.firstElementChild;
  const header = document.querySelector(".site-header");
  let scrollQueued = false;
  function updateScrollChrome() {
    const max = document.documentElement.scrollHeight - window.innerHeight;
    const amount = max > 0 ? window.scrollY / max : 0;
    progressBar.style.transform = "scaleX(" + Math.max(0, Math.min(1, amount)) + ")";
    if (header) header.classList.toggle("is-scrolled", window.scrollY > 6);
    scrollQueued = false;
  }
  window.addEventListener("scroll", () => {
    if (!scrollQueued) {
      scrollQueued = true;
      requestAnimationFrame(updateScrollChrome);
    }
  }, { passive: true });
  window.addEventListener("resize", updateScrollChrome, { passive: true });
  updateScrollChrome();

  // Keep the desktop nav's current-section marker in sync with the viewport.
  const navLinks = [...document.querySelectorAll(".desktop-nav a")];
  const navTargets = navLinks.map(link => document.querySelector(link.getAttribute("href"))).filter(Boolean);
  if ("IntersectionObserver" in window && navTargets.length) {
    const navObserver = new IntersectionObserver(entries => {
      entries.forEach(entry => {
        if (!entry.isIntersecting) return;
        navLinks.forEach(link => {
          if (link.getAttribute("href") === "#" + entry.target.id) {
            link.setAttribute("aria-current", "location");
          } else {
            link.removeAttribute("aria-current");
          }
        });
      });
    }, { rootMargin: "-25% 0px -65% 0px", threshold: 0 });
    navTargets.forEach(section => navObserver.observe(section));
  }

  // Reveal content only when motion is allowed; content remains visible without JS.
  const revealTargets = document.querySelectorAll(
    ".section-kicker,.intro-grid,.foundation,.workflow-step,.compute-row," +
    ".resource-copy,.resource-diagram,.system-map,.benchmark-heading,.benchmark-card," +
    ".benchmark-standard,.interface-card,.verification-grid," +
    ".status-column,.roadmap-list>div,.faq-grid,.closing-inner"
  );
  if (!reducedMotion.matches && "IntersectionObserver" in window) {
    root.classList.add("has-motion");
    const revealObserver = new IntersectionObserver((entries, observer) => {
      entries.forEach(entry => {
        if (!entry.isIntersecting) return;
        entry.target.classList.add("is-visible");
        observer.unobserve(entry.target);
      });
    }, { rootMargin: "0px 0px -7% 0px", threshold: 0.08 });
    revealTargets.forEach((element, index) => {
      element.classList.add("reveal");
      element.style.transitionDelay = (index % 3) * 65 + "ms";
      revealObserver.observe(element);
    });
  }
})();