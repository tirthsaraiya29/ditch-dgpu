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

  // Motion is progressive enhancement; content stays visible without it.
  const motionOK = !window.matchMedia("(prefers-reduced-motion: reduce)").matches;
  const revealTargets = document.querySelectorAll(".section-kicker,.intro-grid,.principle-rail,.section-heading,.foundation,.workflow-heading,.workflow-track,.compute-heading,.compute-row,.resource-copy,.resource-diagram,.interfaces-heading,.interface-card,.verification-inner,.status-board,.faq-grid,.closing-inner");
  if (motionOK && "IntersectionObserver" in window) {
    root.classList.add("js-motion");
    const revealObserver = new IntersectionObserver((entries, observer) => {
      entries.forEach((entry) => {
        if (!entry.isIntersecting) return;
        entry.target.classList.add("reveal", "is-visible");
        observer.unobserve(entry.target);
      });
    }, { rootMargin:"0px 0px -8% 0px", threshold:0.08 });
    revealTargets.forEach((element,index) => {
      element.classList.add("reveal");
      element.style.setProperty("--reveal-delay",(index%4)*65+"ms");
      revealObserver.observe(element);
    });
  }
  const progress = document.createElement("div");
  progress.className = "scroll-progress";
  progress.setAttribute("aria-hidden","true");
  progress.innerHTML = "<span></span>";
  document.body.appendChild(progress);
  const progressBar = progress.firstElementChild;
  let scrollQueued = false;
  const updateScrollChrome = () => {
    const scrollable = document.documentElement.scrollHeight-window.innerHeight;
    const ratio = scrollable>0 ? window.scrollY/scrollable : 0;
    progressBar.style.transform = "scaleX("+Math.max(0,Math.min(1,ratio))+")";
    const header = document.querySelector(".site-header");
    if (header) header.classList.toggle("is-scrolled",window.scrollY>8);
    scrollQueued = false;
  };
  window.addEventListener("scroll",() => {
    if (!scrollQueued) { scrollQueued=true; window.requestAnimationFrame(updateScrollChrome); }
  },{passive:true});
  updateScrollChrome();
  const navLinks = Array.from(document.querySelectorAll(".desktop-nav a"));
  const navTargets = navLinks.map(link => document.querySelector(link.getAttribute("href"))).filter(Boolean);
  if ("IntersectionObserver" in window && navTargets.length) {
    const sectionObserver = new IntersectionObserver(entries => {
      entries.forEach(entry => {
        if (!entry.isIntersecting) return;
        navLinks.forEach(link => {
          if (link.getAttribute("href")==="#"+entry.target.id) link.setAttribute("aria-current","location");
          else link.removeAttribute("aria-current");
        });
      });
    },{rootMargin:"-22% 0px -68% 0px",threshold:0});
    navTargets.forEach(section => sectionObserver.observe(section));
  }
  const animatedDiagram = document.querySelector(".system-map");
  if (animatedDiagram && "IntersectionObserver" in window) {
    const diagramObserver = new IntersectionObserver(entries => {
      entries.forEach(entry => animatedDiagram.classList.toggle("is-in-view",entry.isIntersecting));
    },{threshold:0.05});
    diagramObserver.observe(animatedDiagram);
    document.addEventListener("visibilitychange",() => animatedDiagram.classList.toggle("is-paused",document.hidden));
  }

})();