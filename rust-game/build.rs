// Effect shards are compiled into both kernels. Track the directory as well as
// its contents so adding a second JSON provider cannot bypass the loader.
use std::{env, fs, path::PathBuf};

fn main() {
    println!("cargo:rerun-if-changed=data/effects");
    let mut shards = fs::read_dir("data/effects")
        .expect("effect directory")
        .map(|entry| entry.unwrap().path())
        .filter(|path| path.extension().is_some_and(|ext| ext == "json"))
        .collect::<Vec<_>>();
    shards.sort();
    let includes = shards
        .iter()
        .map(|path| {
            format!(
                "include_str!(concat!(env!(\"CARGO_MANIFEST_DIR\"), {:?}))",
                format!("/{}", path.display())
            )
        })
        .collect::<Vec<_>>()
        .join(",\n");
    let out = PathBuf::from(env::var_os("OUT_DIR").unwrap()).join("effect_shards.rs");
    fs::write(out, format!("&[{includes}]")).unwrap();
}
