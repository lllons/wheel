const { event, core } = window.__TAURI__;
const svg = document.getElementById("wheel");
let wheel = null;

function el(parent, tag, attrs = {}, text) {
  const html = tag === "div";
  const node = document.createElementNS(html ? "http://www.w3.org/1999/xhtml" : "http://www.w3.org/2000/svg", tag);
  for (const [name, value] of Object.entries(attrs)) node.setAttribute(name, value);
  if (text !== undefined) node.textContent = text;
  parent.append(node);
  return node;
}

// Slice 0 is at the top, then clockwise. The origin is the centre of the wheel.
const point = (r, turn) => {
  const a = turn * 2 * Math.PI;
  return `${r * Math.sin(a)} ${-r * Math.cos(a)}`;
};

function slicePath(i, n, inner, outer) {
  // An SVG arc cannot draw a full circle, so a lone slice stops just short of one.
  const half = Math.min(0.5 / n, 0.4999);
  const [a, b, large] = [i / n - half, i / n + half, n === 1 ? 1 : 0];
  return `M${point(outer, a)}A${outer} ${outer} 0 ${large} 1 ${point(outer, b)}` +
    `L${point(inner, b)}A${inner} ${inner} 0 ${large} 0 ${point(inner, a)}Z`;
}

function label(kind, y, width, height) {
  const box = el(svg, "foreignObject", { x: -width / 2, y, width, height });
  return el(box, "div", { class: `label ${kind}` });
}

function draw(w) {
  const { outer, hub, apps, preview: [px, py, pw, ph] } = w;
  const n = apps.length;
  const mid = (outer + hub) / 2;
  const icon = Math.min(38, (outer - hub) * 0.5, ((2 * Math.PI * mid) / n) * 0.6);
  document.documentElement.style.setProperty("--accent", w.accent);
  svg.setAttribute("viewBox", `${-w.half} ${-w.half} ${w.half * 2} ${w.half * 2}`);
  svg.replaceChildren();

  el(svg, "circle", { class: "disc", r: outer });
  el(svg, "circle", { class: "hub", r: hub });
  w.slices = apps.map((app, i) => {
    if (n > 1) {
      const turn = (i + 0.5) / n;
      el(svg, "path", { class: "divider", d: `M${point(hub + 12, turn)}L${point(outer - 12, turn)}` });
    }
    const slice = el(svg, "path", { class: "slice", d: slicePath(i, n, hub, outer) });
    const [x, y] = point(mid, i / n).split(" ").map(Number);
    const item = el(svg, "g", { class: "item", transform: `translate(${x} ${y})` });
    el(item, "image", { href: app.icon, x: -icon / 2, y: -icon / 2 - 5, width: icon, height: icon });
    el(item, "text", { class: "number", y: icon / 2 + 9 }, i + 1);
    if (app.count > 1) {
      const badge = el(item, "g", { class: "badge", transform: `translate(${icon / 2} ${-icon / 2 - 4})` });
      el(badge, "circle", { r: 8 });
      el(badge, "text", { y: 3.5 }, app.count);
    }
    return slice;
  });
  if (w.current) {
    const half = Math.min(0.5 / n, 0.06);
    el(svg, "path", { class: "current", d: `M${point(outer, -half)}A${outer} ${outer} 0 0 1 ${point(outer, half)}` });
  }

  w.name = label("name", py - 32, hub * 1.45, 26);
  w.title = label("title", py + ph + 8, hub * 1.35, 18);
  const big = Math.min(pw, ph) * 0.7;
  w.fallback = el(svg, "image", { x: px + (pw - big) / 2, y: py + (ph - big) / 2, width: big, height: big });
}

function select(s) {
  const app = wheel.apps[s.selected];
  wheel.slices.forEach((slice, i) => slice.classList.toggle("on", i === s.selected));
  wheel.name.textContent = app.name;
  wheel.title.textContent = app.count > 1 ? `${s.window + 1}/${app.count}  ${s.title}` : s.title;
  wheel.fallback.setAttribute("href", app.icon);
  wheel.fallback.style.display = s.preview ? "none" : "";
}

event.listen("open", ({ payload }) => {
  wheel = payload;
  draw(wheel);
  select(wheel.selection);
  svg.classList.add("open");
});

event.listen("select", ({ payload }) => wheel && select(payload));

event.listen("close", () => {
  wheel = null;
  svg.classList.remove("open");
  svg.replaceChildren();
  // Hide only once the empty frame is painted, so the next open never flashes the old wheel.
  requestAnimationFrame(() => requestAnimationFrame(() => core.invoke("hide_wheel")));
});

addEventListener("contextmenu", (e) => e.preventDefault());
