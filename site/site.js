const reducedMotion = window.matchMedia("(prefers-reduced-motion: reduce)").matches;
if (!reducedMotion) {
  document.documentElement.classList.add("js-ready");
}

/* ===== Terminal Tabs (accessible) ===== */
const demo = document.querySelector("[data-demo]");
if (demo) {
  const tabList = demo.querySelector('[role="tablist"]');
  const tabs = [...tabList.querySelectorAll('[role="tab"]')];
  const panels = tabs.map((tab) => document.getElementById(tab.getAttribute("aria-controls")));

  function activateTab(index) {
    tabs.forEach((tab, position) => {
      const active = position === index;
      tab.setAttribute("aria-selected", String(active));
      tab.tabIndex = active ? 0 : -1;
      panels[position].hidden = !active;
    });
  }

  panels.forEach((panel, index) => {
    panel.setAttribute("role", "tabpanel");
    panel.setAttribute("aria-labelledby", tabs[index].id);
    panel.tabIndex = 0;
  });

  tabList.addEventListener("click", (event) => {
    const index = tabs.indexOf(event.target.closest('[role="tab"]'));
    if (index >= 0) {
      activateTab(index);
      const decryptEl = demo.querySelector("[data-decrypt]");
      if (decryptEl && !reducedMotion) runDecrypt(decryptEl);
    }
  });

  tabList.addEventListener("keydown", (event) => {
    const index = tabs.indexOf(event.target);
    if (index < 0) return;
    let next;
    switch (event.key) {
      case "ArrowLeft": next = (index + tabs.length - 1) % tabs.length; break;
      case "ArrowRight": next = (index + 1) % tabs.length; break;
      case "Home": next = 0; break;
      case "End": next = tabs.length - 1; break;
      default: return;
    }
    event.preventDefault();
    activateTab(next);
    tabs[next].focus();
  });

  activateTab(0);
  tabList.hidden = false;
}

/* ===== Clipboard Copy ===== */
if (navigator.clipboard?.writeText) {
  const status = document.querySelector("#copy-status");
  document.querySelectorAll("[data-copy]").forEach((button) => {
    const command = document.getElementById(button.dataset.copy);
    if (!command) return;
    let resetTimer;
    button.hidden = false;
    button.addEventListener("click", async () => {
      clearTimeout(resetTimer);
      try {
        await navigator.clipboard.writeText(command.textContent.trim());
        button.textContent = "Copied ✓";
        if (status) status.textContent = "Command copied.";
      } catch {
        button.textContent = "Try again";
        if (status) status.textContent = "Clipboard unavailable. Select the command to copy it.";
      }
      resetTimer = setTimeout(() => {
        button.textContent = "Copy";
        if (status) status.textContent = "";
      }, 2200);
    });
  });
}

/* ===== ReactBits: SpotlightCard ===== */
if (!reducedMotion && window.matchMedia("(hover: hover) and (pointer: fine)").matches) {
  document.querySelectorAll("[data-spotlight]").forEach((card) => {
    card.addEventListener("pointermove", (event) => {
      const rect = card.getBoundingClientRect();
      card.style.setProperty("--mx", `${event.clientX - rect.left}px`);
      card.style.setProperty("--my", `${event.clientY - rect.top}px`);
    });
  });
}

/* ===== ReactBits: BlurText ===== */
if (!reducedMotion) {
  document.querySelectorAll("[data-blur-text]").forEach((heading) => {
    let delay = 0;
    const wrapTextNodes = (node) => {
      if (node.nodeType === Node.TEXT_NODE) {
        const text = node.textContent;
        if (!text.trim()) return;
        const frag = document.createDocumentFragment();
        text.split(/(\s+)/).forEach((part) => {
          if (!part) return;
          if (/^\s+$/.test(part)) {
            frag.appendChild(document.createTextNode(part));
          } else {
            const span = document.createElement("span");
            span.className = "blur-word";
            span.style.setProperty("--d", `${delay}ms`);
            span.textContent = part;
            delay += 65;
            frag.appendChild(span);
          }
        });
        node.replaceWith(frag);
      } else if (node.nodeType === Node.ELEMENT_NODE && node.tagName !== "BR") {
        [...node.childNodes].forEach(wrapTextNodes);
      }
    };
    [...heading.childNodes].forEach(wrapTextNodes);
  });
}

/* ===== ReactBits: DecryptedText ===== */
const GLYPHS = "ABCDEFGHIJKLMNOPQRSTUVWXYZ0123456789._/-";
function runDecrypt(el) {
  const target = el.dataset.decryptTarget || el.textContent.trim();
  el.dataset.decryptTarget = target;
  let frame = 0;
  const totalFrames = 14;
  clearInterval(el._decryptTimer);
  el._decryptTimer = setInterval(() => {
    frame += 1;
    const reveal = Math.floor((frame / totalFrames) * target.length);
    let out = "";
    for (let i = 0; i < target.length; i += 1) {
      if (i < reveal || target[i] === " ") {
        out += target[i];
      } else {
        out += GLYPHS[Math.floor(Math.random() * GLYPHS.length)];
      }
    }
    el.textContent = out;
    if (frame >= totalFrames) {
      clearInterval(el._decryptTimer);
      el.textContent = target;
    }
  }, 28);
}

