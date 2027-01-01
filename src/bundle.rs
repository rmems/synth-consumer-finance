use std::fmt;
use std::fs;
use std::path::{Path, PathBuf};

use crate::generator::{generate_records, Seed};
use crate::json::{kv, Json, JsonError};
use crate::model::{
    ValidationError, BATCH_MANIFEST_SCHEMA_VERSION, DATASET_SPLIT, FAMILY_ID,
    GENERATION_INPUT_SCHEMA_VERSION, GENERATOR_VERSION, MANIFEST_SCHEMA_VERSION,
};
use crate::reconcile::ReconcileError;
use crate::sha256::sha256_hex;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FileHash {
    pub file: String,
    pub sha256: String,
}

impl FileHash {
    fn to_json(&self) -> Json {
        Json::Object(vec![
            kv("file", Json::Str(self.file.clone())),
            kv("sha256", Json::Str(self.sha256.clone())),
        ])
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Manifest {
    pub schema_version: String,
    pub generator_version: String,
    pub fictional: bool,
    pub seed: String,
    pub hash_algorithm: String,
    pub input_hash: String,
    pub output_hashes: Vec<FileHash>,
    pub output_bundle_hash: String,
    pub replay_instructions: Vec<String>,
}

impl Manifest {
    pub fn to_json(&self) -> Json {
        Json::Object(vec![
            kv("schema_version", Json::Str(self.schema_version.clone())),
            kv(
                "generator_version",
                Json::Str(self.generator_version.clone()),
            ),
            kv("fictional", Json::Bool(self.fictional)),
            kv("seed", Json::Str(self.seed.clone())),
            kv("hash_algorithm", Json::Str(self.hash_algorithm.clone())),
            kv("input_hash", Json::Str(self.input_hash.clone())),
            kv(
                "output_hashes",
                Json::Array(self.output_hashes.iter().map(FileHash::to_json).collect()),
            ),
            kv(
                "output_bundle_hash",
                Json::Str(self.output_bundle_hash.clone()),
            ),
            kv(
                "replay_instructions",
                Json::Array(
                    self.replay_instructions
                        .iter()
                        .map(|line| Json::Str(line.clone()))
                        .collect(),
                ),
            ),
        ])
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GeneratedBundle {
    pub case: crate::model::CaseRecord,
    pub assistant_input: crate::model::AssistantInput,
    pub answer_key: crate::model::AnswerKey,
    pub manifest: Manifest,
}

impl GeneratedBundle {
    pub fn output_files(&self) -> Vec<(&'static str, String)> {
        vec![
            ("case.json", self.case.to_json().render_pretty()),
            (
                "assistant_input.json",
                self.assistant_input.to_json().render_pretty(),
            ),
            ("answer_key.json", self.answer_key.to_json().render_pretty()),
        ]
    }

    pub fn files(&self) -> Vec<(&'static str, String)> {
        let mut files = self.output_files();
        files.push(("manifest.json", self.manifest.to_json().render_pretty()));
        files
    }
}

#[derive(Debug)]
pub enum BundleError {
    Validation(ValidationError),
    Reconcile(ReconcileError),
    SeedDuplicate(String),
    EmptyBatch,
    InvalidJobs(usize),
    Json(JsonError),
    Manifest(String),
    Io { path: PathBuf, message: String },
    Mismatch { path: PathBuf, detail: String },
    WorkerPanic,
}

impl fmt::Display for BundleError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            BundleError::Validation(error) => write!(f, "{error}"),
            BundleError::Reconcile(error) => write!(f, "{error}"),
            BundleError::SeedDuplicate(seed) => write!(f, "duplicate seed in batch: {seed}"),
            BundleError::EmptyBatch => write!(f, "batch requires at least one seed"),
            BundleError::InvalidJobs(jobs) => {
                write!(f, "--jobs must be at least 1, got {jobs}")
            }
            BundleError::Json(error) => write!(f, "malformed manifest JSON: {error}"),
            BundleError::Manifest(message) => write!(f, "manifest error: {message}"),
            BundleError::Io { path, message } => {
                write!(f, "I/O error for {}: {message}", path.display())
            }
            BundleError::Mismatch { path, detail } => {
                write!(f, "replay mismatch at {}: {detail}", path.display())
            }
            BundleError::WorkerPanic => write!(f, "parallel batch worker failed"),
        }
    }
}

impl std::error::Error for BundleError {}

fn io_error(path: &Path, error: &std::io::Error) -> BundleError {
    BundleError::Io {
        path: path.to_path_buf(),
        message: error.to_string(),
    }
}

pub fn input_hash(seed: &str) -> String {
    let descriptor = Json::Object(vec![
        kv(
            "schema_version",
            Json::Str(GENERATION_INPUT_SCHEMA_VERSION.to_string()),
        ),
        kv(
            "generator_version",
            Json::Str(GENERATOR_VERSION.to_string()),
        ),
        kv("seed", Json::Str(seed.to_string())),
    ]);
    sha256_hex(descriptor.render_pretty().as_bytes())
}

fn output_hashes(files: &[(&str, String)]) -> Vec<FileHash> {
    files
        .iter()
        .map(|(file, content)| FileHash {
            file: (*file).to_string(),
            sha256: sha256_hex(content.as_bytes()),
        })
        .collect()
}

fn output_bundle_hash(hashes: &[FileHash]) -> String {
    let mut material = String::new();
    for hash in hashes {
        material.push_str(&hash.file);
        material.push_str(": ");
        material.push_str(&hash.sha256);
        material.push('\n');
    }
    sha256_hex(material.as_bytes())
}

pub fn generate(seed: &str) -> Result<GeneratedBundle, BundleError> {
    let parsed_seed = Seed::parse(seed).map_err(BundleError::Validation)?;
    let records = generate_records(&parsed_seed).map_err(BundleError::Reconcile)?;

    let output_files = [
        ("case.json", records.case.to_json().render_pretty()),
        (
            "assistant_input.json",
            records.assistant_input.to_json().render_pretty(),
        ),
        (
            "answer_key.json",
            records.answer_key.to_json().render_pretty(),
        ),
    ];
    let hashes = output_hashes(&output_files);
    let combined_hash = output_bundle_hash(&hashes);
    let manifest = Manifest {
        schema_version: MANIFEST_SCHEMA_VERSION.to_string(),
        generator_version: GENERATOR_VERSION.to_string(),
        fictional: true,
        seed: parsed_seed.as_str().to_string(),
        hash_algorithm: "sha256".to_string(),
        input_hash: input_hash(parsed_seed.as_str()),
        output_hashes: hashes,
        output_bundle_hash: combined_hash,
        replay_instructions: vec![
            format!(
                "cargo run --offline --quiet -- generate --seed {} --out <new-directory>",
                parsed_seed.as_str()
            ),
            "cargo run --offline --quiet -- replay --bundle <directory>".to_string(),
        ],
    };

    Ok(GeneratedBundle {
        case: records.case,
        assistant_input: records.assistant_input,
        answer_key: records.answer_key,
        manifest,
    })
}

pub fn write_bundle(bundle: &GeneratedBundle, dir: &Path) -> Result<(), BundleError> {
    fs::create_dir_all(dir).map_err(|error| io_error(dir, &error))?;
    for (name, content) in bundle.files() {
        let path = dir.join(name);
        fs::write(&path, content.as_bytes()).map_err(|error| io_error(&path, &error))?;
    }
    Ok(())
}

fn required_str<'a>(value: &'a Json, key: &str) -> Result<&'a str, BundleError> {
    value
        .get(key)
        .and_then(Json::as_str)
        .ok_or_else(|| BundleError::Manifest(format!("field '{key}' must be a string")))
}

