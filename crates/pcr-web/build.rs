//! Embarque le front (`web/`) dans le binaire : une release est un seul fichier, et le site servi
//! est toujours celui du code qui tourne. Seules les extensions que le site sert sont prises ; un
//! fichier caché n'est jamais pris, ni `node_modules`.

use std::{
    env,
    fmt::Write as _,
    fs,
    path::{Path, PathBuf},
};

const EXTENSIONS: &[&str] = &["html", "js", "css", "svg", "png", "ico", "woff2"];

fn main() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../web");
    let root = root.canonicalize().expect("web/ directory");
    println!("cargo:rerun-if-changed={}", root.display());
    let mut files = Vec::new();
    collect(&root, &mut files);
    files.sort();
    let mut out = String::from("&[\n");
    for file in &files {
        println!("cargo:rerun-if-changed={}", file.display());
        let bytes = fs::read(file).expect("readable web file");
        let path = file.strip_prefix(&root).expect("under web/");
        let path = path.to_str().expect("UTF-8 path").replace('\\', "/");
        let _ = writeln!(
            out,
            "    Asset {{ path: \"/{path}\", bytes: include_bytes!({:?}), etag: \"\\\"{:016x}\\\"\" }},",
            file.display().to_string(),
            fnv1a(&bytes),
        );
    }
    out.push_str("]\n");
    let dest = PathBuf::from(env::var("OUT_DIR").expect("OUT_DIR")).join("assets.rs");
    fs::write(dest, out).expect("writable OUT_DIR");
}

fn collect(dir: &Path, files: &mut Vec<PathBuf>) {
    for entry in fs::read_dir(dir).expect("readable web/ directory") {
        let path = entry.expect("directory entry").path();
        let hidden = path
            .file_name()
            .and_then(|name| name.to_str())
            .is_none_or(|name| name.starts_with('.'));
        // Les outils du typecheck (`npm ci`) ne font pas partie du site.
        if hidden || path.file_name().is_some_and(|name| name == "node_modules") {
            continue;
        }
        if path.is_dir() {
            println!("cargo:rerun-if-changed={}", path.display());
            collect(&path, files);
        } else if path
            .extension()
            .and_then(|ext| ext.to_str())
            .is_some_and(|ext| EXTENSIONS.contains(&ext))
        {
            files.push(path);
        }
    }
}

/// Une empreinte stable du contenu de l'en-tête `ETag` : pas de sécurité en jeu, seulement « a changé ».
fn fnv1a(bytes: &[u8]) -> u64 {
    bytes.iter().fold(0xcbf2_9ce4_8422_2325, |hash, byte| {
        (hash ^ u64::from(*byte)).wrapping_mul(0x0100_0000_01b3)
    })
}
