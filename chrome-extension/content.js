(() => {
  const STYLE_ID = "omni-drive-style";
  const BUTTON_ID = "omni-drive-folder";
  const ITEM_ATTR = "data-omni-download-ready";

  const addStyle = () => {
    if (document.getElementById(STYLE_ID)) return;
    const style = document.createElement("style");
    style.id = STYLE_ID;
    style.textContent = `
      .omni-drive-item-button { position:absolute!important; top:var(--omni-y,6px)!important; right:var(--omni-x,42px)!important; z-index:5!important; }
      .omni-drive-header-button { position:fixed!important; z-index:99!important; height:32px!important; }
      .omni-drive-button { border:1px solid #48d6c5!important; border-radius:8px!important; background:#1d343a!important; color:#e8ffff!important; padding:7px 10px!important; font:600 12px Segoe UI,sans-serif!important; box-shadow:0 3px 12px #0004!important; cursor:pointer!important; white-space:nowrap!important; }
      .omni-drive-button:disabled { opacity:.75!important; cursor:wait!important; }
    `;
    document.documentElement.appendChild(style);
  };

  const send = (button, url, idleLabel) => {
    button.disabled = true;
    button.textContent = "Sending…";
    let settled = false;
    const finish = (response, error) => {
      if (settled) return;
      settled = true;
      clearTimeout(timer);
      button.disabled = false;
      if (error || !response?.ok) {
        button.textContent = "Try again";
        button.title = error || response?.error || "Omni did not confirm the request.";
        setTimeout(() => { if (button.isConnected && !button.disabled) button.textContent = idleLabel; }, 4500);
      } else {
        button.textContent = "Sent ✓";
        button.title = "Sent to Omni Explorer.";
        setTimeout(() => { if (button.isConnected) button.textContent = idleLabel; }, 2400);
      }
    };
    const timer = setTimeout(() => finish(null, "Omni did not respond. Check that Omni Explorer is open, then try again."), 12000);
    try {
      chrome.runtime.sendMessage({ type: "download", url }, response => {
        const error = chrome.runtime.lastError?.message;
        finish(response, error);
      });
    } catch (error) {
      finish(null, String(error));
    }
  };

  const makeButton = (label, className, urlForButton) => {
    const button = document.createElement("button");
    button.type = "button";
    button.className = `omni-drive-button ${className}`;
    button.textContent = label;
    for (const type of ["mousedown","pointerdown","dblclick","mouseup"]) {
      button.addEventListener(type, e => e.stopPropagation());
    }
    button.addEventListener("click", event => {
      if (!event.isTrusted || !enabled) return;
      event.preventDefault();
      event.stopPropagation();
      const url = urlForButton();
      if (url) send(button, url, label);
    }, true);
    return button;
  };

  let enabled = true;
  const folderPath = /^\/drive\/(?:u\/\d+\/)?folders\/[\w-]{10,200}\/?$/;
  const folder = makeButton("↓ Download folder", "omni-drive-header-button",
    () => {
      if (!folderPath.test(location.pathname)) return null;
      const url = new URL(location.href);
      const suffix = /\s+[-–]\s+Google Drive.*$/;
      if (suffix.test(document.title)) {
        url.hash = "omni-name=" + encodeURIComponent(document.title.replace(suffix, "").trim());
      }
      return url.href;
    });
  folder.id = BUTTON_ID;
  folder.title = "Download this folder with Omni Explorer";

  function positionFolder() {
    if (!enabled || !folderPath.test(location.pathname)) {
      folder.remove();
      return;
    }
    const title = document.title.replace(/\s+[-–]\s+Google Drive.*$/, "").trim();
    let anchor;
    for (const el of document.querySelectorAll('span,h1,[role="heading"],[role="button"],[aria-haspopup],[aria-current]')) {
      if (!title || el.childElementCount > 5 || el.textContent.trim() !== title ||
          el.closest('[role="grid"],[role="tree"],[role="complementary"],aside')) continue;
      const r = el.getBoundingClientRect();
      if (r.width && r.height && r.top >= 0 && r.top < 190 && r.left < innerWidth * .78 &&
          (!anchor || r.top < anchor.top)) anchor = r;
    }
    if (!folder.isConnected) document.body.append(folder);
    const x = anchor ? anchor.right + 72 : innerWidth * .46;
    const y = anchor ? (anchor.top + anchor.bottom)/2 - 16 : 82;
    folder.style.left = Math.max(4,Math.min(x,innerWidth-165))+"px";
    folder.style.top = Math.max(4,y)+"px";
  }

  function addItems() {
    const seen = new Set();
    for (const el of document.querySelectorAll('main [data-id], [role="main"] [data-id]')) {
      const id = el.dataset.id;
      if (!/^[\w-]{10,200}$/.test(id) || !el.closest('[role="grid"], [role="listbox"]') || el.closest('[role="tree"],aside,[role="complementary"]')) continue;
      const card = el.closest('[role="row"][data-id]') || el.closest('[role="gridcell"],[role="row"],[role="listitem"]') || el;
      if (seen.has(card)) continue;
      const rect = card.getBoundingClientRect();
      if (rect.width < 90 || rect.height < 32 || rect.bottom < -200 || rect.top > innerHeight+200) continue;
      seen.add(card);
      const existing = card.querySelector(':scope > .omni-drive-item-button');
      if (existing?.dataset.target === id && existing.source === el) continue;
      existing?.remove();
      if (getComputedStyle(card).position === "static") card.style.position = "relative";
      const button = makeButton("↓", "omni-drive-item-button", () => {
        if (el.dataset.id !== id || !card.contains(el)) return null;
        const dir = card.querySelector('[data-mime-type*="apps.folder"],[aria-label^="Folder " i],a[href*="/folders/"]') ||
          /\bfolder\b/i.test(card.getAttribute("aria-label") || "") || el.dataset.mimeType?.endsWith(".folder");
        const url = location.origin + (dir ? "/drive/folders/"+id : "/file/d/"+id+"/view");
        const name = card.querySelector('.KL4NAf, [data-tooltip]')?.textContent.trim() ||
          card.getAttribute("aria-label")?.split(", ")[0]?.trim();
        return name ? url + "#omni-name=" + encodeURIComponent(name) : url;
      });
      button.dataset.target = id;
      button.source = el;
      button.setAttribute("aria-label","Download this item with Omni Explorer");
      button.title = "Download with Omni Explorer";
      if (rect.height > 110) {
        button.style.setProperty("--omni-y","52px");
        button.style.setProperty("--omni-x","14px");
      }
      card.append(button);
    }
    for (const button of document.querySelectorAll(".omni-drive-item-button")) {
      if (!seen.has(button.parentElement)) button.remove();
    }
  }

  let pending = false;
  function schedule() {
    if (pending) return;
    pending = true;
    requestAnimationFrame(() => {
      pending = false;
      if (!document.body) return;
      addStyle();
      positionFolder();
      if (enabled) addItems();
      else document.querySelectorAll(".omni-drive-item-button").forEach(b => b.remove());
    });
  }
  function settings() {
    if (!chrome.runtime?.id || document.hidden) return;
    chrome.runtime.sendMessage({type:"status"}).then(result => {
      if (result?.ok) enabled = result.enabled !== false;
      schedule();
    }).catch(() => {});
  }
  new MutationObserver(schedule).observe(document.documentElement, {
    childList:true, subtree:true, attributes:true, attributeFilter:["data-id"]
  });
  window.addEventListener("resize", schedule);
  document.addEventListener("scroll", schedule, true);
  document.addEventListener("visibilitychange",settings);
  setInterval(schedule, 1500);
  setInterval(settings, 30000);
  schedule();
  settings();
})();
