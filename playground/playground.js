// Dicto.rs Playground: Editor links, Live-Vorschau rechts, Compiler als WebAssembly.
import { loadDicto, devBackend } from "./dicto-wasm.js";
import { EXAMPLES } from "./examples.js";

const $ = (id) => document.getElementById(id);
const src = $("src"), hl = $("hl"), gutter = $("gutter"), errors = $("errors");
const statusEl = $("status"), preview = $("preview"), select = $("example");

// ───────────── Texte der Oberfläche ─────────────
const UI = {
  en: {
    tagline: "Write web apps the way you'd describe them.",
    example: "Example", share: "Share", preview: "Preview", reset: "Reset preview",
    compiled: (ms) => `✔ compiled in ${ms} ms`, failed: (n) => `✖ ${n} ${n === 1 ? "error" : "errors"}`,
    copied: "Link copied!", loading: "Loading compiler …", stale: "Showing the last working version",
    noWasm: "The compiler couldn't be loaded. Please try again later.",
  },
  de: {
    tagline: "Web-Apps schreiben, als würdest du sie beschreiben.",
    example: "Beispiel", share: "Teilen", preview: "Vorschau", reset: "Vorschau zurücksetzen",
    compiled: (ms) => `✔ übersetzt in ${ms} ms`, failed: (n) => `✖ ${n} Fehler`,
    copied: "Link kopiert!", loading: "Lade Compiler …", stale: "Zeigt den letzten funktionierenden Stand",
    noWasm: "Der Compiler konnte nicht geladen werden. Bitte später nochmal versuchen.",
  },
};

let lang = (localStorageGet("dicto-lang") || navigator.language || "en").toLowerCase().startsWith("de") ? "de" : "en";
let compiler = null;
let current = EXAMPLES[0];
let lastHtml = "";
let files = {};

function localStorageGet(k) { try { return localStorage.getItem(k); } catch { return null; } }
function localStorageSet(k, v) { try { localStorage.setItem(k, v); } catch { /* egal */ } }

function applyUi() {
  document.documentElement.lang = lang;
  for (const el of document.querySelectorAll("[data-t]")) el.textContent = UI[lang][el.dataset.t];
  for (const b of document.querySelectorAll(".seg button")) b.classList.toggle("on", b.dataset.lang === lang);
  select.innerHTML = "";
  for (const ex of EXAMPLES) select.append(new Option(ex.title[lang], ex.id));
  select.value = current.id;
  preview.parentElement.dataset.stale = UI[lang].stale;
}

