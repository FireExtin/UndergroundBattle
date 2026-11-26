// Effect shards are compiled into both kernels. Track the directory as well as
// its contents so adding a second JSON provider cannot bypass the loader.
use std::{collections::BTreeSet, env, fs, path::PathBuf};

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
    fs::write(&out, format!("&[{includes}]")).unwrap();

    // Generate closed serde symbols from the ABI names in the effect shards.
    let mut tags = [BTreeSet::new(), BTreeSet::new()];
    for path in shards {
        let cards: Vec<serde_json::Value> =
            serde_json::from_slice(&fs::read(path).unwrap()).unwrap();
        for ability in cards
            .iter()
            .flat_map(|c| c["abilities"].as_array())
            .flatten()
        {
            for wire in ability["ops"]
                .as_array()
                .unwrap()
                .iter()
                .filter_map(|op| op["spec"].get("wire"))
            {
                for (i, field) in ["op", "choice"].iter().enumerate() {
                    tags[i].insert(wire[field].as_str().unwrap().to_owned());
                }
            }
        }
    }
    let mut code = String::new();
    for (name, values) in ["StepTag", "ChoiceTag"].into_iter().zip(tags) {
        code.push_str(&format!("#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)] pub enum {name} {{"));
        for value in values {
            let symbol: String = value.chars().filter(char::is_ascii_alphanumeric).collect();
            code.push_str(&format!("#[serde(rename = {value:?})] Wire{symbol},"));
        }
        code.push_str("}\n");
    }
    fs::write(out.with_file_name("search_tags.rs"), code).unwrap();
}
