//! Needs `protoc`.

use micropb_gen::{Config, Generator};

fn main() {
    println!("cargo:rerun-if-changed=messages.proto");
    let out = std::path::PathBuf::from(std::env::var("OUT_DIR").unwrap()).join("messages.rs");
    let mut g = Generator::new();
    g.use_container_heapless();
    // Without a heap, every field needs a largest size. These are guesses.
    g.configure(".", Config::new().max_len(8).max_bytes(64));
    g.configure(".vap.bench.AudioChunk.audio", Config::new().max_bytes(1024));
    g.configure(".vap.bench.SkillRequest.text", Config::new().max_bytes(256));
    g.compile_protos(&["messages.proto"], out).expect("protoc and messages.proto");
}
