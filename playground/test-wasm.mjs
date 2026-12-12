// Kurztest für den WebAssembly-Compiler (läuft in GitHub Actions nach dem Bauen).
import { readFile } from "node:fs/promises";

const bytes = await readFile(new URL("./dicto.wasm", import.meta.url));
const { instance } = await WebAssembly.instantiate(bytes, {});
const ex = instance.exports;
const enc = new TextEncoder(), dec = new TextDecoder();

function compile(src, lang) {
  const b = enc.encode(src);
  const ptr = ex.dicto_alloc(b.length);
  new Uint8Array(ex.memory.buffer, ptr, b.length).set(b);
  ex.dicto_compile(ptr, b.length, lang === "de" ? 0 : 1);
  ex.dicto_free(ptr, b.length);
  return JSON.parse(dec.decode(new Uint8Array(ex.memory.buffer, ex.dicto_out_ptr(), ex.dicto_out_len())));
}

const ok = compile('page "Hi"\nshow "Hallo"', "en");
if (!ok.ok || !ok.html.startsWith("<!DOCTYPE html>")) throw new Error("Kompilieren fehlgeschlagen: " + JSON.stringify(ok).slice(0, 200));
const bad = compile('shwo "x"', "de");
if (bad.ok || !bad.errors.includes("Meintest du `show`?")) throw new Error("Fehlermeldung falsch: " + JSON.stringify(bad).slice(0, 200));
console.log(`✔ WebAssembly-Compiler funktioniert (${(bytes.length / 1024).toFixed(0)} KB)`);