if (!reducedMotion) {
  document.querySelectorAll("[data-decrypt]").forEach((el) => runDecrypt(el));
}

/* ===== ReactBits: AnimatedContent (scroll reveal) & CountUp ===== */
function animateCountUp(el) {
  if (el.dataset.counted) return;
  el.dataset.counted = "1";
  const raw = el.textContent.trim();
  const match = raw.match(/^([^0-9]*)([0-9]+(?:\.[0-9]+)?)(.*)$/);
  if (!match) return;
  const [, prefix, numStr, suffix] = match;
  const target = parseFloat(numStr);
  const decimals = (numStr.split(".")[1] || "").length;
  const duration = 900;
  const start = performance.now();
  const tick = (now) => {
    const t = Math.min(1, (now - start) / duration);
    const eased = 1 - Math.pow(1 - t, 3);
    const current = target * eased;
    el.textContent = `${prefix}${current.toFixed(decimals)}${suffix}`;
    if (t < 1) {
      requestAnimationFrame(tick);
    } else {
      el.textContent = raw;
    }
  };
  requestAnimationFrame(tick);
}

if (!reducedMotion && "IntersectionObserver" in window) {
  const revealObserver = new IntersectionObserver(
    (entries) => {
      entries.forEach((entry) => {
        if (!entry.isIntersecting) return;
        const el = entry.target;
        el.classList.add("is-visible");
        el.querySelectorAll("[data-countup]").forEach(animateCountUp);
        if (el.hasAttribute("data-countup")) animateCountUp(el);
        revealObserver.unobserve(el);
      });
    },
    { threshold: 0.05, rootMargin: "0px 0px 80px 0px" }
  );

  document.querySelectorAll("[data-reveal]").forEach((el) => {
    const siblings = el.parentElement?.querySelectorAll(":scope > [data-reveal]");
    if (siblings && siblings.length > 1) {
      const pos = [...siblings].indexOf(el);
      el.style.transitionDelay = `${Math.min(pos * 55, 220)}ms`;
    }
    revealObserver.observe(el);
  });
}

/* ===== ReactBits: ClickSpark ===== */
if (!reducedMotion) {
  let canvas;
  let ctx;
  let sparks = [];
  let rafId = 0;

  function ensureCanvas() {
    if (canvas) return;
    canvas = document.createElement("canvas");
    canvas.className = "click-spark-canvas";
    canvas.setAttribute("aria-hidden", "true");
    document.body.appendChild(canvas);
    ctx = canvas.getContext("2d");
    const resize = () => {
      const dpr = Math.min(window.devicePixelRatio || 1, 2);
      canvas.width = window.innerWidth * dpr;
      canvas.height = window.innerHeight * dpr;
      ctx.setTransform(dpr, 0, 0, dpr, 0, 0);
    };
    resize();
    window.addEventListener("resize", resize);
  }

  function stepSparks(now) {
    ctx.clearRect(0, 0, window.innerWidth, window.innerHeight);
    sparks = sparks.filter((s) => now - s.start < s.duration);
    sparks.forEach((s) => {
      const p = (now - s.start) / s.duration;
      const eased = 1 - Math.pow(1 - p, 2);
      const dist = eased * s.radius;
      const len = s.size * (1 - p);
      const x1 = s.x + Math.cos(s.angle) * dist;
      const y1 = s.y + Math.sin(s.angle) * dist;
      const x2 = s.x + Math.cos(s.angle) * (dist + len);
      const y2 = s.y + Math.sin(s.angle) * (dist + len);
      ctx.strokeStyle = s.color;
      ctx.globalAlpha = 1 - p;
      ctx.lineWidth = 1.6;
      ctx.lineCap = "round";
      ctx.beginPath();
      ctx.moveTo(x1, y1);
      ctx.lineTo(x2, y2);
      ctx.stroke();
    });
    ctx.globalAlpha = 1;
    if (sparks.length) {
      rafId = requestAnimationFrame(stepSparks);
    } else {
      rafId = 0;
    }
  }

  document.querySelectorAll("[data-spark]").forEach((el) => {
    el.addEventListener("pointerdown", (event) => {
      ensureCanvas();
      const count = 8;
      const now = performance.now();
      for (let i = 0; i < count; i += 1) {
        sparks.push({
          x: event.clientX,
          y: event.clientY,
          angle: (Math.PI * 2 * i) / count + (Math.random() - 0.5) * 0.25,
          start: now,
          duration: 380,
          radius: 26,
          size: 8,
          color: i % 2 === 0 ? "#f5b951" : "#ffffff",
        });
      }
      if (!rafId) rafId = requestAnimationFrame(stepSparks);
    });
  });
}
