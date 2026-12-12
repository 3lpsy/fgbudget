fn main() {
    if std::env::var_os("CARGO_FEATURE_STANDALONE_TRAILER").is_none() {
        println!("cargo:rerun-if-changed=../../dist");
    } else {
        println!("cargo:rerun-if-changed=build.rs");
    }
}
