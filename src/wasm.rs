//! Schnittstelle für den Playground im Browser (WebAssembly).
//!
//! Bewusst ohne `wasm-bindgen`: Der Browser legt den Quelltext per `dicto_alloc` in den
//! Speicher, ruft `dicto_compile` auf und liest das Ergebnis (JSON) über
//! `dicto_out_ptr`/`dicto_out_len` wieder aus. Siehe `playground/dicto-wasm.js`.

use std::cell::RefCell;

use crate::i18n::{self, Lang};

thread_local! {
    static OUT: RefCell<Vec<u8>> = const { RefCell::new(Vec::new()) };
}

/// Reserviert `len` Bytes, in die der Browser den Quelltext schreibt.
#[unsafe(no_mangle)]
pub extern "C" fn dicto_alloc(len: usize) -> *mut u8 {
    let mut buf = Vec::<u8>::with_capacity(len.max(1));
    let ptr = buf.as_mut_ptr();
    std::mem::forget(buf);
    ptr
}

/// Gibt Speicher aus `dicto_alloc` wieder frei.
///
/// # Safety
/// `ptr` und `len` müssen genau aus einem `dicto_alloc(len)` stammen.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn dicto_free(ptr: *mut u8, len: usize) {
    drop(unsafe { Vec::from_raw_parts(ptr, 0, len.max(1)) });
}

/// Übersetzt den Quelltext. `lang`: 0 = Deutsch, 1 = Englisch. Ergebnis: siehe `dicto_out_*`.
///
/// # Safety
/// `ptr` muss auf `len` gültige Bytes zeigen.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn dicto_compile(ptr: *const u8, len: usize, lang: u32) {
    let bytes = unsafe { std::slice::from_raw_parts(ptr, len) };
    let src = String::from_utf8_lossy(bytes);
    i18n::set_thread_lang(if lang == 0 { Lang::De } else { Lang::En });
    let json = crate::compile_to_json(&src);
    OUT.with(|o| *o.borrow_mut() = json.into_bytes());
}

#[unsafe(no_mangle)]
pub extern "C" fn dicto_out_ptr() -> *const u8 {
    OUT.with(|o| o.borrow().as_ptr())
}

#[unsafe(no_mangle)]
pub extern "C" fn dicto_out_len() -> usize {
    OUT.with(|o| o.borrow().len())
}
