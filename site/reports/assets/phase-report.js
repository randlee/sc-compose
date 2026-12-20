(function () {
  "use strict";
  const B = document.body, card = document.getElementById("card");
  const $$ = (s, r) => Array.from((r || document).querySelectorAll(s));
  const esc = s => String(s || "").replace(/[&<>"]/g, c => ({ "&": "&amp;", "<": "&lt;", ">": "&gt;", '"': "&quot;" })[c]);
  const swap = (pre, val) => { B.className = B.className.split(" ").filter(c => !c.startsWith(pre)).concat(val ? [pre + val] : []).join(" "); };
  const mode = () => (B.classList.contains("cmp") ? "c" : "l");
  // ---- routing: #summary | #all | #all/<sprint> | #s/<sprint> | #s/<sprint>/<bar> ----
  function route() {
    const p = (location.hash.slice(1) || "summary").split("/");
    const v = ["summary", "all", "s"].includes(p[0]) ? p[0] : "summary";
    swap("v-", v); hideCard();
    $$(".blk.cur").forEach(e => e.classList.remove("cur"));
    const blk = p[1] && document.getElementById("b-" + p[1]);
    if (v === "s" && blk) blk.classList.add("cur");
    if (v === "s" && !blk) { location.hash = "#all"; return; }
    const bar = p[2] && document.getElementById(mode() + "-" + p[2]);
    requestAnimationFrame(() => {
      if (bar) {
        B.classList.remove("fo", ...$$("[data-ft]").map(b => "h-" + b.dataset.ft)); syncButtons();
        bar.scrollIntoView({ block: "center", inline: "center" });
        bar.classList.remove("pulse"); void bar.offsetWidth; bar.classList.add("pulse"); hl(bar);
      } else if (v === "all" && blk) blk.scrollIntoView({ block: "start" });
      else scrollTo(0, 0);
      updateMinimaps();
    });
  }
  addEventListener("hashchange", route);
  // ---- toolbar: zoom, time mode, type filters, flagged only, sort ----
  function syncButtons() {
    $$("[data-z]").forEach(b => b.setAttribute("aria-pressed", B.classList.contains("z-" + b.dataset.z)));
    $$("[data-ft]").forEach(b => b.setAttribute("aria-pressed", !B.classList.contains("h-" + b.dataset.ft)));
    $$("[data-fo]").forEach(b => b.setAttribute("aria-pressed", B.classList.contains("fo")));
    $$("[data-cmp]").forEach(b => (b.checked = B.classList.contains("cmp")));
  }
  function setZoom(z) {
    // keep the time at the centre of each visible scroller in view across zoom changes
    const keep = $$(".blk .sc").filter(s => s.offsetParent).map(s => [s, (s.scrollLeft + s.clientWidth / 2) / s.scrollWidth]);
    swap("z-", z); syncButtons();
    keep.forEach(([s, f]) => (s.scrollLeft = f * s.scrollWidth - s.clientWidth / 2));
    updateMinimaps();
  }
  document.addEventListener("click", e => {
    const t = e.target.closest("[data-z],[data-ft],[data-fo],.gh.lc,tr[data-href],.mm");
    if (!t) return;
    if (t.dataset.z) setZoom(t.dataset.z);
    else if (t.dataset.ft) { B.classList.toggle("h-" + t.dataset.ft); syncButtons(); }
    else if (t.hasAttribute("data-fo")) { B.classList.toggle("fo"); syncButtons(); }
    else if (t.classList.contains("gh")) t.closest(".blk").classList.toggle("c-" + t.dataset.role);
    else if (t.dataset.href && !e.target.closest("a")) location.hash = t.dataset.href;
    else if (t.classList.contains("mm")) {
      const r = t.getBoundingClientRect(), sc = t.parentNode.querySelector(".sc");
      const lab = sc.querySelector(".lc").offsetWidth;
      sc.scrollLeft = (e.clientX - r.left) / r.width * (sc.scrollWidth - lab) - (sc.clientWidth - lab) / 2;
    }
  });
  document.addEventListener("keydown", e => { if ((e.key === "Enter" || e.key === " ") && e.target.matches(".gh.lc")) { e.preventDefault(); e.target.click(); } });
  document.addEventListener("change", e => {
    if (e.target.matches("[data-cmp]")) { B.classList.toggle("cmp", e.target.checked); B.classList.toggle("lin", !e.target.checked); updateMinimaps(); }
    if (e.target.matches("[data-sort]")) swap("sort-", e.target.value === "order" ? "" : e.target.value);
  });

  // ---- minimap viewport per block ----
  function updateMinimap(sc) {
    const vp = sc.parentNode.querySelector(".mm .vp");
    if (!vp) return;
    const lab = sc.querySelector(".lc").offsetWidth, tw = sc.scrollWidth - lab;  // track only, label column excluded
    vp.style.left = (sc.scrollLeft / tw * 100) + "%";
    vp.style.width = Math.min(100, (sc.clientWidth - lab) / tw * 100) + "%";
  }
  function updateMinimaps() { $$(".blk .sc").forEach(s => s.offsetParent && updateMinimap(s)); }
  document.addEventListener("scroll", e => { if (e.target.classList && e.target.classList.contains("sc")) updateMinimap(e.target); }, { capture: true, passive: true });

  // ---- chain highlight: same QA round + same bead within the block (class toggles only) ----
  let cur = null;
  function unhl() {
    if (!cur) return;
    const blk = cur.closest(".blk"); blk.classList.remove("hov");
    $$(".hl,.hb", blk).forEach(e => e.classList.remove("hl", "hb")); cur = null;
  }
  function hl(bar) {
    if (bar === cur) return;
    unhl(); if (!bar) return; cur = bar;
    const blk = bar.closest(".blk"), g = bar.closest(".grid"), r = bar.dataset.r;
    blk.classList.add("hov");
    if (r !== "0") $$('[data-r="' + r + '"]', g).forEach(e => e.classList.add("hl"));
    $$(".bar", g).forEach(e => { if (e.dataset.b === bar.dataset.b) e.classList.add("hl", "hb"); });
  }

  // ---- hover / tap card, built from data- attributes ----
  let pinned = false;
  function showCard(el, x, y) {
    const d = el.dataset, meta = (d.m || "").split("\n").filter(Boolean).map(l => l.split("\t"));
    const st = d.st || "";  // bead status drives the pill colour
    card.innerHTML = '<div class="h"><span class="id">' + esc(d.id) + '</span><span class="pill ' + (st === "closed" ? "closed" : st === "open" ? "bad" : "") + '">' + esc(st) + "</span></div>" +
      '<div class="ttl">' + esc(d.ti) + "</div><dl>" + meta.map(m => "<dt>" + esc(m[0]) + "</dt><dd>" + esc(m[1]) + "</dd>").join("") + "</dl>" +
      (d.de ? '<div class="ds">' + esc(d.de) + "</div>" : "") + (d.lb ? '<div class="lb">' + esc(d.lb) + "</div>" : "") +
      (d.fl ? '<div class="fl">⚠ ' + esc(d.fl).replace(/\n/g, "\n⚠ ") + "</div>" : "");
    card.classList.add("on"); const w = card.offsetWidth, h = card.offsetHeight;
    let L = x + 14, T = y + 16;
    const rc = el.classList.contains("bar") && el.closest(".grid").querySelector(".rc.hl");
    if (rc) {  // keep the highlighted round column visible: put the card beside it
      const a = el.getBoundingClientRect(), r = rc.getBoundingClientRect();
      const right = Math.max(a.right, r.right) + 12, left = Math.min(a.left, r.left) - w - 12;
      L = right + w < innerWidth - 8 ? right : left > 8 ? left : L;
      T = y - h / 2;
    }
    if (L + w > innerWidth - 8) L = Math.max(8, x - w - 14);
    T = Math.max(8, Math.min(T, innerHeight - h - 8));
    card.style.transform = "translate(" + L + "px," + T + "px)";
  }
  function hideCard() { card.classList.remove("on"); pinned = false; unhl(); }
  const touch = matchMedia("(hover: none)").matches;
  let lastEl = null;
  document.addEventListener("mousemove", e => {
    if (touch || pinned) return;
    const el = e.target.closest("[data-card]");
    if (!el) { if (lastEl) { card.classList.remove("on"); unhl(); lastEl = null; } return; }
    if (el !== lastEl) { lastEl = el; hl(el.classList.contains("bar") ? el : null); }
    showCard(el, e.clientX, e.clientY);
  }, { passive: true });
  document.addEventListener("focusin", e => {
    const el = e.target.closest(".bar[data-card]");
    if (el) { const r = el.getBoundingClientRect(); hl(el); showCard(el, r.left, r.bottom); }
  });
  document.addEventListener("focusout", () => { if (!pinned) { card.classList.remove("on"); unhl(); } });
  document.addEventListener("click", e => {
    if (!touch) return;
    const el = e.target.closest(".bar[data-card]");
    if (!el) { if (pinned && !e.target.closest("#card")) hideCard(); return; }
    e.preventDefault(); hl(el); showCard(el, e.clientX, e.clientY); pinned = true;
    const over = el.getBoundingClientRect().bottom - (innerHeight - card.offsetHeight - 16);
    if (over > 0) scrollBy({ top: over, behavior: "smooth" });  // keep the tapped bar above the bottom sheet
  });
  addEventListener("scroll", () => { if (!pinned) card.classList.remove("on"); }, { passive: true });

  // ---- jump bar: mark the sprint block in view ----
  const chips = {}; $$(".jump nav a").forEach(a => (chips[a.dataset.key] = a));
  const io = new IntersectionObserver(es => es.forEach(x => {
    const a = chips[x.target.dataset.key];
    if (a && x.isIntersecting) { $$(".jump nav a.on").forEach(c => c.classList.remove("on")); a.classList.add("on"); a.scrollIntoView({ block: "nearest", inline: "nearest" }); }
  }), { rootMargin: "-130px 0px -60% 0px" });
  $$(".blk").forEach(b => io.observe(b));
  addEventListener("resize", updateMinimaps); B.classList.toggle("lin", !B.classList.contains("cmp"));
  if (matchMedia("(max-width: 720px)").matches) swap("z-", "6h");  // phones open at 6 h per screen
  syncButtons();
  route();
})();
