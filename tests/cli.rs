use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

fn test_root(name: &str) -> PathBuf {
    let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("target")
        .join("test-output")
        .join(name);
    if dir.exists() {
        fs::remove_dir_all(&dir).expect("clean test output directory");
    }
    fs::create_dir_all(&dir).expect("create test output directory");
    dir
}

fn run_cli(args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_synth-consumer-finance"))
        .args(args)
        .output()
        .expect("run synth-consumer-finance")
}

fn utf8_path(path: &Path) -> &str {
    path.to_str().expect("test path is UTF-8")
}

fn collect_into(root: &Path, dir: &Path, out: &mut Vec<(String, Vec<u8>)>) {
    let mut entries: Vec<_> = fs::read_dir(dir)
        .expect("read directory")
        .map(|entry| entry.expect("directory entry"))
        .collect();
    entries.sort_by_key(|entry| entry.file_name());
    for entry in entries {
        let path = entry.path();
        if path.is_dir() {
            collect_into(root, &path, out);
        } else {
            let relative = path
                .strip_prefix(root)
                .expect("path under root")
                .to_string_lossy()
                .replace('\\', "/");
            out.push((relative, fs::read(&path).expect("read output file")));
        }
    }
}

fn collect_tree(root: &Path) -> Vec<(String, Vec<u8>)> {
    let mut files = Vec::new();
    collect_into(root, root, &mut files);
    files.sort_by(|left, right| left.0.cmp(&right.0));
    files
}

#[test]
fn help_and_version_work() {
    let help = run_cli(&["--help"]);
    assert!(help.status.success());
    let help_text = String::from_utf8_lossy(&help.stdout);
    assert!(help_text.contains("USAGE:"));
    assert!(help_text.contains("generate --seed <seed> --out <directory>"));

    let version = run_cli(&["--version"]);
    assert!(version.status.success());
    assert!(String::from_utf8_lossy(&version.stdout).contains("synth-consumer-finance 0.1.0"));
}

#[test]
fn generate_and_replay_fixture_offline() {
    let root = test_root("cli-generate");
    let out = root.join("bundle");
    let generated = run_cli(&[
        "generate",
        "--seed",
        "cf1-cli-demo",
        "--out",
        utf8_path(&out),
    ]);
    assert!(
        generated.status.success(),
        "generate failed: {}",
        String::from_utf8_lossy(&generated.stderr)
    );
    for name in [
        "case.json",
        "assistant_input.json",
        "answer_key.json",
        "manifest.json",
    ] {
        assert!(out.join(name).is_file(), "missing {name}");
    }

    let manifest = fs::read_to_string(out.join("manifest.json")).expect("manifest");
    assert!(manifest.contains("\"seed\": \"cf1-cli-demo\""));
    assert!(manifest.contains("\"generator_version\": \"0.1.0\""));
    assert!(manifest.contains("\"input_hash\""));
    assert!(manifest.contains("\"output_hashes\""));
    assert!(manifest.contains("\"replay_instructions\""));
    assert!(manifest.contains("cargo run --offline --quiet -- replay --bundle <directory>"));

    let answer_key = fs::read_to_string(out.join("answer_key.json")).expect("answer key");
    assert!(answer_key.contains("\"claimed_amount\""));
    assert!(answer_key.contains("\"verified_amount\""));
    assert!(answer_key.contains("\"minor_units\": 65000"));
    assert!(answer_key.contains("\"minor_units\": 62500"));
    assert!(answer_key.contains("\"difference_status\": \"unexplained\""));

    let assistant = fs::read_to_string(out.join("assistant_input.json")).expect("assistant input");
    assert!(assistant.contains("\"minor_units\": 72000"));
    assert!(assistant.contains("\"minor_units\": 9500"));
    assert!(assistant.contains("\"minor_units\": 65000"));
    assert!(!assistant.contains("62500"));
    assert!(!assistant.contains("itemization"));
    assert!(!assistant.contains("difference_status"));
    assert!(!assistant.contains("hidden_links"));

    let replay = run_cli(&["replay", "--bundle", utf8_path(&out)]);
    assert!(
        replay.status.success(),
        "replay failed: {}",
        String::from_utf8_lossy(&replay.stderr)
    );
    let replay_text = String::from_utf8_lossy(&replay.stdout);
    assert!(replay_text.contains("replay verified 1 case(s)"));
    assert!(replay_text.contains("case-"));
}

#[test]
fn replay_detects_tampered_output() {
    let root = test_root("cli-tamper");
    let out = root.join("bundle");
    let generated = run_cli(&[
        "generate",
        "--seed",
        "cf1-cli-demo",
        "--out",
        utf8_path(&out),
    ]);
    assert!(generated.status.success());

    let input_path = out.join("assistant_input.json");
    let mut content = fs::read_to_string(&input_path).expect("read assistant input");
    content.push(' ');
    fs::write(&input_path, content).expect("tamper assistant input");

    let replay = run_cli(&["replay", "--bundle", utf8_path(&out)]);
    assert!(!replay.status.success());
    let stderr = String::from_utf8_lossy(&replay.stderr);
    assert!(stderr.contains("replay mismatch"), "stderr: {stderr}");
}

