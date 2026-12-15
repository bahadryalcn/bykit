import "./highway.js";

const mobileNav = document.querySelector("#mobile-nav");
mobileNav?.addEventListener("click", event => {
  if (event.target.closest("a")) mobileNav.hidePopover?.();
});

const reducedMotion = window.matchMedia("(prefers-reduced-motion: reduce)").matches;

// Give browsers without scroll timelines a single entrance on first sight.
if (!reducedMotion && "IntersectionObserver" in window &&
    !CSS.supports("(animation-timeline: view()) and (animation-range: cover 0% cover 25%)")) {
  const observer = new IntersectionObserver(entries => {
    for (const { target, isIntersecting } of entries) {
      if (!isIntersecting) continue;
      observer.unobserve(target);
      target.classList.add("entered");
    }
  });
  for (const element of document.querySelectorAll(".output-flow, .hero-intro, .terminal, .section-heading > h2, [data-reveal]")) {
    observer.observe(element);
  }
}
/* ===== Terminal Tabs (accessible) ===== */
const demo = document.querySelector("[data-demo]");
if (demo) {
  const tabList = demo.querySelector('[role="tablist"]');
  const tabs = [...tabList.querySelectorAll('[role="tab"]')];
  const panels = tabs.map((tab) => document.getElementById(tab.getAttribute("aria-controls")));
  const exampleLinks = [
    ["Synthetic test log", "benchmarks.html#logs"],
    ["Source code", "benchmarks.html#symbol"],
    ["Browser sessions", "benchmarks.html#sessions"],
  ];

  function activateTab(index) {
    const [label, destination] = exampleLinks[index];
    demo.querySelector(".terminal-footer > span").textContent = label;
    demo.querySelector(".terminal-footer a").href = destination;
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
    if (index >= 0) activateTab(index);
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
        const method = /^(npm|sh|ps|brew|cargo|skill)-command$/.exec(command.id)?.[1];
        if (method) {
          // Never send clipboard contents or let analytics change copy feedback.
          Promise.resolve().then(() => window.umami?.track?.(
            method === "skill" ? "setup_copy" : "install_copy", { method }
          )).catch(() => {});
        }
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
