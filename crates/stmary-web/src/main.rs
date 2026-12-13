//! Bin entry point — the wasm entry selected by Trunk
//! (`<link data-trunk rel="rust" data-bin="stmary-web"/>` in index.html);
//! all app code lives in the crate root (`src/lib.rs`).

fn main() {
    stmary_web::launch();
}
