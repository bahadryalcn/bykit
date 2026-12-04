const demo = document.querySelector("[data-demo]");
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

if (navigator.clipboard?.writeText) {
  const status = document.querySelector("#copy-status");
  document.querySelectorAll("[data-copy]").forEach((button) => {
    const command = document.getElementById(button.dataset.copy);
    let resetTimer;
    button.hidden = false;
    button.addEventListener("click", async () => {
      clearTimeout(resetTimer);
      try {
        await navigator.clipboard.writeText(command.textContent.trim());
        button.textContent = "Copied";
        status.textContent = "Command copied.";
      } catch {
        button.textContent = "Try again";
        status.textContent = "Clipboard unavailable. Select the command to copy it.";
      }
      resetTimer = setTimeout(() => {
        button.textContent = "Copy";
        status.textContent = "";
      }, 2200);
    });
  });
}
