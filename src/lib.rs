//! Composition musicale : la forme de l'API, sans moteur pour l'instant.
//!
//! Aucun outil ne fabrique de résultat : la composition échoue en disant
//! pourquoi, et la liste ne montre que des fichiers réellement présents.
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MusicGenRequest {
    pub prompt: String,
    pub genre: Option<String>,
    #[serde(default = "default_duration")]
    pub duration_seconds: u32,
    pub output_dir: Option<PathBuf>,
}
fn default_duration() -> u32 {
    10
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MusicGenResult {
    pub audio_path: PathBuf,
    pub duration_seconds: f32,
    pub sample_rate: u32,
}

/// Les modèles présents, et ce qu'il faut en savoir avant d'y compter.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ModelesPresents {
    pub models: Vec<String>,
    pub message: String,
}

fn dossier_env(variable: &str) -> Option<PathBuf> {
    std::env::var_os(variable)
        .filter(|d| !d.is_empty())
        .map(PathBuf::from)
}

/// Les fragments de nom que ce morph revendique dans son catalogue (`owns`).
fn motifs() -> Vec<String> {
    let catalogue: serde_json::Value =
        serde_json::from_str(include_str!("../dist/marketplace.json")).unwrap_or_default();
    catalogue["owns"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|m| m.as_str().map(str::to_lowercase))
        .collect()
}

/// Les fichiers de poids sous `dossier`, réduits à ceux qui portent l'un des
/// `motifs` dans leur chemin (tous, sans motif).
fn poids_dans(dossier: &Path, motifs: &[String]) -> Vec<String> {
    const EXTENSIONS: [&str; 5] = ["gguf", "safetensors", "onnx", "bin", "ckpt"];
    walkdir::WalkDir::new(dossier)
        .into_iter()
        .filter_map(Result::ok)
        .filter(|e| e.file_type().is_file())
        .filter(|e| {
            e.path()
                .extension()
                .and_then(|x| x.to_str())
                .is_some_and(|x| EXTENSIONS.contains(&x.to_lowercase().as_str()))
        })
        .filter(|e| {
            let relatif = e.path().strip_prefix(dossier).unwrap_or(e.path());
            let nom = relatif.to_string_lossy().to_lowercase();
            motifs.is_empty() || motifs.iter().any(|m| nom.contains(m))
        })
        .map(|e| e.file_name().to_string_lossy().into_owned())
        .collect()
}

/// Les modèles de musique réellement présents : le dossier de l'extension, et ceux
/// de la bibliothèque commune qui portent un nom que le catalogue revendique.
/// Rien n'est inventé quand il n'y en a aucun.
pub fn list_music_models() -> ModelesPresents {
    recenser(
        dossier_env("LOCARYN_EXTENSION_MODELS_DIR").as_deref(),
        dossier_env("LOCARYN_MODELS_DIR").as_deref(),
    )
}

fn recenser(prive: Option<&Path>, commun: Option<&Path>) -> ModelesPresents {
    let mut models = prive.map(|d| poids_dans(d, &[])).unwrap_or_default();
    if let Some(dossier) = commun {
        models.extend(poids_dans(dossier, &motifs()));
    }
    models.sort();
    models.dedup();
    let message = if models.is_empty() {
        "Aucun modèle de musique n'est installé. Ce morph n'a de toute façon aucun moteur audio : en installer un ne permettrait pas encore de générer."
    } else {
        "Ces fichiers sont sur le disque, mais ce morph n'a aucun moteur audio : il ne peut pas encore s'en servir."
    };
    ModelesPresents {
        models,
        message: message.into(),
    }
}

/// Non implémenté. La signature est conservée pour que l'interface et le
/// serveur MCP gardent leur forme, mais l'appel échoue franchement plutôt
/// que de fabriquer un résultat.
pub async fn generate_music(_req: MusicGenRequest) -> Result<MusicGenResult, String> {
    Err("La génération musicale n'est pas possible : ce morph n'embarque aucun moteur audio. Aucun fichier n'a été produit.".into())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn dossier(nom: &str, fichiers: &[&str]) -> PathBuf {
        let d =
            std::env::temp_dir().join(format!("locaryn-music-gen-{nom}-{}", std::process::id()));
        std::fs::create_dir_all(&d).expect("dossier d'essai");
        for f in fichiers {
            std::fs::write(d.join(f), b"x").expect("fichier d'essai");
        }
        d
    }

    #[test]
    fn rien_d_installe_ne_rend_aucun_nom() {
        let absent = std::env::temp_dir().join("locaryn-music-gen-absent");
        for vu in [recenser(None, None), recenser(Some(&absent), Some(&absent))] {
            assert!(vu.models.is_empty(), "{:?}", vu.models);
            assert!(vu.message.starts_with("Aucun modèle"), "{}", vu.message);
        }
    }

    /// Un modèle de conversation de la bibliothèque commune n'est pas à nous.
    #[test]
    fn seuls_les_fichiers_presents_et_concernes_sont_listes() {
        let commun = dossier(
            "commun",
            &[
                "musicgen-small.safetensors",
                "qwen3-8b.gguf",
                "musicgen-small.safetensors.txt",
            ],
        );
        let prive = dossier("prive", &["perso.onnx"]);
        let vu = recenser(Some(&prive), Some(&commun));
        let mut attendus = vec![
            "perso.onnx".to_string(),
            "musicgen-small.safetensors".to_string(),
        ];
        attendus.sort();
        assert_eq!(vu.models, attendus);
        for d in [commun, prive] {
            std::fs::remove_dir_all(d).expect("retrait");
        }
    }
}