// ───────────── Syntax-Highlighting ─────────────
const KW = /\b(if|otherwise|else|when|for|each|every|where|sorted|by|descending|clicked|pressed)\b/;
const DEF = /^(\s*)(page|description|language|remember|keep|make|screen|api|use|theme|icon)\b/;
const RULES = [
  ["cmt", /#.*/y],
  ["str", /"[^"]*"?|„[^“”]*[“”]?/y],
  ["tag", /\b(heading|button|input|checkbox|card|details|question|link|image|text|title|stat|badge|progress|table|grid|icon|chart|bar|line|date|email|choice|dropdown|textarea|area|code)\b/y],
  ["kw", /\b(show|page|language|accent|navigation|check|api|use|key|env|header|query|answer|remember|keep|make|screen|if|otherwise|else|when|for|each|every|where|sorted|by|descending|clicked|pressed|with|called|as|from|to|at|in|hint|described|left|top|required|keeping|last|all|over|per|page)\b/y],
  ["act", /\b(add|remove|clear|set|increase|decrease|toggle|sort|reverse|shuffle|reload|send|update|delete|go|back|notify|copy|confirm)\b/y],
  ["const", /\b(true|false|yes|no|nothing|empty|list|is|not|and|or|than|greater|less|number|of|contains|current|time|date|days|until|since|loading|online|offline|green|red|blue|orange|gray|grey|purple|yellow|pink|indigo|teal|bold|italic|small|big|crossed|seconds?|minutes?|hours?)\b/y],
  ["num", /\b\d+(\.\d+)?\b/y],
];
const esc = (s) => s.replace(/&/g, "&amp;").replace(/</g, "&lt;").replace(/>/g, "&gt;");

function highlightString(s) {
  // Platzhalter {…} im Text hervorheben
  return esc(s).replace(/\{\{|\}\}|\{[^{}]*\}/g, (m) => (m.length === 2 && m[0] === m[1] ? m : `<span class="t-interp">${m}</span>`));
}

function highlightLine(line) {
  let out = "", i = 0;
  while (i < line.length) {
    let hit = false;
    for (const [cls, re] of RULES) {
      re.lastIndex = i;
      const m = re.exec(line);
      if (m && m.index === i && m[0].length) {
        out += cls === "str" ? `<span class="t-str">${highlightString(m[0])}</span>` : `<span class="t-${cls}">${esc(m[0])}</span>`;
        i += m[0].length;
        hit = true;
        break;
      }
    }
    if (!hit) {
      const m = /^[\p{L}\p{N}_]+|^./u.exec(line.slice(i));
      out += esc(m[0]);
      i += m[0].length;
    }
  }
  return out;
}

function renderEditor() {
  const lines = src.value.split("\n");
  hl.innerHTML = lines.map(highlightLine).join("\n") + "\n";
  gutter.innerHTML = `<div class="gutter-inner">${lines.map((_, i) => i + 1).join("\n")}</div>`;
  syncScroll();
}

function syncScroll() {
  hl.style.transform = `translate(${-src.scrollLeft}px, ${-src.scrollTop}px)`;
  const g = gutter.firstElementChild;
  if (g) g.style.transform = `translateY(${-src.scrollTop}px)`;
}

// ───────────── Editor-Komfort ─────────────
src.addEventListener("scroll", syncScroll);
src.addEventListener("keydown", (e) => {
  const { selectionStart: a, selectionEnd: b, value: v } = src;
  if (e.key === "Tab" && !e.shiftKey) {
    e.preventDefault();
    src.setRangeText("    ", a, b, "end");
    changed();
  } else if (e.key === "Enter" && !e.isComposing) {
    // Einrückung übernehmen, nach `:` eine Stufe tiefer
    const lineStart = v.lastIndexOf("\n", a - 1) + 1;
    const line = v.slice(lineStart, a);
    let indent = /^\s*/.exec(line)[0];
    if (/:\s*(#.*)?$/.test(line)) indent += "    ";
    e.preventDefault();
    src.setRangeText("\n" + indent, a, b, "end");
    changed();
  } else if (e.key === "Backspace" && a === b && a > 0) {
    // Vier Leerzeichen auf einmal löschen
    const lineStart = v.lastIndexOf("\n", a - 1) + 1;
    const before = v.slice(lineStart, a);
    if (before.length && /^ +$/.test(before) && before.length % 4 === 0) {
      e.preventDefault();
      src.setRangeText("", a - 4, a, "end");
      changed();
    }
  } else if ((e.ctrlKey || e.metaKey) && e.key === "s") {
    e.preventDefault();
    share();
  }
});
src.addEventListener("input", changed);

let timer = 0;
function changed() {
  renderEditor();
  clearTimeout(timer);
  timer = setTimeout(compile, 160);
}

// ───────────── Übersetzen & Vorschau ─────────────
// Virtuelle Dateien: `remember … from "x.json"` liest, `send … to "x.json"` schreibt – alles im Speicher.
function fileShim() {
  return `<script>(()=>{const files=${JSON.stringify(files).replace(/</g, "\\u003c")};const real=window.fetch.bind(window);
window.fetch=async(url,opt={})=>{const u=String(url).replace(/^\\.?\\//,"");
if(u.startsWith("__dicto/api/"))return new Response(${JSON.stringify(apiNote())},{status:503,headers:{"Content-Type":"text/plain"}});
if(u==="__dicto/checks"){const c=${JSON.stringify(simulatedChecks())};return new Response(JSON.stringify(c),{status:200});}
if(!/^[a-z][a-z0-9+.-]*:/i.test(u)&&(Object.prototype.hasOwnProperty.call(files,u)||/\\.json$/.test(u))){
 if(opt.method==="POST"||opt.method==="PUT"){files[u]=JSON.parse(opt.body);parent.postMessage({dictoFiles:files},"*");return new Response('{"ok":true}',{status:200});}
 if(u in files)return new Response(JSON.stringify(files[u]),{status:200,headers:{"Content-Type":"application/json"}});
 return new Response("not found",{status:404});}
return real(url,opt);};})();<\/script>`;
}

// APIs laufen über den Server (wegen der Schlüssel) – den gibt es im Playground nicht.
function apiNote() {
  return /^language\s+"de/m.test(src.value)
    ? "APIs laufen über den Server, damit Schlüssel geheim bleiben – im Playground nicht verfügbar. Probier `dicto dev`."
    : "APIs go through the server so keys stay secret – not available in the playground. Try `dicto dev`.";
}

// Im Playground gibt es keinen Server – `check …`-Ergebnisse werden deshalb simuliert.
function simulatedChecks() {
  const names = [...src.value.matchAll(/^check\s+"([^"]*)"\s+as\s+"([^"]*)"/gm)];
  return names.map(([, url, name], i) => {
    const online = i !== 2;
    return {
      name, url, online, status: online ? 200 : null, ms: online ? 40 + ((i * 137) % 900) : 0, checked: Date.now(),
      problem: online ? null : lang === "de" ? "Verbindung abgelehnt (simuliert)" : "Connection refused (simulated)",
    };
  });
}

window.addEventListener("message", (e) => {
  if (e.source === preview.contentWindow && e.data && e.data.dictoFiles) files = e.data.dictoFiles;
});

function compile() {
  if (!compiler) return;
  const t0 = performance.now();
  let res;
  try {
    res = compiler.compile(src.value, lang);
  } catch (err) {
    res = { ok: false, errors: String(err), count: 1 };
  }
  const ms = Math.max(1, Math.round(performance.now() - t0));
  localStorageSet("dicto-code", src.value);
  if (res.ok) {
    statusEl.textContent = UI[lang].compiled(ms);
    statusEl.className = "status ok";
    errors.hidden = true;
    preview.parentElement.classList.remove("stale", "empty");
    if (res.html !== lastHtml) {
      lastHtml = res.html;
      preview.srcdoc = res.html.replace("<head>", "<head>" + fileShim());
    }
  } else {
    statusEl.textContent = UI[lang].failed(res.count);
    statusEl.className = "status bad";
    errors.textContent = res.errors;
    errors.hidden = false;
    // Vorschau zeigt den letzten funktionierenden Stand – sichtbar abgedunkelt.
    // Bei einem frisch geladenen Beispiel ohne funktionierenden Stand: leer statt einer fremden App.
    if (lastHtml === "") {
      lastHtml = "<!-- leer -->";
      preview.srcdoc = "<!DOCTYPE html><title></title>";
      preview.parentElement.classList.add("empty");
    }
    preview.parentElement.classList.add("stale");
  }
}

function load(example, code) {
  current = example;
  files = structuredClone(example.files || {});
  src.value = code ?? example.code[lang];
  select.value = example.id;
  lastHtml = "";
  renderEditor();
  compile();
}

// ───────────── Teilen ─────────────
const b64 = {
  enc: (bytes) => btoa(String.fromCharCode(...bytes)).replace(/\+/g, "-").replace(/\//g, "_").replace(/=+$/, ""),
  dec: (s) => Uint8Array.from(atob(s.replace(/-/g, "+").replace(/_/g, "/")), (c) => c.charCodeAt(0)),
};

async function pack(text) {
  const bytes = new TextEncoder().encode(text);
  if (!("CompressionStream" in window)) return "p" + b64.enc(bytes);
  const stream = new Blob([bytes]).stream().pipeThrough(new CompressionStream("deflate-raw"));
  return "z" + b64.enc(new Uint8Array(await new Response(stream).arrayBuffer()));
}

async function unpack(s) {
  const bytes = b64.dec(s.slice(1));
  if (s[0] === "p") return new TextDecoder().decode(bytes);
  const stream = new Blob([bytes]).stream().pipeThrough(new DecompressionStream("deflate-raw"));
  return new TextDecoder().decode(await new Response(stream).arrayBuffer());
}

async function share() {
  const url = `${location.origin}${location.pathname}#code=${await pack(src.value)}`;
  history.replaceState(null, "", url);
  try { await navigator.clipboard.writeText(url); } catch { /* Link steht ohnehin in der Adresszeile */ }
  toast(UI[lang].copied);
}

function toast(msg) {
  const t = $("toast");
  t.textContent = msg;
  t.hidden = false;
  clearTimeout(toast.t);
  toast.t = setTimeout(() => (t.hidden = true), 1800);
}

// ───────────── Bedienelemente ─────────────
select.addEventListener("change", () => load(EXAMPLES.find((x) => x.id === select.value)));
$("share").addEventListener("click", share);
$("reset").addEventListener("click", () => {
  files = structuredClone(current.files || {});
  lastHtml = "";
  compile();
});
for (const b of document.querySelectorAll(".seg button")) {
  b.addEventListener("click", () => {
    const untouched = src.value === current.code[lang];
    lang = b.dataset.lang;
    localStorageSet("dicto-lang", lang);
    applyUi();
    if (untouched) load(current);
    else { lastHtml = ""; compile(); }
  });
}

// ───────────── Start ─────────────
applyUi();
statusEl.textContent = UI[lang].loading;

(async () => {
  try {
    compiler = await loadDicto(new URL("dicto.wasm", import.meta.url));
  } catch (err) {
    if (["localhost", "127.0.0.1"].includes(location.hostname)) compiler = devBackend();
    else {
      statusEl.textContent = UI[lang].noWasm;
      statusEl.className = "status bad";
      console.error(err);
      return;
    }
  }
  document.body.dataset.compiler = compiler.kind;
  const m = /#code=([\w-]+)/.exec(location.hash);
  if (m) {
    try { return load(current, await unpack(m[1])); } catch { /* kaputter Link → Beispiel zeigen */ }
  }
  const saved = localStorageGet("dicto-code");
  load(current, saved && saved.trim() ? saved : undefined);
})();
