(() => {
  const root = document.documentElement;
  const themeButton = document.querySelector("[data-theme-toggle]");
  const menuButton = document.querySelector("[data-menu-toggle]");
  const mobileMenu = document.getElementById("mobile-menu");
  const toast = document.querySelector("[data-toast]");
  const year = document.querySelector("[data-year]");
  let toastTimer;

  if (year) year.textContent = String(new Date().getFullYear());

  let savedTheme = "";
  try { savedTheme = localStorage.getItem("ditch-theme") || ""; } catch (_) {}
  const prefersDark = window.matchMedia && window.matchMedia("(prefers-color-scheme: dark)").matches;
  const initialTheme = savedTheme || (prefersDark ? "dark" : "light");
  root.dataset.theme = initialTheme;

  function setTheme(theme) {
    root.dataset.theme = theme;
    if (themeButton) {
      const isDark = theme === "dark";
      themeButton.setAttribute("aria-pressed", String(isDark));
      themeButton.setAttribute("aria-label", isDark ? "Switch to light theme" : "Switch to dark theme");
    }
    try { localStorage.setItem("ditch-theme", theme); } catch (_) {}
  }
  setTheme(initialTheme);

  if (themeButton) {
    themeButton.addEventListener("click", () => {
      setTheme(root.dataset.theme === "dark" ? "light" : "dark");
    });
  }

  function closeMenu() {
    if (!menuButton || !mobileMenu) return;
    menuButton.setAttribute("aria-expanded", "false");
    menuButton.setAttribute("aria-label", "Open navigation menu");
    mobileMenu.hidden = true;
  }
  if (menuButton && mobileMenu) {
    menuButton.addEventListener("click", () => {
      const opening = menuButton.getAttribute("aria-expanded") !== "true";
      menuButton.setAttribute("aria-expanded", String(opening));
      menuButton.setAttribute("aria-label", opening ? "Close navigation menu" : "Open navigation menu");
      mobileMenu.hidden = !opening;
    });
    mobileMenu.querySelectorAll("a").forEach((link) => link.addEventListener("click", closeMenu));
    document.addEventListener("keydown", (event) => {
      if (event.key === "Escape") closeMenu();
    });
    document.addEventListener("click", (event) => {
      if (menuButton.getAttribute("aria-expanded") === "true" &&
          !mobileMenu.contains(event.target) && !menuButton.contains(event.target)) closeMenu();
    });
  }

  function announce(message) {
    if (!toast) return;
    toast.textContent = message;
    toast.classList.add("is-visible");
    window.clearTimeout(toastTimer);
    toastTimer = window.setTimeout(() => toast.classList.remove("is-visible"), 2400);
  }

  const copyButton = document.querySelector("[data-copy-repository]");
  if (copyButton) {
    copyButton.addEventListener("click", async () => {
      const value = "https://github.com/tirthsaraiya29/ditch-dgpu";
      try {
        await navigator.clipboard.writeText(value);
        announce("Repository URL copied.");
      } catch (_) {
        announce("Copy is unavailable in this browser. Open the GitHub link instead.");
      }
    });
  }

  document.querySelectorAll('a[href^="#"]').forEach((link) => {
    link.addEventListener("click", (event) => {
      const target = document.querySelector(link.getAttribute("href"));
      if (target) {
        event.preventDefault();
        target.scrollIntoView({ behavior: window.matchMedia("(prefers-reduced-motion: reduce)").matches ? "auto" : "smooth" });
        history.replaceState(null, "", link.getAttribute("href"));
      }
    });
  });
})();