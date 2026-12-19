// Dicto Runtime – führt den vom Compiler erzeugten Syntaxbaum im Browser aus.
// Prinzip: Zustand ändern → Seite neu beschreiben → nur die Unterschiede ins echte DOM übernehmen.
(() => {
  "use strict";
  const app = window.__DICTO__;
  const DEV = window.__DICTO_DEV__;
  const root = document.getElementById("app");
  const state = Object.create(null);
  const loadErrors = Object.create(null);
  const loading = new Set();
  const components = Object.create(null);
  for (const c of app.components) components[c.name] = c;
  const COLORS = ["green", "red", "blue", "orange", "gray", "purple", "yellow", "pink"];

  // Eingebaute Texte in der Sprache der App (`language "de"`), sonst in der des Browsers.
  const LANG = String(app.lang || navigator.language || "en");
  const DE = LANG.toLowerCase().startsWith("de");
  const T = DE
    ? {
        yes: "ja", no: "nein", ok: "OK", cancel: "Abbrechen", empty: "Keine Einträge", noData: "Noch keine Daten", copy: "Kopieren", copied: "Kopiert ✓", copyFailed: "Kopieren hat nicht geklappt.", choose: "Bitte wählen …",
        required: (f) => `Bitte „${f}“ ausfüllen.`, badEmail: "Bitte eine gültige E-Mail-Adresse eingeben.",
        loadFailed: (u, m) => `„${u}“ konnte nicht geladen werden: ${m}`,
        requestFailed: (u, m) => `Anfrage an „${u}“ hat nicht geklappt: ${m}`,
        offline: "keine Verbindung",
        apiNeedsServer: "APIs funktionieren nur mit `dicto dev` oder `dicto serve`.",
        checksNeedServer: "Server-Checks funktionieren nur mit `dicto dev` oder `dicto serve`.",
        loop: (n) => `Der Baustein „${n}“ ruft sich endlos selbst auf.`,
        nav: "Seiten", dark: "Dunkles Design", light: "Helles Design", skip: "Zum Inhalt springen",
      }
    : {
        yes: "yes", no: "no", ok: "OK", cancel: "Cancel", empty: "No entries", noData: "No data yet", copy: "Copy", copied: "Copied ✓", copyFailed: "Copying didn't work.", choose: "Please choose …",
        required: (f) => `Please fill in "${f}".`, badEmail: "Please enter a valid email address.",
        loadFailed: (u, m) => `Couldn't load "${u}": ${m}`,
        requestFailed: (u, m) => `Request to "${u}" failed: ${m}`,
        offline: "no connection",
        apiNeedsServer: "APIs only work with `dicto dev` or `dicto serve`.",
        checksNeedServer: "Server checks only work with `dicto dev` or `dicto serve`.",
        loop: (n) => `The component "${n}" keeps calling itself.`,
        nav: "Pages", dark: "Dark theme", light: "Light theme", skip: "Skip to content",
      };
  const numberFormat = new Intl.NumberFormat(LANG, { maximumFractionDigits: 2 });

  // Sicherheit: Links und Bilder dürfen keinen Code ausführen (`javascript:` & Co.).
  function safeUrl(value, image) {
    const s = String(value ?? "").trim();
    const probe = s.replace(/[\u0000- \u007f]/g, "");
    const m = /^([a-z][a-z0-9+.-]*):/i.exec(probe);
    if (!m) return s; // relative Adresse
    const scheme = m[1].toLowerCase();
    if (["http", "https"].includes(scheme)) return s;
    if (!image && ["mailto", "tel"].includes(scheme)) return s;
    if (image && /^data:image\/(png|jpe?g|gif|webp|avif);/i.test(probe)) return s;
    return image ? "" : "#";
  }

  // ───────────── Werte ─────────────
  const isNumLike = (v) => typeof v === "number" || (typeof v === "string" && v.trim() !== "" && !isNaN(Number(v)));
  const num = (v) => (isNumLike(v) ? Number(v) : 0);
  const truthy = (v) => (Array.isArray(v) ? v.length > 0 : !!v);
  const isEmpty = (v) =>
    v == null ||
    (Array.isArray(v) ? v.length === 0
      : typeof v === "string" ? v.trim() === ""
      : typeof v === "object" ? Object.keys(v).length === 0
      : false);
  const str = (v) => {
    if (v == null) return "";
    if (typeof v === "number") return Number.isFinite(v) ? numberFormat.format(v) : "";
    if (typeof v === "boolean") return v ? T.yes : T.no;
    if (Array.isArray(v)) return v.map(str).join(", ");
    if (typeof v === "object") return str(v.name ?? v.title ?? v.text ?? JSON.stringify(v));
    return String(v);
  };
  const eq = (a, b) => {
    if (isNumLike(a) && isNumLike(b)) return Number(a) === Number(b);
    if ((a && typeof a === "object") || (b && typeof b === "object")) return a === b;
    return str(a).toLowerCase() === str(b).toLowerCase();
  };
  // Sortieren: Zahlen nach Größe, Ja/Nein (nein zuerst), Texte alphabetisch.
  const compare = (a, b) => {
    if (typeof a === "boolean") a = Number(a);
    if (typeof b === "boolean") b = Number(b);
    return isNumLike(a) && isNumLike(b)
      ? Number(a) - Number(b)
      : str(a).localeCompare(str(b), LANG, { sensitivity: "base", numeric: true });
  };
  // `server is online`: Feld `online` ist wahr – oder `status`/`state`/`type` ist "online".
  const adj = (v, word) => {
    const w = word.toLowerCase();
    if (v && typeof v === "object" && !Array.isArray(v)) {
      for (const k of Object.keys(v)) if (k.toLowerCase() === w) return truthy(v[k]);
      for (const k of ["status", "state", "type"]) if (typeof v[k] === "string" && v[k].toLowerCase() === w) return true;
      // `site is offline` bei einem Check: das Gegenteil von `online`
      if (w === "offline" && "online" in v) return !v.online;
      return false;
    }
    return typeof v === "string" && v.toLowerCase() === w;
  };

  const get = (sc, path) => {
    let v = sc[path[0]];
    for (let i = 1; i < path.length; i++) v = v == null ? undefined : v[path[i]];
    return v;
  };
  const set = (sc, path, val) => {
    if (path.length === 1) {
      let o = sc;
      while (o && !Object.prototype.hasOwnProperty.call(o, path[0])) o = Object.getPrototypeOf(o);
      (o || state)[path[0]] = val;
      return;
    }
    const obj = get(sc, path.slice(0, -1));
    if (obj && typeof obj === "object") obj[path[path.length - 1]] = val;
  };

  function ev(e, sc) {
    switch (e.k) {
      case "text": return e.parts.map((p) => (p.k === "lit" ? p.v : str(ev(p.e, sc)))).join("");
      case "num":
      case "bool": return e.v;
      case "list": return [];
      case "items": return e.items.map((x) => ev(x, sc));
      case "pick": {
        // `first of meals`, `last of meals`, `item 2 of meals` – gezählt ab 1
        const v = ev(e.e, sc);
        if (!Array.isArray(v) || !v.length) return "";
        const i = e.which === "first" ? 0 : e.which === "last" ? v.length - 1 : Math.trunc(num(ev(e.index, sc))) - 1;
        return i >= 0 && i < v.length ? v[i] : "";
      }
      case "agg": {
        // `total of prices`, `average ms of checks`, `highest score of players`
        const v = ev(e.e, sc);
        const xs = (Array.isArray(v) ? v : [])
          .map((x) => (e.field ? (x && typeof x === "object" ? x[e.field] : undefined) : x))
          .filter(isNumLike)
          .map(Number);
        if (e.op === "total") return xs.reduce((s, x) => s + x, 0);
        if (!xs.length) return "";
        if (e.op === "average") return xs.reduce((s, x) => s + x, 0) / xs.length;
        return e.op === "highest" ? Math.max(...xs) : Math.min(...xs);
      }
      case "record": {
        const o = {};
        for (const f of e.fields) o[f.name] = ev(f.e, sc);
        return o;
      }
      case "var": return get(sc, e.path);
      case "count": {
        const v = ev(e.e, sc);
        if (e.field && Array.isArray(v)) return v.filter((x) => adj(x, e.field) !== e.neg).length;
        return Array.isArray(v) || typeof v === "string" ? v.length : v && typeof v === "object" ? Object.keys(v).length : 0;
      }
      case "not": return !truthy(ev(e.e, sc));
      case "empty": return isEmpty(ev(e.e, sc));
      case "adj": return adj(ev(e.e, sc), e.word);
      case "loading": return loading.has(e.name);
      case "days": {
        // `days until due`, `days since start`: ganze Kalendertage, Datum als `2026-12-24` oder Millisekunden
        const v = ev(e.e, sc);
        let d;
        if (typeof v === "number" || (isNumLike(v) && Number(v) > 1e11)) d = new Date(Number(v));
        else {
          const m = /^(\d{4})-(\d{2})-(\d{2})/.exec(str(v));
          if (!m) return "";
          d = new Date(+m[1], +m[2] - 1, +m[3]);
        }
        if (isNaN(d)) return "";
        const t = new Date();
        const days = Math.round((Date.UTC(d.getFullYear(), d.getMonth(), d.getDate()) - Date.UTC(t.getFullYear(), t.getMonth(), t.getDate())) / 864e5);
        return e.dir === "since" ? -days : days;
      }
      case "now": {
        const d = new Date();
        return e.what === "date"
          ? d.toLocaleDateString(LANG, { dateStyle: "medium" })
          : d.toLocaleTimeString(LANG, { hour: "2-digit", minute: "2-digit" });
      }
      case "bin": {
        if (e.op === "and") return truthy(ev(e.l, sc)) && truthy(ev(e.r, sc));
        if (e.op === "or") return truthy(ev(e.l, sc)) || truthy(ev(e.r, sc));
        const a = ev(e.l, sc), b = ev(e.r, sc);
        switch (e.op) {
          case "+": return isNumLike(a) && isNumLike(b) ? Number(a) + Number(b) : str(a) + str(b);
          case "-": return num(a) - num(b);
          case "*": return num(a) * num(b);
          case "/": return num(b) === 0 ? 0 : num(a) / num(b);
          case "==": return eq(a, b);
          case "!=": return !eq(a, b);
          case ">": return num(a) > num(b);
          case "<": return num(a) < num(b);
          case ">=": return num(a) >= num(b);
          case "<=": return num(a) <= num(b);
          case "contains":
            if (Array.isArray(a)) return a.some((x) => eq(x, b));
            return str(a).toLowerCase().includes(str(b).toLowerCase());
        }
      }
    }
    return undefined;
  }

  // ───────────── Aktionen ─────────────
  // Leere Einträge (nur leere Texte) werden nicht hinzugefügt.
  const blank = (v) => {
    if (typeof v === "string") return v.trim() === "";
    if (v && typeof v === "object" && !Array.isArray(v)) {
      const texts = Object.values(v).filter((x) => typeof x === "string");
      return texts.length > 0 && texts.every((x) => x.trim() === "");
    }
    return false;
  };

  // ───────────── Adressen & Anfragen ─────────────
  // Werte für Adressen: ohne Tausenderpunkte, Objekte als JSON.
  const raw = (v) =>
    v == null ? "" : typeof v === "object" ? JSON.stringify(v) : typeof v === "boolean" ? String(v) : String(v);
  // Text mit Platzhaltern als Adresse – eingesetzte Werte werden kodiert, damit sie nichts umleiten können.
  // Liefert `null`, wenn ein Platzhalter leer ist (dann wird nicht geladen).
  function urlOf(e, sc, encode) {
    if (!e) return null;
    if (e.k !== "text") return str(ev(e, sc));
    let out = "";
    for (const p of e.parts) {
      if (p.k === "lit") { out += p.v; continue; }
      const v = raw(ev(p.e, sc));
      if (encode && v.trim() === "") return null;
      out += encode ? encodeURIComponent(v) : v;
    }
    return out;
  }
  // `/__dicto/api/NAME?id=…` – Platzhalter kommen aus dem gesendeten Eintrag, sonst aus den Variablen.
  function apiUrl(name, sc, value) {
    const api = app.apis.find((x) => x.name === name);
    const q = [];
    for (const p of api ? api.params : []) {
      let v = value && typeof value === "object" && !Array.isArray(value) && p in value ? value[p] : get(sc, [p]);
      if (v === undefined) continue; // der Server meldet dann, welcher Wert fehlt
      q.push(encodeURIComponent(p) + "=" + encodeURIComponent(raw(v)));
    }
    return "__dicto/api/" + encodeURIComponent(name) + (q.length ? "?" + q.join("&") : "");
  }
  // Fehlertext: die Meldung des Servers, wenn sie kurz und lesbar ist – sonst der Status.
  async function request(url, opts, viaApi) {
    let r;
    try {
      r = await fetch(url, { cache: "no-store", ...opts });
    } catch (_) {
      throw new Error(T.offline);
    }
    const body = await r.text();
    if (!r.ok) {
      if (viaApi && r.status === 404 && !/text\/plain/.test(r.headers.get("Content-Type") || "")) {
        throw new Error(T.apiNeedsServer);
      }
      const plain = /text\/plain/.test(r.headers.get("Content-Type") || "");
      let msg = plain && body.length < 240 && !body.includes("<") ? body.trim() : "";
      if (!msg) {
        // Viele APIs schicken `{"message": "…"}` oder `{"error": "…"}` mit.
        try {
          const j = JSON.parse(body);
          const m = j && typeof j === "object" ? j.message ?? j.error ?? j.detail : null;
          if (typeof m === "string" && m.length < 240) msg = `${m} (HTTP ${r.status})`;
        } catch (_) {}
      }
      throw new Error(msg || "HTTP " + r.status);
    }
    if (body.trim() === "") return "";
    try { return JSON.parse(body); } catch (_) { return body; }
  }

  // Aktionen laufen der Reihe nach; bei `send`, `reload` und `confirm` wird gewartet.
  // Gibt `false` zurück, wenn ein `confirm` abgelehnt wurde oder eine Anfrage scheitert – dann endet alles danach.
  // `quiet`: von einem Timer ausgelöst – Neuladen im Hintergrund ohne Ladebalken.
  async function run(actions, sc, quiet) {
    for (const a of actions) {
      const path = a.target && a.target.path;
      switch (a.k) {
        case "add": {
          const list = get(sc, path), v = ev(a.value, sc);
          if (!Array.isArray(list)) break;
          const items = a.all ? (Array.isArray(v) ? v : []) : blank(v) ? [] : [v];
          if (a.front) list.unshift(...items);
          else if (a.before) list.splice(Math.min(Math.max(Math.trunc(num(ev(a.before, sc))) - 1, 0), list.length), 0, ...items);
          else list.push(...items);
          // `keeping the last 100`: die ältesten Einträge fallen weg (bei `to the front of` die hinteren)
          if (a.keep && list.length > a.keep) {
            if (a.front) list.length = a.keep;
            else list.splice(0, list.length - a.keep);
          }
          break;
        }
        case "remove_at": {
          // `remove the first/last from …`, `remove item 2 from …` – gezählt ab 1
          const list = get(sc, path);
          if (!Array.isArray(list) || !list.length) break;
          const i = a.which === "first" ? 0 : a.which === "last" ? list.length - 1 : Math.trunc(num(ev(a.index, sc))) - 1;
          if (i >= 0 && i < list.length) list.splice(i, 1);
          break;
        }
        case "remove_all": {
          const list = get(sc, path), v = ev(a.value, sc);
          if (Array.isArray(list)) for (let i = list.length - 1; i >= 0; i--) if (list[i] === v || eq(list[i], v)) list.splice(i, 1);
          break;
        }
        case "remove_where": {
          // `remove all todos where done` / `where not done` / `where room is "Kitchen"`
          const list = get(sc, path);
          if (!Array.isArray(list)) break;
          const want = "is" in a ? ev(a.is, sc) : undefined;
          const hit = (x) => ("is" in a ? x && typeof x === "object" && eq(x[a.field], want) : adj(x, a.field) !== a.neg);
          for (let i = list.length - 1; i >= 0; i--) if (hit(list[i])) list.splice(i, 1);
          break;
        }
        case "set_at": {
          const list = get(sc, path), i = Math.trunc(num(ev(a.index, sc))) - 1;
          if (Array.isArray(list) && i >= 0 && i < list.length) list[i] = ev(a.value, sc);
          break;
        }
        case "sort": {
          const list = get(sc, path);
          if (!Array.isArray(list)) break;
          const key = (x) => (a.by ? (x && typeof x === "object" ? x[a.by] : undefined) : x);
          list.sort((x, y) => (a.desc ? -1 : 1) * compare(key(x), key(y)));
          break;
        }
        case "reverse": {
          const list = get(sc, path);
          if (Array.isArray(list)) list.reverse();
          break;
        }
        case "shuffle": {
          const list = get(sc, path);
          if (!Array.isArray(list)) break;
          for (let i = list.length - 1; i > 0; i--) {
            const j = Math.floor(Math.random() * (i + 1));
            [list[i], list[j]] = [list[j], list[i]];
          }
          break;
        }
        case "remove": {
          const list = get(sc, path), v = ev(a.value, sc);
          if (Array.isArray(list)) {
            const i = list.findIndex((x) => x === v || eq(x, v));
            if (i >= 0) list.splice(i, 1);
          }
          break;
        }
        case "clear": {
          const cur = get(sc, path);
          set(sc, path, Array.isArray(cur) ? [] : typeof cur === "number" ? 0 : typeof cur === "boolean" ? false : "");
          break;
        }
        case "set": set(sc, path, ev(a.value, sc)); break;
        case "increase": set(sc, path, num(get(sc, path)) + num(ev(a.by, sc))); break;
        case "decrease": set(sc, path, num(get(sc, path)) - num(ev(a.by, sc))); break;
        case "toggle": set(sc, path, !truthy(get(sc, path))); break;
        case "reload": {
          const s = app.state.find((x) => x.name === path[0]);
          render();
          if (s && s.fetch) await load(s, quiet);
          break;
        }
        case "request": {
          // `send` (POST), `update` (PUT), `delete` (DELETE) – an eine Adresse oder eine `api`.
          const value = a.value ? ev(a.value, sc) : undefined;
          const label = a.api || urlOf(a.url, sc, false);
          const url = a.api ? apiUrl(a.api, sc, value) : urlOf(a.url, sc, true);
          const busy = a.answer || "request:" + label;
          loading.add(busy);
          render();
          try {
            const opts = { method: a.method, headers: { Accept: "application/json" } };
            if (a.method === "POST" || a.method === "PUT") {
              opts.headers["Content-Type"] = "application/json";
              opts.body = JSON.stringify(value === undefined ? null : value);
            }
            const answer = await request(url, opts, !!a.api);
            delete loadErrors["request:" + label];
            if (a.answer) state[a.answer] = answer;
          } catch (err) {
            // Netzwerk- oder Serverfehler: Meldung zeigen und die folgenden Aktionen nicht ausführen.
            loadErrors["request:" + label] = T.requestFailed(label, err.message);
            loading.delete(busy);
            render();
            return false;
          }
          loading.delete(busy);
          break;
        }
        case "go": {
          const to = a.to ? str(ev(a.to, sc)) : a.screen;
          const href = to.startsWith("#") ? to : pageHref(to);
          if (href) location.hash = href;
          break;
        }
        case "back": history.back(); break;
        case "notify": toast(str(ev(a.text, sc)), a.style); break;
        case "copy":
          // Klappt das Kopieren nicht, laufen die folgenden Aktionen (z.B. `notify "Kopiert"`) nicht.
          if (!(await copyText(str(ev(a.value, sc))))) {
            toast(T.copyFailed, ["red"]);
            return false;
          }
          break;
        case "confirm": {
          render();
          if (!(await ask(str(ev(a.text, sc))))) return false;
          break;
        }
        case "if":
          if (!(await run(truthy(ev(a.cond, sc)) ? a.then : a.otherwise, sc, quiet))) return false;
          break;
      }
    }
    return true;
  }

  // ───────────── Hilfs-Elemente: Meldungen, Rückfrage, Ladebalken ─────────────
  const h = (tag, cls, text) => {
    const el = document.createElement(tag);
    if (cls) el.className = cls;
    if (text != null) el.textContent = text;
    return el;
  };
  const colorOf = (style) => (style || []).find((s) => COLORS.includes(s));

  function overlayHost(id, cls) {
    let host = document.getElementById(id);
    if (!host) {
      host = h("div", cls);
      host.id = id;
      document.body.append(host);
    }
    return host;
  }

  async function copyText(text) {
    try {
      await navigator.clipboard.writeText(text);
      return true;
    } catch (_) {
      // ohne HTTPS (z.B. im Heimnetz) gibt es die Zwischenablage-API nicht – der alte Weg geht oft noch
      const t = h("textarea");
      t.value = text;
      t.setAttribute("readonly", "");
      t.style.position = "fixed";
      t.style.opacity = "0";
      document.body.append(t);
      t.select();
      let ok = false;
      try { ok = document.execCommand("copy"); } catch (_) {}
      t.remove();
      return ok;
    }
  }

  function toast(text, style) {
    const host = overlayHost("dicto-toasts", "dicto-toasts");
    host.setAttribute("role", "status");
    host.setAttribute("aria-live", "polite");
    const t = h("div", "dicto-toast tone-" + (colorOf(style) || "accent"));
    t.append(h("span", "dicto-toast-dot"), h("span", null, text));
    host.append(t);
    while (host.children.length > 4) host.firstElementChild.remove();
    setTimeout(() => {
      t.classList.add("out");
      setTimeout(() => t.remove(), 250);
    }, 3200);
  }

  function ask(text) {
    return new Promise((resolve) => {
      const back = h("div", "dicto-modal-backdrop");
      const box = h("div", "dicto-modal");
      box.setAttribute("role", "alertdialog");
      box.setAttribute("aria-modal", "true");
      const msg = h("p", "dicto-modal-text", text);
      msg.id = "dicto-modal-text";
      box.setAttribute("aria-describedby", msg.id);
      const no = h("button", "dicto-button dicto-secondary", T.cancel);
      const yes = h("button", "dicto-button", T.ok);
      no.type = yes.type = "button";
      const before = document.activeElement;
      const close = (answer) => {
        document.removeEventListener("keydown", onKey, true);
        back.classList.add("out");
        setTimeout(() => back.remove(), 150);
        if (before && before.isConnected && before.focus) before.focus();
        resolve(answer);
      };
      const onKey = (e) => {
        if (e.key === "Escape") {
          e.preventDefault();
          close(false);
        } else if (e.key === "Tab") {
          // Fokus bleibt im Dialog
          e.preventDefault();
          (document.activeElement === yes ? no : yes).focus();
        }
      };
      no.onclick = () => close(false);
      yes.onclick = () => close(true);
      back.onclick = (e) => e.target === back && close(false);
      document.addEventListener("keydown", onKey, true);
      const row = h("div", "dicto-modal-actions");
      row.append(no, yes);
      box.append(msg, row);
      back.append(box);
      document.body.append(back);
      yes.focus();
    });
  }

  // Ladebalken nur für Dinge, auf die man wartet – nicht für das regelmäßige Auffrischen im Hintergrund.
  const quietLoads = new Set();
  function showLoading() {
    const visible = [...loading].some((n) => !quietLoads.has(n));
    overlayHost("dicto-loading", "dicto-loading").classList.toggle("on", visible);
  }

  // ───────────── Beschreiben ─────────────
  // `in green` → `c-green`, `as "hero"` → `is-hero` (für eigene Themes)
  const styles = (n) => (n.style || []).map((s) => (s.startsWith("x-") ? " is-" + s.slice(2) : " c-" + s)).join("");
  const buttonClass = (n) => {
    const color = colorOf(n.style);
    if (color === "gray") return " dicto-secondary";
    return color ? " dicto-colored" : "";
  };
  // Diese Elemente stehen nebeneinander, wenn sie direkt aufeinander folgen (Links: nur außerhalb von Fließtext).
  const INLINE = ["dicto-input", "dicto-button", "dicto-check", "dicto-link"];
  const isInline = (el) => INLINE.some((c) => el.classList.contains(c));

  // Eingabefelder, Knöpfe und Checkboxen, die direkt hintereinander stehen, kommen in eine Zeile.
  function group(box) {
    let run = [];
    const flush = () => {
      if (run.length > 1) {
        const row = h("div", "dicto-row");
        run[0].before(row);
        row.append(...run);
      }
      run = [];
    };
    for (const k of [...box.children]) isInline(k) ? run.push(k) : flush();
    flush();
  }

  let depth = 0;

  // Stabile Kennung pro Listeneintrag, damit DOM-Elemente beim Sortieren mitwandern.
  const ids = new WeakMap();
  let nextId = 1;
  function itemId(v, seen) {
    let base;
    if (v && typeof v === "object") {
      if (!ids.has(v)) ids.set(v, nextId++);
      base = "o" + ids.get(v);
    } else {
      base = "v" + str(v);
    }
    seen[base] = (seen[base] || 0) + 1;
    return seen[base] > 1 ? `${base}~${seen[base]}` : base;
  }

  // Sprungziele: jede Überschrift bekommt eine id aus ihrem Text („Über uns“ → `#ueber-uns`),
  // gleiche Überschriften `#faq`, `#faq-2`, … Muss zu `parser::anchor` im Compiler passen.
  let usedAnchors = new Map();
  function anchorOf(text) {
    let out = "";
    for (const ch of String(text).toLowerCase()) {
      const r = { "ä": "ae", "ö": "oe", "ü": "ue", "ß": "ss" }[ch];
      if (r) out += r;
      else if (/[\p{L}\p{N}]/u.test(ch)) out += ch;
      else if (!out.endsWith("-")) out += "-";
    }
    return out.replace(/^-+|-+$/g, "");
  }
  function heading(tag, cls, text) {
    const el = h(tag, cls, text);
    const base = anchorOf(text);
    if (base) {
      const n = (usedAnchors.get(base) || 0) + 1;
      usedAnchors.set(base, n);
      el.id = n > 1 ? `${base}-${n}` : base;
    }
    return el;
  }

  function renderNodes(nodes, sc, box, key, inCard) {
    nodes.forEach((n, i) => renderNode(n, sc, box, `${key}.${i}`, inCard));
  }

  function renderNode(n, sc, box, key, inCard) {
    switch (n.k) {
      case "heading":
        box.append(heading(inCard ? "h3" : "h1", "dicto-heading" + styles(n), str(ev(n.text, sc))));
        break;
      case "para": {
        // `so etwas` in Backticks wird als Code gezeigt
        const p = h("p", "dicto-text" + styles(n));
        str(ev(n.text, sc)).split(/(`[^`\n]+`)/).forEach((part, i) => {
          if (!part) return;
          p.append(i % 2 ? h("code", "dicto-inline-code", part.slice(1, -1)) : document.createTextNode(part));
        });
        box.append(p);
        break;
      }
      case "button": {
        const b = h("button", "dicto-button" + styles(n) + buttonClass(n), str(ev(n.label, sc)));
        b.type = "button";
        b.dataset.key = key;
        b.onclick = async (e) => {
          if (!validate(e.currentTarget)) return;
          await run(n.on_click, sc);
          render();
        };
        box.append(b);
        break;
      }
      case "input": {
        // Textfeld, Textbereich, Datum, E-Mail oder Auswahl – alle schreiben in `state[n.var]`.
        let i;
        if (n.kind === "area") {
          i = h("textarea", "dicto-input dicto-area");
          i.rows = 4;
        } else if (n.kind === "choice") {
          i = h("select", "dicto-input dicto-select");
          const opts = [];
          for (const o of n.options || []) {
            const v = ev(o, sc);
            if (Array.isArray(v)) opts.push(...v.map(str));
            else if (!blank(v)) opts.push(str(v));
          }
          if (n.hint || !opts.length) {
            const ph = h("option", null, n.hint || T.choose);
            ph.value = "";
            if (n.required) ph.disabled = true;
            i.append(ph);
          } else if (str(state[n.var]) === "") {
            state[n.var] = opts[0]; // ohne Hinweis ist die erste Möglichkeit vorausgewählt
          }
          for (const o of [...new Set(opts)]) {
            const el = h("option", null, o);
            el.value = o;
            i.append(el);
          }
        } else {
          i = h("input", "dicto-input");
          i.type = n.kind === "date" ? "date" : n.kind === "email" ? "email" : "text";
          if (n.kind === "email") i.autocomplete = "email";
        }
        i.value = str(state[n.var]);
        if (n.kind === "choice") i.dataset.value = i.value;
        i.dataset.key = key;
        i.dataset.var = n.var;
        if (n.kind === "email") i.dataset.kind = "email";
        i.setAttribute("aria-label", n.hint || n.var);
        if (n.hint && n.kind !== "choice") i.placeholder = n.hint;
        if (n.required) { i.required = true; i.setAttribute("aria-required", "true"); }
        const problem = invalid.get(n.var);
        if (problem) { i.classList.add("invalid"); i.setAttribute("aria-invalid", "true"); i.title = problem; }
        const update = (e) => {
          state[n.var] = e.currentTarget.value;
          invalid.delete(n.var);
          render();
        };
        if (n.kind === "choice" || n.kind === "date") i.onchange = update;
        i.oninput = update;
        // Enter drückt den nächsten Knopf (im Textbereich: Strg+Enter)
        i.onkeydown = (e) => {
          if (e.key !== "Enter" || (n.kind === "area" && !(e.ctrlKey || e.metaKey))) return;
          const me = e.currentTarget;
          const next = [...root.querySelectorAll("button.dicto-button")].find(
            (b) => me.compareDocumentPosition(b) & Node.DOCUMENT_POSITION_FOLLOWING
          );
          if (next) { e.preventDefault(); next.click(); }
        };
        box.append(i);
        break;
      }
      case "checkbox": {
        const l = h("label", "dicto-check");
        const c = h("input");
        c.type = "checkbox";
        c.checked = truthy(get(sc, n.bind.path));
        c.dataset.key = key;
        c.onchange = (e) => {
          set(sc, n.bind.path, e.currentTarget.checked);
          render();
        };
        const label = str(ev(n.label, sc));
        l.append(c);
        if (label) l.append(h("span", null, label));
        box.append(l);
        break;
      }
      case "link": {
        const a = h("a", "dicto-link" + styles(n), str(ev(n.label, sc)));
        if (n.page) {
          a.href = pageHref(str(ev(n.url, sc))) || "#";
          a.dataset.key = key;
          box.append(a);
          break;
        }
        a.href = safeUrl(str(ev(n.url, sc)), false);
        if (/^https?:/i.test(a.href) && new URL(a.href).origin !== location.origin) {
          a.rel = "noopener noreferrer";
          a.target = "_blank";
        }
        box.append(a);
        break;
      }
      case "image": {
        const img = h("img", "dicto-image");
        img.src = safeUrl(str(ev(n.src, sc)), true);
        // ohne Beschreibung gilt das Bild als Schmuck und wird von Screenreadern übersprungen
        img.alt = n.alt ? str(ev(n.alt, sc)) : "";
        img.loading = "lazy";
        box.append(img);
        break;
      }
      case "card": {
        const c = h("section", "dicto-card" + styles(n));
        if (n.title) c.append(heading("h3", "dicto-heading", str(ev(n.title, sc))));
        renderNodes(n.children, sc, c, key, true);
        group(c);
        box.append(c);
        break;
      }
      case "details": {
        // natives <details>: Tastatur und Screenreader können es von Haus aus
        const d = h("details", "dicto-details" + styles(n));
        if (n.open) d.open = true;
        d.append(heading("summary", "dicto-summary", str(ev(n.summary, sc))));
        const body = h("div", "dicto-details-body");
        renderNodes(n.children, sc, body, key, true);
        group(body);
        d.append(body);
        box.append(d);
        break;
      }
      case "grid": {
        const g = h("div", "dicto-grid" + styles(n));
        renderNodes(n.children, sc, g, key, inCard);
        box.append(g);
        break;
      }
      case "stat": {
        const s = h("div", "dicto-stat");
        s.append(h("div", "dicto-stat-label", str(ev(n.label, sc))), h("div", "dicto-stat-value" + styles(n), str(ev(n.value, sc))));
        box.append(s);
        break;
      }
      case "badge":
        box.append(h("span", "dicto-badge tone-" + (colorOf(n.style) || "accent") + styles(n).replace(/ c-(green|red|blue|orange|gray|purple|yellow|pink)/g, ""), str(ev(n.text, sc))));
        break;
      case "progress": {
        const value = num(ev(n.value, sc));
        const max = n.max ? num(ev(n.max, sc)) : 100;
        const pct = max > 0 ? Math.max(0, Math.min(100, (value / max) * 100)) : 0;
        const wrap = h("div", "dicto-progress tone-" + (colorOf(n.style) || "accent"));
        wrap.setAttribute("role", "progressbar");
        wrap.setAttribute("aria-valuemin", "0");
        wrap.setAttribute("aria-valuemax", String(max));
        wrap.setAttribute("aria-valuenow", String(value));
        const track = h("div", "dicto-progress-track");
        const bar = h("div", "dicto-progress-bar");
        bar.style.width = pct.toFixed(1) + "%";
        track.append(bar);
        wrap.append(track, h("span", "dicto-progress-value", numberFormat.format(Math.round(pct)) + " %"));
        box.append(wrap);
        break;
      }
      case "code": {
        const pre = h("div", "dicto-code" + styles(n));
        pre.dataset.key = key;
        const copy = h("button", "dicto-code-copy", T.copy);
        copy.type = "button";
        copy.onclick = async (e) => {
          const b = e.currentTarget;
          if (await copyText(n.text)) b.textContent = T.copied;
          else b.textContent = "✕";
          setTimeout(() => { b.textContent = T.copy; }, 1500);
        };
        const code = h("code");
        for (const [cls, t] of codeTokens(n.text)) code.append(cls ? h("span", cls, t) : document.createTextNode(t));
        const p = h("pre");
        p.append(code);
        pre.append(copy, p);
        box.append(pre);
        break;
      }
      case "chart": {
        const list = ev(n.list, sc);
        box.append(chart(n, Array.isArray(list) ? list : [], sc));
        break;
      }
      case "table": {
        const list = ev(n.list, sc);
        const wrap = h("div", "dicto-table-wrap");
        const table = h("table", "dicto-table");
        const head = h("thead");
        const tr = h("tr");
        for (const c of n.columns) {
          const th = h("th", null, c.label);
          th.scope = "col";
          tr.append(th);
        }
        head.append(tr);
        const body = h("tbody");
        const rows = Array.isArray(list) ? list : [];
        const seen = Object.create(null);
        for (const item of rows) {
          const row = h("tr");
          row.dataset.key = `${key}:${itemId(item, seen)}`;
          for (const c of n.columns) {
            const v = item && typeof item === "object" ? item[c.field] : undefined;
            row.append(h("td", typeof v === "number" ? "num" : null, str(v)));
          }
          body.append(row);
        }
        if (!rows.length) {
          const row = h("tr", "dicto-table-empty");
          const td = h("td", null, T.empty);
          td.colSpan = n.columns.length;
          row.append(td);
          body.append(row);
        }
        table.append(head, body);
        wrap.append(table);
        box.append(wrap);
        break;
      }
      case "each": {
        const list = ev(n.list, sc);
        if (!Array.isArray(list)) break;
        let items = list.map((item) => {
          const inner = Object.create(sc);
          inner[n.var] = item;
          return inner;
        });
        if (n.filter) items = items.filter((inner) => truthy(ev(n.filter, inner)));
        if (n.sort) {
          items.sort((x, y) => compare(ev(n.sort, x), ev(n.sort, y)));
          if (n.desc) items.reverse();
        }
        const seen = Object.create(null);
        items.forEach((inner) => {
          const id = itemId(inner[n.var], seen);
          const it = h("div", "dicto-item");
          it.dataset.key = `${key}:${id}`;
          renderNodes(n.children, inner, it, `${key}:${id}`, inCard);
          if (!it.children.length) return;
          const flat = [...it.children].every((c) => /\bdicto-(text|button|check|link|badge)\b/.test(c.className));
          flat ? it.classList.add("dicto-flat") : group(it);
          box.append(it);
        });
        break;
      }
      case "if": {
        const yes = truthy(ev(n.cond, sc));
        renderNodes(yes ? n.then : n.otherwise, sc, box, key + (yes ? "t" : "f"), inCard);
        break;
      }
      case "use": {
        const comp = components[n.name];
        if (!comp) break;
        if (depth > 30) {
          box.append(h("div", "dicto-error", T.loop(n.name)));
          break;
        }
        // Ein Baustein sieht nur seinen Wert und die globalen Variablen.
        const inner = Object.create(state);
        if (comp.param) inner[comp.param] = n.arg ? ev(n.arg, sc) : undefined;
        depth++;
        renderNodes(comp.body, inner, box, `${key}>${n.name}`, inCard);
        depth--;
        break;
      }
    }
  }

  // ───────────── Ins echte DOM übernehmen (nur die Unterschiede) ─────────────
  const HANDLERS = ["onclick", "oninput", "onchange", "onkeydown"];
  const keyOf = (el) => (el && el.nodeType === 1 ? el.dataset.key : undefined);

  // ───────────── Code-Blöcke ─────────────
  // Einfaches Hervorheben: Kommentare, Texte in Anführungszeichen und Dicto-Befehle am Zeilenanfang.
  const CODE_WORDS = /^(\s*)(page|language|accent|navigation|check|api|use|theme|icon|remember|keep|make|every|screen|show|when|for|if|otherwise|add|remove|clear|set|increase|decrease|toggle|sort|reverse|shuffle|reload|send|update|delete|go|notify|confirm|cargo|dicto|npm|git)\b/;
  function codeTokens(text) {
    const out = [];
    for (const [li, line] of text.split("\n").entries()) {
      if (li) out.push([null, "\n"]);
      let rest = line;
      const m = CODE_WORDS.exec(rest);
      if (m) { out.push([null, m[1]], ["kw", m[2]]); rest = rest.slice(m[0].length); }
      while (rest) {
        const q = rest.search(/["„#]/);
        if (q < 0) { out.push([null, rest]); break; }
        if (q) out.push([null, rest.slice(0, q)]);
        rest = rest.slice(q);
        if (rest[0] === "#") { out.push(["cm", rest]); break; }
        const close = rest[0] === "„" ? /[“”"]/ : /"/;
        const end = rest.slice(1).search(close);
        const len = end < 0 ? rest.length : end + 2;
        out.push(["str", rest.slice(0, len)]);
        rest = rest.slice(len);
      }
    }
    return out;
  }

  // ───────────── Pflichtfelder ─────────────
  // Ein Knopf prüft die Felder seiner Karte, bevor seine Aktionen laufen.
  // Ein Knopf außerhalb von Karten prüft nur Felder, die ebenfalls in keiner Karte stehen.
  const invalid = new Map();
  const EMAIL = /^[^\s@]+@[^\s@]+\.[^\s@]+$/;
  function validate(button) {
    const card = button.closest(".dicto-card");
    const problems = [];
    for (const f of root.querySelectorAll("[data-var]")) {
      if (f.closest(".dicto-card") !== card) continue;
      const v = str(state[f.dataset.var]).trim(), name = f.getAttribute("aria-label");
      let msg = null;
      if (f.required && v === "") msg = T.required(name);
      else if (f.dataset.kind === "email" && v !== "" && !EMAIL.test(v)) msg = T.badEmail;
      if (msg) { invalid.set(f.dataset.var, msg); problems.push([f, msg]); }
      else invalid.delete(f.dataset.var);
    }
    if (!problems.length) return true;
    render();
    toast(problems[0][1], ["orange"]);
    const first = root.querySelector(`[data-var="${CSS.escape(problems[0][0].dataset.var)}"]`);
    if (first) first.focus();
    return false;
  }

  // ───────────── Diagramme (SVG, ohne Inline-Stile – passt zur CSP) ─────────────
  const SVG = "http://www.w3.org/2000/svg";
  const svg = (tag, attrs, text) => {
    const el = document.createElementNS(SVG, tag);
    for (const [k, v] of Object.entries(attrs || {})) el.setAttribute(k, String(v));
    if (text != null) el.textContent = text;
    return el;
  };
  const timeFormat = new Intl.DateTimeFormat(LANG, { hour: "2-digit", minute: "2-digit", second: "2-digit" });
  // Zeitpunkte (Millisekunden seit 1970) als Uhrzeit, sonst wie gewohnt
  const axisLabel = (v) => (typeof v === "number" && v > 1e12 ? timeFormat.format(new Date(v)) : str(v));
  // Schöne Obergrenze: 1, 2, 2.5, 5 × 10^n
  function niceMax(v) {
    if (!(v > 0)) return 1;
    const p = Math.pow(10, Math.floor(Math.log10(v)));
    for (const m of [1, 2, 2.5, 5, 10]) if (v <= m * p) return m * p;
    return 10 * p;
  }
  const short = (t, n) => (t.length > n ? t.slice(0, n - 1) + "…" : t);

  // Diagramme zeichnen in ihrer echten Breite – so bleibt die Schrift auch in schmalen Karten lesbar.
  const chartWidths = new Map();
  let resizeQueued = false;
  const chartObserver = typeof ResizeObserver === "function"
    ? new ResizeObserver((entries) => {
        let changed = false;
        for (const e of entries) {
          const k = e.target.dataset.key, w = Math.round(e.contentRect.width);
          if (w > 0 && Math.abs(w - (chartWidths.get(k) || 0)) > 4) { chartWidths.set(k, w); changed = true; }
        }
        if (changed && !resizeQueued) { resizeQueued = true; requestAnimationFrame(() => { resizeQueued = false; render(); }); }
      })
    : null;

  function chart(n, rows, sc) {
    const wrap = h("figure", "dicto-chart" + (n.kind === "bar" ? " bar" : ""));
    wrap.dataset.key = "chart:" + n.kind + ":" + JSON.stringify(n.list) + ":" + n.value;
    const points = rows.filter((r) => r && typeof r === "object" && isNumLike(r[n.value]) && (!n.only || (n.only_is ? eq(r[n.only], ev(n.only_is, sc)) : truthy(r[n.only]) !== !!n.only_not)));
    if (!points.length) {
      wrap.append(h("p", "dicto-chart-empty", T.noData));
      return wrap;
    }
    const W = Math.max(240, Math.min(1600, chartWidths.get(wrap.dataset.key) || 640));
    const H = W < 420 ? 170 : 220, L = 46, R = 14, Tp = 12, B = 28;
    const iw = W - L - R, ih = H - Tp - B;
    const tone = colorOf(n.style);
    const root = svg("svg", { viewBox: `0 0 ${W} ${H}`, role: "img", class: "dicto-chart-svg" });
    const values = points.map((r) => Number(r[n.value]));
    const lo = Math.min(0, ...values);
    const hi = niceMax(Math.max(...values) - lo) + lo;
    const y = (v) => Tp + ih - ((v - lo) / (hi - lo || 1)) * ih;
    // Hilfslinien mit Beschriftung
    // Bei ganzen Zahlen (Stimmen, Stück) keine Beschriftung wie „3,75“
    const whole = values.every(Number.isInteger);
    for (let i = 0; i <= 4; i++) {
      const v = lo + ((hi - lo) * i) / 4, yy = y(v).toFixed(1);
      root.append(svg("line", { x1: L, x2: W - R, y1: yy, y2: yy, class: "grid" }));
      if (whole && !Number.isInteger(v)) continue;
      root.append(svg("text", { x: L - 8, y: Number(yy) + 4, class: "axis", "text-anchor": "end" }, numberFormat.format(v)));
    }
    const legend = h("figcaption", "dicto-chart-legend");

    if (n.kind === "bar") {
      const slot = iw / points.length, bw = Math.max(2, Math.min(48, slot * 0.64));
      points.forEach((r, i) => {
        const v = Number(r[n.value]), x = L + slot * i + (slot - bw) / 2, top = y(Math.max(v, 0)), base = y(Math.max(lo, Math.min(0, v)));
        const label = n.by ? str(r[n.by]) : String(i + 1);
        const bar = svg("rect", { x: x.toFixed(1), y: top.toFixed(1), width: bw.toFixed(1), height: Math.max(1, Math.abs(base - top)).toFixed(1), rx: 3, class: "bar " + (tone ? "t-" + tone : "s0") });
        bar.append(svg("title", null, `${label}: ${numberFormat.format(v)}`));
        root.append(bar);
        if (points.length <= 24) {
          root.append(svg("text", { x: (x + bw / 2).toFixed(1), y: (top - 5).toFixed(1), class: "value", "text-anchor": "middle" }, numberFormat.format(v)));
          root.append(svg("text", { x: (x + bw / 2).toFixed(1), y: H - 8, class: "axis", "text-anchor": "middle" }, short(label, Math.max(4, Math.floor(slot / 7)))));
        }
      });
      wrap.append(root);
      return wrap;
    }

    // Linien: ein Verlauf pro Wert von `by`, waagrecht nach `over` (sonst nach Reihenfolge)
    const series = new Map();
    for (const r of points) {
      const k = n.by ? str(r[n.by]) : "";
      if (!series.has(k)) series.set(k, []);
      series.get(k).push(r);
    }
    let xs, xOf;
    if (n.over) {
      const raw = [...new Set(points.map((r) => r[n.over]))];
      const numeric = raw.every(isNumLike);
      if (numeric) {
        const min = Math.min(...raw.map(Number)), max = Math.max(...raw.map(Number));
        xOf = (r) => L + (max === min ? iw / 2 : ((Number(r[n.over]) - min) / (max - min)) * iw);
        xs = [min, (min + max) / 2, max].map((v, i) => [L + (iw * i) / 2, max === min && i !== 1 ? null : v]);
      } else {
        const idx = new Map(raw.map((v, i) => [str(v), i]));
        const span = Math.max(1, raw.length - 1);
        xOf = (r) => L + (raw.length === 1 ? iw / 2 : (idx.get(str(r[n.over])) / span) * iw);
        xs = [0, Math.floor(span / 2), span].filter((v, i, a) => a.indexOf(v) === i && v < raw.length).map((i) => [xOf({ [n.over]: raw[i] }), raw[i]]);
      }
    } else {
      const longest = Math.max(...[...series.values()].map((p) => p.length));
      const span = Math.max(1, longest - 1);
      xs = [];
      xOf = (r, i) => L + (longest === 1 ? iw / 2 : (i / span) * iw);
    }
    for (const [x, v] of xs) if (v != null) root.append(svg("text", { x: x.toFixed(1), y: H - 8, class: "axis", "text-anchor": x <= L + 1 ? "start" : x >= W - R - 1 ? "end" : "middle" }, axisLabel(v)));

    [...series.entries()].forEach(([name, pts], si) => {
      const cls = tone && series.size === 1 ? "t-" + tone : "s" + (si % 8);
      const coords = pts.map((r, i) => [xOf(r, i), y(Number(r[n.value]))]);
      const d = coords.map(([x, yy], i) => (i ? "L" : "M") + x.toFixed(1) + " " + yy.toFixed(1)).join(" ");
      root.append(svg("path", { d, class: "line " + cls }));
      const last = pts[pts.length - 1], [lx, ly] = coords[coords.length - 1];
      const dot = svg("circle", { cx: lx.toFixed(1), cy: ly.toFixed(1), r: 3.5, class: "dot " + cls });
      dot.append(svg("title", null, `${name ? name + ": " : ""}${numberFormat.format(Number(last[n.value]))}`));
      root.append(dot);
      if (name) {
        const item = h("span", "dicto-chart-key");
        item.dataset.key = "key:" + name;
        item.append(h("i", cls), h("span", null, name), h("b", null, numberFormat.format(Number(last[n.value]))));
        legend.append(item);
      }
    });
    wrap.append(root);
    if (legend.childNodes.length) wrap.append(legend);
    return wrap;
  }

  function morph(oldBox, newBox) {
    const news = [...newBox.childNodes];
    const newKeys = new Set(news.map(keyOf).filter(Boolean));
    const oldByKey = new Map();
    for (const o of oldBox.childNodes) if (keyOf(o)) oldByKey.set(keyOf(o), o);

    news.forEach((n, i) => {
      let o = oldBox.childNodes[i];
      const k = keyOf(n);
      if (k && oldByKey.has(k)) {
        // Passendes altes Element (gleicher Schlüssel) an diese Stelle holen.
        const match = oldByKey.get(k);
        oldByKey.delete(k);
        if (match !== o) oldBox.insertBefore(match, o || null);
        o = match;
      } else if (keyOf(o) && newKeys.has(keyOf(o))) {
        // Das alte Element wird weiter hinten noch gebraucht → neues davor einfügen.
        oldBox.insertBefore(n, o);
        return;
      }
      if (!o) return oldBox.append(n);
      const sameKind =
        o.nodeType === n.nodeType && o.nodeName === n.nodeName &&
        (o.nodeType !== 1 || (keyOf(o) === k && o.type === n.type));
      if (!sameKind) return o.replaceWith(n);
      if (n.nodeType === 3) {
        if (o.nodeValue !== n.nodeValue) o.nodeValue = n.nodeValue;
        return;
      }
      // Stile über die CSS-Schnittstelle übertragen – `setAttribute("style")` würde die CSP verletzen.
      // Ob ein <details> offen ist, entscheidet nach dem ersten Zeichnen der Mensch, nicht das Neuzeichnen.
      const keep = (a) => a.name === "style" || (a.name === "open" && o.tagName === "DETAILS");
      for (const a of [...o.attributes]) if (!keep(a) && !n.hasAttribute(a.name)) o.removeAttribute(a.name);
      for (const a of [...n.attributes]) if (!keep(a) && o.getAttribute(a.name) !== a.value) o.setAttribute(a.name, a.value);
      if (o.style.cssText !== n.style.cssText) o.style.cssText = n.style.cssText;
      for (const p of HANDLERS) o[p] = n[p];
      if (o.tagName === "INPUT") {
        if (o.type === "checkbox") o.checked = n.checked;
        else if (o.value !== n.value) o.value = n.value;
      } else if (o.tagName === "TEXTAREA" && o.value !== n.value) o.value = n.value;
      morph(o, n);
      // Auswahl erst nach den Optionen setzen
      if (o.tagName === "SELECT" && o.value !== (n.dataset.value ?? "")) o.value = n.dataset.value ?? "";
    });
    while (oldBox.childNodes.length > news.length) oldBox.lastChild.remove();
  }

  // ───────────── Seiten, Navigation, Design ─────────────
  // Seiten und Detailseiten (`screen "Server/{name}"` ↔ `#/server/Webserver`)
  const isParam = (seg) => /^\{.+\}$/.test(seg);
  const navScreens = () => app.screens.filter((x) => !(x.params && x.params.length));
  // `#/server` wechselt die Seite, `#kontakt` ist ein Sprungziel auf der aktuellen Seite.
  const isRoute = (hash) => hash === "" || hash === "#" || hash.startsWith("#/");
  let routeHash = isRoute(location.hash) ? location.hash : "";
  function currentRoute() {
    if (!app.screens.length) return null;
    const segs = routeHash.replace(/^#\/?/, "").split("/");
    for (const sc of app.screens) {
      const pat = sc.slug.split("/");
      if (pat.length !== segs.length) continue;
      const params = {};
      let ok = true;
      pat.forEach((p, i) => {
        let v;
        try { v = decodeURIComponent(segs[i]); } catch (_) { v = segs[i]; }
        if (isParam(p)) { if (v === "") ok = false; else params[p.slice(1, -1)] = v; }
        else if (p !== v.toLowerCase()) ok = false;
      });
      if (ok) return { screen: sc, params };
    }
    return { screen: navScreens()[0] || app.screens[0], params: {} };
  }
  const currentScreen = () => { const r = currentRoute(); return r && r.screen; };
  // `Server/Webserver` → `#/server/Webserver` (Seitennamen ohne Groß/klein, Werte kodiert)
  function pageHref(target) {
    const segs = String(target).split("/").map((x) => x.trim());
    for (const sc of app.screens) {
      const names = sc.name.split("/").map((x) => x.trim()), pat = sc.slug.split("/");
      if (names.length !== segs.length) continue;
      if (!names.every((n, i) => isParam(n) ? segs[i] !== "" : n.toLowerCase() === segs[i].toLowerCase())) continue;
      return "#/" + pat.map((p, i) => (isParam(p) ? encodeURIComponent(segs[i]) : p)).join("/");
    }
    return null;
  }

  function nav(active, vertical) {
    const n = h("nav", "dicto-nav" + (vertical ? " vertical" : ""));
    n.dataset.key = "nav";
    n.setAttribute("aria-label", T.nav);
    // Auf einer Detailseite (`server/{name}`) bleibt die Hauptseite (`server`) markiert.
    const parent = active && active.params && active.params.length ? active.slug.split("/")[0] : null;
    for (const sc of navScreens()) {
      const on = sc === active || sc.slug === parent;
      const a = h("a", "dicto-nav-link" + (on ? " active" : ""));
      a.href = "#/" + sc.slug;
      a.dataset.key = "nav:" + sc.slug;
      if (sc.icon) a.append(h("span", "dicto-nav-icon", sc.icon));
      a.append(h("span", "dicto-nav-label", sc.name));
      if (sc === active) a.setAttribute("aria-current", "page");
      // Selbst wechseln statt dem Browser zu überlassen – funktioniert so auch in eingebetteten Vorschauen.
      a.onclick = (e) => {
        if (e.ctrlKey || e.metaKey || e.shiftKey || e.button) return;
        e.preventDefault();
        if (location.hash !== "#/" + sc.slug) location.hash = "#/" + sc.slug;
      };
      n.append(a);
    }
    return n;
  }

  // Hell/Dunkel: folgt dem System, lässt sich aber umschalten (und wird gemerkt).
  const prefersDark = () => window.matchMedia && matchMedia("(prefers-color-scheme: dark)").matches;
  function storedTheme() {
    try { return localStorage.getItem("dicto-theme"); } catch (_) { return null; }
  }
  function applyTheme(theme) {
    if (theme) document.documentElement.dataset.theme = theme;
    else delete document.documentElement.dataset.theme;
  }
  const isDark = () => (document.documentElement.dataset.theme || (prefersDark() ? "dark" : "light")) === "dark";

  function themeButton() {
    const b = h("button", "dicto-theme");
    b.type = "button";
    b.dataset.key = "theme";
    const dark = isDark();
    b.textContent = dark ? "☀" : "☾";
    b.setAttribute("aria-label", dark ? T.light : T.dark);
    b.title = b.getAttribute("aria-label");
    b.onclick = () => {
      const next = isDark() ? "light" : "dark";
      applyTheme(next);
      try { localStorage.setItem("dicto-theme", next); } catch (_) {}
      render();
    };
    return b;
  }

  function storageKey(name) {
    return `dicto:${location.pathname}:${app.title}:${name}`;
  }

  function render() {
    usedAnchors = new Map();
    const route = currentRoute();
    const screen = route && route.screen;
    const sidebar = app.nav_left && navScreens().length > 1;
    const shell = h("div", "dicto-shell" + (sidebar ? " has-sidebar" : ""));
    shell.dataset.key = sidebar ? "shell-side" : "shell";

    if (sidebar) {
      const skip = h("a", "dicto-skip", T.skip);
      skip.href = "#dicto-content";
      skip.dataset.key = "skip";
      skip.onclick = (e) => {
        e.preventDefault();
        const target = document.getElementById("dicto-content");
        if (target) target.focus();
      };
      shell.append(skip);
      const aside = h("aside", "dicto-sidebar");
      aside.dataset.key = "sidebar";
      const brand = h("div", "dicto-brand");
      let logo;
      if (app.icon) {
        // `icon "logo.svg"`: das eigene Bild statt des Anfangsbuchstabens
        logo = h("img", "dicto-logo dicto-logo-img");
        logo.src = app.icon;
        logo.alt = "";
      } else logo = h("span", "dicto-logo", (app.title.trim()[0] || "D").toUpperCase());
      brand.append(logo, h("span", "dicto-brand-name", app.title));
      const foot = h("div", "dicto-sidebar-foot");
      foot.append(themeButton());
      aside.append(brand, nav(screen, true), foot);
      shell.append(aside);
    }

    const main = h("main", "dicto-main");
    main.dataset.key = "main";
    main.id = "dicto-content";
    main.tabIndex = -1;
    const content = h("div", "dicto-content");
    content.dataset.key = "content:" + (screen ? routeHash : "");
    for (const [k, msg] of Object.entries(loadErrors)) {
      const e = h("div", "dicto-error", msg);
      e.setAttribute("role", "alert");
      e.dataset.key = "err:" + k;
      content.append(e);
    }
    depth = 0;
    renderNodes(app.body, state, content, "r", false);
    if (screen) {
      if (!sidebar && navScreens().length > 1) {
        const bar = h("div", "dicto-topnav");
        bar.dataset.key = "topnav";
        bar.append(nav(screen, false), themeButton());
        content.append(bar);
      }
      // Detailseiten: Platzhalter als Variablen, nur auf dieser Seite
      const scope = Object.keys(route.params).length ? Object.assign(Object.create(state), route.params) : state;
      renderNodes(screen.body, scope, content, "s:" + screen.slug, false);
      // `Server/{name}` → „Mailserver · Server“
      const title = screen.name.replace(/\{([^}]+)\}/g, (_, k) => route.params[k] ?? "").split("/").map((x) => x.trim()).filter(Boolean).reverse().join(" · ");
      document.title = `${title} – ${app.title}`;
    }
    group(content);
    main.append(content);
    shell.append(main);

    const box = h("div");
    box.append(shell);
    morph(root, box);
    if (pendingAnchor && scrollToAnchor(pendingAnchor)) pendingAnchor = null;
    showLoading();
    refetchChanged();
    if (chartObserver) for (const f of root.querySelectorAll(".dicto-chart")) chartObserver.observe(f);

    // Gemerkte Dinge (`keep`) im Browser speichern.
    for (const s of app.state) {
      if (!s.keep) continue;
      try { localStorage.setItem(storageKey(s.name), JSON.stringify(state[s.name])); } catch (_) {}
    }
  }

  // ───────────── Daten laden ─────────────
  // Woher eine Variable geladen wird – bei Platzhaltern aus den aktuellen Werten berechnet.
  // `null`: ein Platzhalter ist noch leer, also nicht laden.
  function sourceOf(s) {
    if (s.fetch_api) {
      const api = app.apis.find((x) => x.name === s.fetch_api);
      if (api && api.params.some((p) => raw(state[p]).trim() === "")) return null;
      return apiUrl(s.fetch_api, state, undefined);
    }
    if (s.fetch_url) return urlOf(s.fetch_url, state, true);
    return s.fetch;
  }
  const loadedFrom = Object.create(null);
  const loadToken = Object.create(null);
  const pending = Object.create(null);

  async function load(s, quiet) {
    const url = sourceOf(s);
    // Leise nur, wenn schon Daten da sind – das erste Laden zeigt immer den Ladebalken.
    if (quiet && s.name in loadedFrom && !loadErrors[s.name]) quietLoads.add(s.name);
    else quietLoads.delete(s.name);
    loadedFrom[s.name] = url;
    const token = (loadToken[s.name] = (loadToken[s.name] || 0) + 1);
    if (url == null) {
      state[s.name] = [];
      delete loadErrors[s.name];
      loading.delete(s.name);
      render();
      return;
    }
    loading.add(s.name);
    showLoading();
    const label = s.fetch_api || url;
    let result, error;
    try {
      result = await request(url, {}, !!s.fetch_api);
    } catch (err) {
      error = s.fetch === "__dicto/checks" ? T.checksNeedServer : T.loadFailed(label, err.message);
    }
    // Eine ältere Antwort, die nach einer neueren ankommt, wird verworfen.
    if (token !== loadToken[s.name]) return;
    if (error) loadErrors[s.name] = error;
    else {
      state[s.name] = result;
      delete loadErrors[s.name];
    }
    loading.delete(s.name);
    render();
  }

  // Ändert sich eine Adresse mit Platzhaltern (z.B. weil jemand tippt), kurz warten und neu laden.
  function refetchChanged() {
    for (const s of app.state) {
      if (!s.fetch_url && !s.fetch_api) continue;
      if (!(s.name in loadedFrom)) continue; // erstes Laden passiert beim Start
      const url = sourceOf(s);
      if (url === loadedFrom[s.name]) { clearTimeout(pending[s.name]); continue; }
      clearTimeout(pending[s.name]);
      pending[s.name] = setTimeout(() => { if (sourceOf(s) !== loadedFrom[s.name]) load(s); }, 350);
    }
  }

  // `#kontakt`: hinscrollen, sobald es das Ziel gibt (Daten laden evtl. noch).
  let pendingAnchor = isRoute(location.hash) ? null : location.hash;
  function scrollToAnchor(hash) {
    let id = hash.slice(1);
    try { id = decodeURIComponent(id); } catch (_) {}
    if (id === "" || id.toLowerCase() === "top") { window.scrollTo(0, 0); return true; }
    const el = document.getElementById(id);
    if (!el) return false;
    // Ziel in einer zugeklappten Frage: aufklappen
    for (let d = el.closest("details"); d; d = d.parentElement.closest("details")) d.open = true;
    el.scrollIntoView();
    return true;
  }
  if (pendingAnchor) setTimeout(() => { pendingAnchor = null; }, 5000);

  // ───────────── Start ─────────────
  const sameKind = (a, b) => typeof a === typeof b && Array.isArray(a) === Array.isArray(b);

  applyTheme(storedTheme());
  if (window.matchMedia) matchMedia("(prefers-color-scheme: dark)").addEventListener?.("change", () => render());

  for (const s of app.state) {
    state[s.name] = s.fetch ? [] : ev(s.init, state);
    if (s.keep) {
      try {
        const saved = localStorage.getItem(storageKey(s.name));
        if (saved != null) {
          const v = JSON.parse(saved);
          if (sameKind(v, state[s.name])) state[s.name] = v;
        }
      } catch (_) {}
    }
  }

  if (DEV) {
    // Zustand über den Live-Reload hinweg behalten, solange die Art gleich bleibt.
    try {
      const saved = JSON.parse(sessionStorage.getItem("dicto-state") || "null");
      sessionStorage.removeItem("dicto-state");
      if (saved) {
        for (const s of app.state) {
          if (!s.fetch && s.name in saved && sameKind(saved[s.name], state[s.name])) state[s.name] = saved[s.name];
        }
      }
    } catch (_) {}
    setInterval(async () => {
      try {
        const r = await fetch("/__dicto/version", { cache: "no-store" });
        const v = Number(await r.text());
        if (v && v !== DEV) {
          try { sessionStorage.setItem("dicto-state", JSON.stringify(state)); } catch (_) {}
          location.reload();
        }
      } catch (_) {}
    }, 600);
  }

  render();
  app.state.filter((s) => s.fetch).forEach(load);
  for (const t of app.timers) setInterval(async () => { await run(t.actions, state, true); render(); }, t.ms);
  // Uhrzeit (`current time`) aktuell halten
  if (/"k":"(now|days)"/.test(JSON.stringify(app))) setInterval(render, 15000);
  window.addEventListener("hashchange", () => {
    const hash = location.hash;
    if (isRoute(hash)) {
      routeHash = hash;
      pendingAnchor = null;
      render();
      window.scrollTo(0, 0);
      return;
    }
    // Sprungziel: auf der Seite bleiben, zu der es gehört (auch nach Zurück im Browser)
    const st = history.state && typeof history.state === "object" ? history.state : {};
    if (typeof st.dictoRoute === "string" && st.dictoRoute !== routeHash) {
      routeHash = st.dictoRoute;
      pendingAnchor = hash;
      render();
    } else {
      try { history.replaceState({ ...st, dictoRoute: routeHash }, ""); } catch (_) {}
      if (!scrollToAnchor(hash)) pendingAnchor = hash;
    }
  });
})();