pub fn replay_bundle(dir: &Path) -> Result<GeneratedBundle, BundleError> {
    let manifest_path = dir.join("manifest.json");
    let manifest_text =
        fs::read_to_string(&manifest_path).map_err(|error| io_error(&manifest_path, &error))?;
    let manifest_json = Json::parse(&manifest_text).map_err(BundleError::Json)?;
    let schema = required_str(&manifest_json, "schema_version")?;
    if schema != MANIFEST_SCHEMA_VERSION {
        return Err(BundleError::Manifest(format!(
            "unsupported manifest schema version: {schema}"
        )));
    }
    let generator_version = required_str(&manifest_json, "generator_version")?;
    if generator_version != GENERATOR_VERSION {
        return Err(BundleError::Manifest(format!(
            "generator version mismatch: manifest has {generator_version}, binary is {GENERATOR_VERSION}"
        )));
    }
    let seed = required_str(&manifest_json, "seed")?;
    let regenerated = generate(seed)?;

    for (name, expected) in regenerated.files() {
        let path = dir.join(name);
        let actual = fs::read(&path).map_err(|error| io_error(&path, &error))?;
        if actual != expected.as_bytes() {
            return Err(BundleError::Mismatch {
                path,
                detail: format!("{name} does not match regenerated output for seed {seed}"),
            });
        }
    }
    Ok(regenerated)
}

