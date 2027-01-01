//! Generates the types that a satellite needs from the protobuf contract.
use micropb_gen::{Config, Generator};

mod methods;

fn main() {
    println!("cargo:rerun-if-changed=../gen/vap.binpb");
    println!("cargo:rerun-if-changed=methods.rs");
    println!("cargo:rerun-if-changed=../gen/library.binpb");
    if std::env::var_os("CARGO_FEATURE_PROTOBUF").is_none() {
        return;
    }
    let out = std::path::PathBuf::from(std::env::var("OUT_DIR").unwrap()).join("vap.rs");
    let mut g = Generator::new();
    g.use_container_heapless();
    // micropb does not read the limits in the contract, so they are repeated here.
    // These cover a satellite's messages. The others get a small size, and are never used.
    let max = |n| Config::new().max_len(n).max_bytes(n);
    g.configure(".", max(8));
    for (field, n) in [
        ("Turn.conversation", 36),
        ("Audio.data", 1024),
        ("ListenStart.wake_word", 32),
        ("Transcript.text", 512),
    ] {
        g.configure(&format!(".vap.v1alpha1.{field}"), max(n));
    }
    g.configure(".buf", Config::new().skip(true));
    g.configure(".google", Config::new().skip(true));
    g.add_service_generator(methods::Methods);
    g.compile_fdset_file("../gen/vap.binpb", out).expect("run `just generate` first");

    // The generator in methods.rs must also work for a contract that has nothing to do with voice.
    let mut g = Generator::new();
    g.use_container_heapless();
    g.configure(".", max(8));
    g.add_service_generator(methods::Methods);
    g.compile_fdset_file("../gen/library.binpb", std::path::Path::new(&std::env::var("OUT_DIR").unwrap()).join("library.rs"))
        .expect("run `just generate` first");
}