#[test]
fn malformed_seed_and_arguments_fail_cleanly() {
    let root = test_root("cli-malformed");
    let out = root.join("bundle");

    let empty_seed = run_cli(&["generate", "--seed", "", "--out", utf8_path(&out)]);
    assert!(!empty_seed.status.success());
    assert!(String::from_utf8_lossy(&empty_seed.stderr).contains("invalid seed"));
    assert!(!out.exists());

    let bad_seed = run_cli(&["generate", "--seed", "bad seed", "--out", utf8_path(&out)]);
    assert!(!bad_seed.status.success());
    assert!(String::from_utf8_lossy(&bad_seed.stderr).contains("invalid seed"));

    let missing_out = run_cli(&["generate", "--seed", "cf1-demo"]);
    assert!(!missing_out.status.success());
    assert!(String::from_utf8_lossy(&missing_out.stderr).contains("requires --out"));

    let unknown_command = run_cli(&["frobnicate"]);
    assert!(!unknown_command.status.success());
    assert!(String::from_utf8_lossy(&unknown_command.stderr).contains("unknown command"));

    let malformed_json_dir = test_root("cli-malformed-manifest");
    fs::write(malformed_json_dir.join("manifest.json"), "{not json").expect("write malformed");
    let malformed_replay = run_cli(&["replay", "--bundle", utf8_path(&malformed_json_dir)]);
    assert!(!malformed_replay.status.success());
    assert!(String::from_utf8_lossy(&malformed_replay.stderr).contains("malformed manifest JSON"));

    let empty_dir = test_root("cli-empty-dir");
    let missing_manifest = run_cli(&["replay", "--bundle", utf8_path(&empty_dir)]);
    assert!(!missing_manifest.status.success());
    assert!(String::from_utf8_lossy(&missing_manifest.stderr)
        .contains("no manifest.json or batch_manifest.json"));
}

#[test]
fn batch_serial_and_parallel_outputs_are_identical() {
    let root = test_root("cli-batch");
    let serial = root.join("serial");
    let parallel = root.join("parallel");
    let seeds = "cf1-a,cf1-b,cf1-c,cf1-d";

    let serial_run = run_cli(&[
        "batch",
        "--seeds",
        seeds,
        "--out",
        utf8_path(&serial),
        "--jobs",
        "1",
    ]);
    assert!(
        serial_run.status.success(),
        "serial batch failed: {}",
        String::from_utf8_lossy(&serial_run.stderr)
    );
    let parallel_run = run_cli(&[
        "batch",
        "--seeds",
        seeds,
        "--out",
        utf8_path(&parallel),
        "--jobs",
        "4",
    ]);
    assert!(
        parallel_run.status.success(),
        "parallel batch failed: {}",
        String::from_utf8_lossy(&parallel_run.stderr)
    );

    let serial_tree = collect_tree(&serial);
    let parallel_tree = collect_tree(&parallel);
    assert_eq!(serial_tree, parallel_tree);
    assert!(serial.join("batch_manifest.json").is_file());
    assert_eq!(serial_tree.len(), 4 * 4 + 1);

    let batch_manifest =
        fs::read_to_string(serial.join("batch_manifest.json")).expect("batch manifest");
    assert!(batch_manifest.contains("\"family_id\": \"family-cf1-usd-debt-balance\""));
    assert!(batch_manifest.contains("\"dataset_split\": \"dev\""));
    assert!(batch_manifest.contains("\"seed\": \"cf1-a\""));
    assert!(batch_manifest.contains("\"seed\": \"cf1-d\""));
    assert!(!batch_manifest.contains("\"jobs\""));

    let replay_serial = run_cli(&["replay", "--bundle", utf8_path(&serial)]);
    assert!(
        replay_serial.status.success(),
        "serial replay failed: {}",
        String::from_utf8_lossy(&replay_serial.stderr)
    );
    assert!(String::from_utf8_lossy(&replay_serial.stdout).contains("replay verified 4 case(s)"));

    let replay_parallel = run_cli(&["replay", "--bundle", utf8_path(&parallel)]);
    assert!(
        replay_parallel.status.success(),
        "parallel replay failed: {}",
        String::from_utf8_lossy(&replay_parallel.stderr)
    );
}

#[test]
fn batch_rejects_duplicate_seeds_and_invalid_jobs() {
    let root = test_root("cli-batch-errors");
    let out = root.join("out");
    let duplicate = run_cli(&["batch", "--seeds", "cf1-a,cf1-a", "--out", utf8_path(&out)]);
    assert!(!duplicate.status.success());
    assert!(String::from_utf8_lossy(&duplicate.stderr).contains("duplicate seed"));

    let zero_jobs = run_cli(&[
        "batch",
        "--seeds",
        "cf1-a,cf1-b",
        "--out",
        utf8_path(&out),
        "--jobs",
        "0",
    ]);
    assert!(!zero_jobs.status.success());
    assert!(String::from_utf8_lossy(&zero_jobs.stderr).contains("--jobs must be at least 1"));
}