pub fn generate_batch(seeds: &[String], jobs: usize) -> Result<Vec<GeneratedBundle>, BundleError> {
    if seeds.is_empty() {
        return Err(BundleError::EmptyBatch);
    }
    if jobs == 0 {
        return Err(BundleError::InvalidJobs(jobs));
    }
    let mut validated: Vec<Seed> = Vec::with_capacity(seeds.len());
    for raw in seeds {
        let seed = Seed::parse(raw).map_err(BundleError::Validation)?;
        if validated
            .iter()
            .any(|known| known.as_str() == seed.as_str())
        {
            return Err(BundleError::SeedDuplicate(seed.as_str().to_string()));
        }
        validated.push(seed);
    }

    if jobs <= 1 || validated.len() == 1 {
        let mut bundles = Vec::with_capacity(validated.len());
        for seed in &validated {
            bundles.push(generate(seed.as_str())?);
        }
        return Ok(bundles);
    }

    let workers = jobs.min(validated.len());
    let chunk_size = validated.len().div_ceil(workers);
    std::thread::scope(|scope| {
        let handles: Vec<_> = validated
            .chunks(chunk_size)
            .map(|chunk| {
                scope.spawn(move || {
                    chunk
                        .iter()
                        .map(|seed| generate(seed.as_str()))
                        .collect::<Vec<_>>()
                })
            })
            .collect();
        let mut bundles = Vec::with_capacity(validated.len());
        for handle in handles {
            let results = handle.join().map_err(|_| BundleError::WorkerPanic)?;
            for result in results {
                bundles.push(result?);
            }
        }
        Ok(bundles)
    })
}

fn batch_manifest(bundles: &[GeneratedBundle]) -> Result<String, BundleError> {
    let mut entries = Vec::with_capacity(bundles.len());
    for bundle in bundles {
        let manifest_json = bundle.manifest.to_json().render_pretty();
        entries.push(Json::Object(vec![
            kv("seed", Json::Str(bundle.manifest.seed.clone())),
            kv("case_id", Json::Str(bundle.case.id.clone())),
            kv("directory", Json::Str(bundle.case.id.clone())),
            kv("input_hash", Json::Str(bundle.manifest.input_hash.clone())),
            kv(
                "output_bundle_hash",
                Json::Str(bundle.manifest.output_bundle_hash.clone()),
            ),
            kv(
                "manifest_sha256",
                Json::Str(sha256_hex(manifest_json.as_bytes())),
            ),
        ]));
    }
    let root = Json::Object(vec![
        kv(
            "schema_version",
            Json::Str(BATCH_MANIFEST_SCHEMA_VERSION.to_string()),
        ),
        kv(
            "generator_version",
            Json::Str(GENERATOR_VERSION.to_string()),
        ),
        kv("fictional", Json::Bool(true)),
        kv("family_id", Json::Str(FAMILY_ID.to_string())),
        kv("dataset_split", Json::Str(DATASET_SPLIT.to_string())),
        kv("entries", Json::Array(entries)),
        kv(
            "replay_instructions",
            Json::Array(vec![Json::Str(
                "cargo run --offline --quiet -- replay --bundle <directory>".to_string(),
            )]),
        ),
    ]);
    Ok(root.render_pretty())
}

pub fn write_batch(bundles: &[GeneratedBundle], dir: &Path) -> Result<(), BundleError> {
    if bundles.is_empty() {
        return Err(BundleError::EmptyBatch);
    }
    fs::create_dir_all(dir).map_err(|error| io_error(dir, &error))?;
    for bundle in bundles {
        let case_dir = dir.join(&bundle.case.id);
        write_bundle(bundle, &case_dir)?;
    }
    let manifest_text = batch_manifest(bundles)?;
    let manifest_path = dir.join("batch_manifest.json");
    fs::write(&manifest_path, manifest_text.as_bytes())
        .map_err(|error| io_error(&manifest_path, &error))?;
    Ok(())
}

