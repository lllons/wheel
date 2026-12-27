const { invoke } = window.__TAURI__.core;
const $ = (id) => document.getElementById(id);
const fields = ["enabled", "startup", "size", "delay"];
let settings;

function fill() {
  for (const id of fields) {
    if ($(id).type === "checkbox") $(id).checked = settings[id];
    else $(id).value = settings[id];
  }
  labels();
}

function labels() {
  document.querySelector("[for=size]").textContent = `${$("size").value} px`;
  document.querySelector("[for=delay]").textContent = `${$("delay").value} ms`;
}

async function save() {
  for (const id of fields) settings[id] = $(id).type === "checkbox" ? $(id).checked : Number($(id).value);
  $("error").textContent = "";
  try {
    await invoke("save_settings", { settings });
  } catch (error) {
    $("error").textContent = error;
    settings = (await invoke("load_settings")).settings;
    fill();
  }
}

function appRow({ name, icon }) {
  const row = document.createElement("label");
  row.className = "row";
  const image = document.createElement("img");
  image.alt = "";
  if (icon) image.src = icon;
  else image.style.visibility = "hidden";
  const text = document.createElement("span");
  text.textContent = name;
  const box = document.createElement("input");
  box.type = "checkbox";
  box.checked = settings.hidden.includes(name);
  box.onchange = () => {
    settings.hidden = settings.hidden.filter((hidden) => hidden !== name);
    if (box.checked) settings.hidden.push(name);
    save();
  };
  row.append(image, text, box);
  $("apps").append(row);
}

(async () => {
  const data = await invoke("load_settings");
  settings = data.settings;
  document.documentElement.style.setProperty("--accent", data.accent);
  fill();
  const open = new Set(data.apps.map((app) => app.name));
  const closed = settings.hidden.filter((name) => !open.has(name));
  [...data.apps, ...closed.map((name) => ({ name }))]
    .sort((a, b) => a.name.localeCompare(b.name))
    .forEach(appRow);
  for (const id of fields) {
    $(id).addEventListener("input", labels);
    $(id).addEventListener("change", save);
  }
})();
