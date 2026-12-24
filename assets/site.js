(() => {
  const root=document.documentElement;
  const themeButton=document.querySelector("[data-theme-toggle]");
  const menuButton=document.querySelector("[data-menu-toggle]");
  const mobileMenu=document.getElementById("mobile-menu");
  const toast=document.querySelector("[data-toast]");
  const year=document.querySelector("[data-year]");
  let toastTimer=0;
  if(year) year.textContent=String(new Date().getFullYear());

  let savedTheme="";
  try{savedTheme=localStorage.getItem("ditch-theme")||""}catch(_){}
  const prefersDark=window.matchMedia&&window.matchMedia("(prefers-color-scheme: dark)").matches;
  function setTheme(theme){
    root.dataset.theme=theme;
    if(themeButton){
      const dark=theme==="dark";
      themeButton.setAttribute("aria-pressed",String(dark));
      themeButton.setAttribute("aria-label",dark?"Switch to light theme":"Switch to dark theme");
    }
    try{localStorage.setItem("ditch-theme",theme)}catch(_){}
  }
  setTheme(savedTheme||(prefersDark?"dark":"light"));
  if(themeButton) themeButton.addEventListener("click",()=>setTheme(root.dataset.theme==="dark"?"light":"dark"));

  function closeMenu(){
    if(!menuButton||!mobileMenu)return;
    menuButton.setAttribute("aria-expanded","false");
    menuButton.setAttribute("aria-label","Open navigation menu");
    mobileMenu.hidden=true;
  }
  if(menuButton&&mobileMenu){
    menuButton.addEventListener("click",()=>{
      const open=menuButton.getAttribute("aria-expanded")!=="true";
      menuButton.setAttribute("aria-expanded",String(open));
      menuButton.setAttribute("aria-label",open?"Close navigation menu":"Open navigation menu");
      mobileMenu.hidden=!open;
    });
    mobileMenu.querySelectorAll("a").forEach(a=>a.addEventListener("click",closeMenu));
    document.addEventListener("keydown",e=>{if(e.key==="Escape")closeMenu()});
    document.addEventListener("click",e=>{
      if(menuButton.getAttribute("aria-expanded")==="true"&&!mobileMenu.contains(e.target)&&!menuButton.contains(e.target))closeMenu();
    });
  }
  function announce(message){
    if(!toast)return;
    toast.textContent=message;
    toast.classList.add("is-visible");
    window.clearTimeout(toastTimer);
    toastTimer=window.setTimeout(()=>toast.classList.remove("is-visible"),2200);
  }
  async function copyText(value,message){
    try{
      await navigator.clipboard.writeText(value);
      announce(message);
    }catch(_){announce("Clipboard access is unavailable in this browser.")}
  }
  const copyRepository=document.querySelector("[data-copy-repository]");
  if(copyRepository)copyRepository.addEventListener("click",()=>copyText("https://github.com/tirthsaraiya29/ditch-dgpu","Repository URL copied."));
  const copyClone=document.querySelector("[data-copy-clone]");
  if(copyClone)copyClone.addEventListener("click",()=>copyText("git clone https://github.com/tirthsaraiya29/ditch-dgpu.git","Clone command copied."));

  const reduced=window.matchMedia("(prefers-reduced-motion: reduce)").matches;
  document.querySelectorAll('a[href^="#"]').forEach(link=>{
    link.addEventListener("click",event=>{
      const selector=link.getAttribute("href");
      if(!selector||selector==="#")return;
      const target=document.querySelector(selector);
      if(!target)return;
      event.preventDefault();
      target.scrollIntoView({behavior:reduced?"auto":"smooth",block:"start"});
      history.replaceState(null,"",selector);
    });
  });

  const progress=document.createElement("div");
  progress.className="scroll-progress";
  progress.setAttribute("aria-hidden","true");
  progress.innerHTML="<span></span>";
  document.body.appendChild(progress);
  const progressBar=progress.firstElementChild;
  const header=document.querySelector(".site-header");
  let scrollQueued=false;
  function updateScrollChrome(){
    const max=document.documentElement.scrollHeight-window.innerHeight;
    const amount=max>0?window.scrollY/max:0;
    progressBar.style.transform="scaleX("+Math.max(0,Math.min(1,amount))+")";
    if(header)header.classList.toggle("is-scrolled",window.scrollY>6);
    scrollQueued=false;
  }
  window.addEventListener("scroll",()=>{
    if(!scrollQueued){scrollQueued=true;requestAnimationFrame(updateScrollChrome)}
  },{passive:true});
  updateScrollChrome();

  const navLinks=[...document.querySelectorAll(".desktop-nav a")];
  const navTargets=navLinks.map(link=>document.querySelector(link.getAttribute("href"))).filter(Boolean);
  if("IntersectionObserver"in window&&navTargets.length){
    const navObserver=new IntersectionObserver(entries=>{
      entries.forEach(entry=>{
        if(!entry.isIntersecting)return;
        navLinks.forEach(link=>{
          if(link.getAttribute("href")==="#"+entry.target.id)link.setAttribute("aria-current","location");
          else link.removeAttribute("aria-current");
        });
      });
    },{rootMargin:"-25% 0px -65% 0px",threshold:0});
    navTargets.forEach(section=>navObserver.observe(section));
  }

  const revealTargets=document.querySelectorAll(".section-kicker,.intro-grid,.foundation,.workflow-step,.compute-row,.resource-copy,.resource-diagram,.interface-card,.verification-grid,.status-column,.roadmap-list>div,.faq-grid,.closing-inner");
  if(!reduced&&"IntersectionObserver"in window){
    root.classList.add("has-motion");
    const revealObserver=new IntersectionObserver((entries,observer)=>{
      entries.forEach(entry=>{
        if(!entry.isIntersecting)return;
        entry.target.classList.add("is-visible");
        observer.unobserve(entry.target);
      });
    },{rootMargin:"0px 0px -7% 0px",threshold:.08});
    revealTargets.forEach((element,index)=>{
      element.classList.add("reveal");
      element.style.transitionDelay=(index%3)*55+"ms";
      revealObserver.observe(element);
    });
  }
})();