fn replay_batch(dir: &Path) -> Result<Vec<String>, BundleError> {
    let manifest_path = dir.join("batch_manifest.json");
    let manifest_text =
        fs::read_to_string(&manifest_path).map_err(|error| io_error(&manifest_path, &error))?;
    let manifest_json = Json::parse(&manifest_text).map_err(BundleError::Json)?;
    let schema = required_str(&manifest_json, "schema_version")?;
    if schema != BATCH_MANIFEST_SCHEMA_VERSION {
        return Err(BundleError::Manifest(format!(
            "unsupported batch manifest schema version: {schema}"
        )));
    }
    let generator_version = required_str(&manifest_json, "generator_version")?;
    if generator_version != GENERATOR_VERSION {
        return Err(BundleError::Manifest(format!(
            "generator version mismatch: manifest has {generator_version}, binary is {GENERATOR_VERSION}"
        )));
    }
    let entries = manifest_json
        .get("entries")
        .and_then(Json::as_array)
        .ok_or_else(|| BundleError::Manifest("field 'entries' must be an array".to_string()))?;
    if entries.is_empty() {
        return Err(BundleError::EmptyBatch);
    }
    let mut seeds = Vec::with_capacity(entries.len());
    for entry in entries {
        seeds.push(required_str(entry, "seed")?.to_string());
    }

    let regenerated = generate_batch(&seeds, 1)?;
    let expected_manifest = batch_manifest(&regenerated)?;
    if manifest_text != expected_manifest {
        return Err(BundleError::Mismatch {
            path: manifest_path,
            detail: format!(
                "batch_manifest.json does not match regenerated output for {} seed(s)",
                seeds.len()
            ),
        });
    }
    for bundle in &regenerated {
        let case_dir = dir.join(&bundle.case.id);
        for (name, expected) in bundle.files() {
            let path = case_dir.join(name);
            let actual = fs::read(&path).map_err(|error| io_error(&path, &error))?;
            if actual != expected.as_bytes() {
                return Err(BundleError::Mismatch {
                    path,
                    detail: format!(
                        "{name} does not match regenerated output for seed {}",
                        bundle.manifest.seed
                    ),
                });
            }
        }
    }
    Ok(regenerated
        .into_iter()
        .map(|bundle| bundle.case.id)
        .collect())
}

pub fn replay(dir: &Path) -> Result<Vec<String>, BundleError> {
    if dir.join("manifest.json").exists() {
        let bundle = replay_bundle(dir)?;
        Ok(vec![bundle.case.id])
    } else if dir.join("batch_manifest.json").exists() {
        replay_batch(dir)
    } else {
        Err(BundleError::Manifest(format!(
            "no manifest.json or batch_manifest.json found in {}",
            dir.display()
        )))
    }
}

#[cfg(test)]
mod tests {
    use super::{generate, input_hash};
    use crate::model::GENERATOR_VERSION;

    #[test]
    fn generates_stable_hashes_for_same_seed() {
        let first = generate("cf1-demo").expect("bundle");
        let second = generate("cf1-demo").expect("bundle");
        assert_eq!(first, second);
        assert_eq!(first.manifest.generator_version, GENERATOR_VERSION);
        assert_eq!(first.manifest.seed, "cf1-demo");
        assert_eq!(first.manifest.hash_algorithm, "sha256");
        assert_eq!(first.manifest.input_hash.len(), 64);
        assert_eq!(first.manifest.output_hashes.len(), 3);
        assert_eq!(first.manifest.output_bundle_hash.len(), 64);
        assert_eq!(first.manifest.input_hash, input_hash("cf1-demo"));
        assert_eq!(first.files(), second.files());
    }

    #[test]
    fn rejects_malformed_seed() {
        assert!(generate("").is_err());
        assert!(generate("bad seed").is_err());
    }

    #[test]
    fn batch_serial_and_parallel_are_identical() {
        let seeds: Vec<String> = ["cf1-a", "cf1-b", "cf1-c", "cf1-d"]
            .iter()
            .map(|seed| (*seed).to_string())
            .collect();
        let serial = super::generate_batch(&seeds, 1).expect("serial batch");
        let parallel = super::generate_batch(&seeds, 4).expect("parallel batch");
        assert_eq!(serial, parallel);
        let mut jobs_two = super::generate_batch(&seeds, 2).expect("two workers");
        assert_eq!(serial, jobs_two);
        jobs_two.clear();
        assert!(jobs_two.is_empty());
    }

    #[test]
    fn batch_rejects_duplicates_and_zero_jobs() {
        let seeds = vec!["cf1-a".to_string(), "cf1-a".to_string()];
        assert!(matches!(
            super::generate_batch(&seeds, 1),
            Err(super::BundleError::SeedDuplicate(_))
        ));
        assert!(matches!(
            super::generate_batch(&["cf1-a".to_string()], 0),
            Err(super::BundleError::InvalidJobs(0))
        ));
    }
}
