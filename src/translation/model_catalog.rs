//! Explicit opt-in installation of immutable, checksum-verified local translation models.
use crate::lang::Language;
use anyhow::{anyhow, bail, Result};
use serde::Deserialize;
use sha2::{Digest, Sha256};
use std::{
    io::{Read, Write},
    path::Path,
    sync::OnceLock,
    time::Duration,
};

#[derive(Debug, Clone, Deserialize)]
pub struct ModelSpec {
    pub pair: String,
    pub repo: String,
    pub revision: String,
    pub files: Vec<ModelFile>,
    pub target_prefix: Option<String>,
    pub base_model: String,
    pub licenses: Vec<String>,
}
#[derive(Debug, Clone, Deserialize)]
pub struct ModelFile {
    pub name: String,
    pub remote: String,
    pub size: u64,
    pub sha256: String,
}
impl ModelSpec {
    pub fn size(&self) -> u64 {
        self.files.iter().map(|f| f.size).sum()
    }
}

pub fn catalog() -> &'static [ModelSpec] {
    static CATALOG: OnceLock<Vec<ModelSpec>> = OnceLock::new();
    CATALOG
        .get_or_init(|| {
            serde_json::from_str(include_str!("../../models/opus-catalog.json"))
                .expect("Checked-in catalog")
        })
        .as_slice()
}

pub fn model_spec(from: Language, to: Language) -> Option<&'static ModelSpec> {
    let pair = format!("{}-{}", from.code(), to.code());
    catalog().iter().find(|m| m.pair == pair)
}

pub fn verify_model_files(spec: &ModelSpec, root: &Path) -> Result<()> {
    for file in &spec.files {
        let path = root.join(&file.name);
        let mut input = std::fs::File::open(&path)?;
        if input.metadata()?.len() != file.size {
            bail!("Modelo dañado: tamaño de {} no coincide", file.name);
        }
        let mut hasher = Sha256::new();
        let mut buffer = [0u8; 65536];
        loop {
            let n = input.read(&mut buffer)?;
            if n == 0 {
                break;
            }
            hasher.update(&buffer[..n]);
        }
        if format!("{:x}", hasher.finalize()) != file.sha256 {
            bail!("Modelo dañado: SHA-256 de {} no coincide", file.name);
        }
    }
    Ok(())
}

pub fn target_prefix(from: Language, to: Language) -> Option<&'static str> {
    let pair = format!("{}-{}", from.code(), to.code());
    catalog()
        .iter()
        .find(|m| m.pair == pair)
        .and_then(|m| m.target_prefix.as_deref())
}

pub fn install(root: &Path, spec: &ModelSpec, progress: impl Fn(f32)) -> Result<()> {
    let final_dir = root.join(&spec.pair);
    if final_dir.exists() {
        if spec.files.iter().all(|f| final_dir.join(&f.name).is_file()) {
            bail!("El modelo ya está instalado; no se sobrescribirá");
        }
        bail!("La carpeta {} ya existe e incluye una instalación incompleta. Revisa los archivos antes de reintentar.",final_dir.display());
    }
    std::fs::create_dir_all(root)?;
    let staging = root.join(format!(".{}-{}", spec.pair, uuid::Uuid::new_v4()));
    std::fs::create_dir(&staging)?;
    let result = (|| -> Result<()> {
        let client = reqwest::blocking::Client::builder()
            .connect_timeout(Duration::from_secs(30))
            .timeout(Duration::from_secs(600))
            .build()?;
        let mut total = 0u64;
        for file in &spec.files {
            let url = format!(
                "https://huggingface.co/{}/resolve/{}/{}",
                spec.repo, spec.revision, file.remote
            );
            let mut response = client.get(url).send()?.error_for_status()?;
            let mut output = std::fs::File::create(staging.join(&file.name))?;
            let mut hasher = Sha256::new();
            let (mut n, mut buffer) = (0u64, [0u8; 65536]);
            loop {
                let got = response.read(&mut buffer)?;
                if got == 0 {
                    break;
                }
                n += got as u64;
                if n > file.size {
                    bail!("Tamaño excedido para {}", file.name);
                }
                hasher.update(&buffer[..got]);
                output.write_all(&buffer[..got])?;
                progress((total + n) as f32 / spec.size() as f32);
            }
            if n != file.size || format!("{:x}", hasher.finalize()) != file.sha256 {
                return Err(anyhow!("Verificación SHA-256 fallida para {}", file.name));
            }
            output.sync_all()?;
            total += n;
        }
        // Keep the license/revision/source metadata beside the model for offline provenance.
        std::fs::write(
            staging.join("source.txt"),
            format!("ONNX conversion: {}\nRevision: {}\nSource: https://huggingface.co/{}\nLicenses: {}\n", spec.repo, spec.revision, spec.base_model, spec.licenses.join(", ")),
        )?;
        std::fs::rename(&staging, &final_dir)?;
        Ok(())
    })();
    if result.is_err() {
        let _ = std::fs::remove_dir_all(&staging);
    }
    result
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn catalog_has_basic_pairs_and_hashes() {
        assert!(catalog().iter().any(|m| m.pair == "es-en"));
        assert!(catalog().iter().any(|m| m.pair == "en-es"));
        for spec in catalog() {
            assert_eq!(spec.revision.len(), 40);
            assert_eq!(spec.files.len(), 4);
            for f in &spec.files {
                assert!(f.size > 0 && f.sha256.len() == 64 && !f.name.contains('/'));
            }
        }
    }
}
