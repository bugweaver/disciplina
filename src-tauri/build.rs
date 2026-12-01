use std::env;
use std::path::PathBuf;

const DEFAULT_AUDIO: &[(&str, &str)] = &[
    ("resources/default-rain.mp3", "defaults/default-rain.mp3"),
    ("resources/default-phase.wav", "defaults/default-phase.wav"),
];

fn main() {
    for (source, _) in DEFAULT_AUDIO {
        println!("cargo:rerun-if-changed={source}");
    }
    inject_present_audio();
    tauri_build::build();
}

/// Tauri refuses to build when a listed resource is missing. These files stay
/// out of git, so only the ones on disk are added to the bundle.
fn inject_present_audio() {
    let root = PathBuf::from(env::var("CARGO_MANIFEST_DIR").unwrap());
    let mut resources = serde_json::Map::new();
    for (source, target) in DEFAULT_AUDIO {
        if root.join(source).is_file() {
            resources.insert((*source).to_string(), serde_json::json!(target));
        }
    }
    if resources.is_empty() {
        return;
    }

    let mut config = env::var("TAURI_CONFIG")
        .ok()
        .and_then(|raw| serde_json::from_str::<serde_json::Value>(&raw).ok())
        .unwrap_or_else(|| serde_json::json!({}));
    let bundle = config
        .as_object_mut()
        .expect("TAURI_CONFIG is a JSON object")
        .entry("bundle")
        .or_insert_with(|| serde_json::json!({}));
    let slot = bundle
        .as_object_mut()
        .expect("bundle config is a JSON object")
        .entry("resources")
        .or_insert_with(|| serde_json::json!({}));
    let map = slot
        .as_object_mut()
        .expect("bundle.resources is a JSON object");
    for (source, target) in resources {
        map.insert(source, target);
    }
    // Build scripts are single-threaded. Edition 2024 marks set_var unsafe.
    unsafe { env::set_var("TAURI_CONFIG", config.to_string()) };
}
