//! twilight valide les composants d'un nouveau message au moment où on les ajoute, avec les règles
//! v1 tant que le drapeau `IS_COMPONENTS_V2` n'est pas posé : un `.components(…)` avant `.flags(…)`
//! fait refuser tout conteneur, sans que rien ne casse à la compilation. Seuls les envois qui créent
//! un message valident ainsi (`create_message`, `create_followup`, `execute_webhook`) ; ce garde-fou
//! relit leurs chaînes d'appels : `.flags(` y vient toujours avant `.components(`.

/// Les requêtes qui valident les composants à leur ajout.
const VALIDATING: [&str; 3] = [".create_message(", ".create_followup(", ".execute_webhook("];

use std::{fs, path::Path};

fn sources(dir: &Path, out: &mut Vec<(String, String)>) {
    for entry in fs::read_dir(dir).expect("read dir") {
        let path = entry.expect("entry").path();
        if path.is_dir() {
            sources(&path, out);
        } else if path.extension().is_some_and(|ext| ext == "rs") {
            let text = fs::read_to_string(&path).expect("read source");
            out.push((path.display().to_string(), text));
        }
    }
}

#[test]
fn flags_come_before_components() {
    let mut files = Vec::new();
    sources(
        &Path::new(env!("CARGO_MANIFEST_DIR")).join("src"),
        &mut files,
    );
    let mut wrong = Vec::new();
    for (path, text) in &files {
        let lines: Vec<&str> = text.lines().collect();
        for (index, line) in lines.iter().enumerate() {
            if !line.trim_start().starts_with(".components(") {
                continue;
            }
            // Le début de la chaîne : la première ligne au-dessus qui ne commence pas par un point,
            // et les maillons qui la suivent.
            let head = lines[..index]
                .iter()
                .rev()
                .take_while(|above| above.trim_start().starts_with('.'))
                .chain(
                    lines[..index]
                        .iter()
                        .rev()
                        .find(|above| !above.trim_start().starts_with('.')),
                )
                .any(|above| VALIDATING.iter().any(|call| above.contains(call)));
            if !head {
                continue;
            }
            // La suite de la chaîne, jusqu'à son `.await` ou sa fin.
            for next in lines.iter().skip(index + 1) {
                let next = next.trim_start();
                if next.starts_with(".flags(") {
                    wrong.push(format!("{path}:{}", index + 1));
                }
                if !next.starts_with('.') || next.starts_with(".await") {
                    break;
                }
            }
        }
    }
    assert!(
        wrong.is_empty(),
        ".flags(…) après .components(…) : {wrong:?}"
    );
}
