// Runs the real UI from ../ui with made-up apps, so the artwork always matches the product.
const query = new URLSearchParams(location.search);
document.documentElement.style.colorScheme = query.get("theme") || "dark";
const tile = (color, glyph) => "data:image/svg+xml," + encodeURIComponent(
  `<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 48 48"><rect x="3" y="3" width="42" height="42" rx="11" fill="${color}"/><g fill="none" stroke="#fff" stroke-width="3.2" stroke-linecap="round" stroke-linejoin="round">${glyph}</g></svg>`);
const apps = [
  ["Editor", "Untitled project", "#3b6fd8", '<path d="M18 17l-7 7 7 7M30 17l7 7-7 7"/>'],
  ["Browser", "Weekend plans", "#0f9a8a", '<circle cx="24" cy="24" r="12"/><path d="M12 24h24M24 12c-7 7-7 17 0 24M24 12c7 7 7 17 0 24"/>'],
  ["Music", "Now playing", "#d6456b", '<path d="M19 32V15l14-3v17"/><circle cx="16" cy="32" r="3"/><circle cx="30" cy="29" r="3"/>'],
  ["Files", "Documents", "#d9941e", '<path d="M11 33V15h9l3 4h14v14z"/>'],
  ["Calendar", "This week", "#c2502e", '<rect x="12" y="14" width="24" height="21" rx="3"/><path d="M12 21h24M18 11v5M30 11v5"/>'],
  ["Chat", "Design team", "#7257d6", '<path d="M12 14h24v16H22l-7 6v-6h-3z"/>'],
  ["Terminal", "wheel", "#39404f", '<path d="M13 17l7 7-7 7M24 32h11"/>'],
  ["Mail", "Inbox", "#2a8fc4", '<rect x="11" y="15" width="26" height="19" rx="3"/><path d="M12 17l12 9 12-9"/>'],
].map(([name, title, color, glyph]) => ({ name, title, icon: tile(color, glyph), count: name === "Files" ? 2 : 1, color }));
const accent = "#5b8def";
const handlers = {};
const sampleSettings = { enabled: true, startup: true, size: 440, delay: 150, hidden: ["Music"] };
window.__TAURI__ = {
  event: { listen: (name, handler) => (handlers[name] = handler) },
  core: { invoke: async () => ({ settings: sampleSettings, accent, apps }) },
};
