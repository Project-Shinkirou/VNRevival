use std::{env, fs, path::PathBuf};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    println!("cargo:rerun-if-env-changed=VNREVIVAL_CORE_VERSION");
    // Limit the linker argument to this cdylib, preserving CoreKit's SDK flags.
    if env::var("TARGET")? == "aarch64-apple-ios" {
        let plugin = "VNRevival";
        println!(
            "cargo:rustc-cdylib-link-arg=-Wl,-install_name,@rpath/{plugin}.framework/{plugin}"
        );
    }
    let root = PathBuf::from(env::var("CARGO_MANIFEST_DIR")?).canonicalize()?;
    let mut licenses = Vec::new();
    for (source, dest) in [
        ("LICENSE", "licenses/GPL-3.0.txt"),
        ("LICENSE-ShinkiEMU-MIT", "licenses/adapter-MIT.txt"),
        ("../LICENSE", "licenses/VNRevival-MIT.txt"),
        ("formats/LICENSE", "licenses/VNTools-rs-MIT.txt"),
        (
            "corekit/Assets/Fonts/OFL-NotoSansJP.txt",
            "licenses/NotoSansJP-OFL.txt",
        ),
    ] {
        let source = root.join(source).canonicalize()?;
        println!("cargo:rerun-if-changed={}", source.display());
        licenses.push(serde_json::json!({
            "source": source.to_string_lossy(),
            "dest": dest,
        }));
    }
    let manifest = serde_json::json!({
        "plugin_id": "VNRevival",
        "target": env::var("TARGET")?,
        "artifact_kind": "rust-cdylib",
        "native_library": null,
        "resources": [],
        "licenses": licenses,
    });
    let out = PathBuf::from(env::var("OUT_DIR")?);
    fs::create_dir_all(&out)?;
    fs::write(
        out.join("core-build.json"),
        serde_json::to_vec_pretty(&manifest)?,
    )?;
    Ok(())
}
