// Lädt den Dicto-Compiler (WebAssembly) und bietet compile(src, lang) an.
// Der Compiler ist Rust-Code aus src/lib.rs, übersetzt für den Browser.

export async function loadDicto(url = "dicto.wasm") {
  let instance;
  try {
    ({ instance } = await WebAssembly.instantiateStreaming(fetch(url), {}));
  } catch {
    const bytes = await (await fetch(url)).arrayBuffer();
    ({ instance } = await WebAssembly.instantiate(bytes, {}));
  }
  const ex = instance.exports;
  const enc = new TextEncoder();
  const dec = new TextDecoder();
  return {
    kind: "wasm",
    compile(src, lang) {
      const bytes = enc.encode(src);
      const ptr = ex.dicto_alloc(bytes.length);
      new Uint8Array(ex.memory.buffer, ptr, bytes.length).set(bytes);
      ex.dicto_compile(ptr, bytes.length, lang === "de" ? 0 : 1);
      ex.dicto_free(ptr, bytes.length);
      const out = new Uint8Array(ex.memory.buffer, ex.dicto_out_ptr(), ex.dicto_out_len());
      return JSON.parse(dec.decode(out));
    },
  };
}

// Nur für die lokale Entwicklung ohne WebAssembly-Build: der native Compiler hinter /__compile.
export function devBackend() {
  return {
    kind: "dev",
    compile(src, lang) {
      const xhr = new XMLHttpRequest();
      xhr.open("POST", `/__compile?lang=${lang}`, false);
      xhr.send(src);
      return JSON.parse(xhr.responseText);
    },
  };
}
