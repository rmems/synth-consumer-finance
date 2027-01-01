use std::fmt;
use std::path::PathBuf;

pub const USAGE: &str = "synth-consumer-finance - offline fictional consumer-finance case generator

USAGE:
  synth-consumer-finance generate --seed <seed> --out <directory>
  synth-consumer-finance batch --seeds <seed1,seed2,...> --out <directory> [--jobs <n>]
  synth-consumer-finance replay --bundle <directory>
  synth-consumer-finance --version
  synth-consumer-finance --help

COMMANDS:
  generate   Generate one fictional USD debt case bundle (case, assistant input, answer key, manifest)
  batch      Generate several cases deterministically, serially or in parallel, with a batch manifest
  replay     Regenerate and verify every file in a bundle directory byte-for-byte offline

SEED:
  Seed must be 1-64 characters from [A-Za-z0-9._:-].
";

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Command {
    Help,
    Version,
    Generate {
        seed: String,
        out: PathBuf,
    },
    Batch {
        seeds: Vec<String>,
        out: PathBuf,
        jobs: usize,
    },
    Replay {
        bundle: PathBuf,
    },
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CliError {
    message: String,
}

impl CliError {
    fn new(message: impl Into<String>) -> Self {
        CliError {
            message: message.into(),
        }
    }
}

impl fmt::Display for CliError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.message)
    }
}

impl std::error::Error for CliError {}

pub fn parse_args<I, S>(args: I) -> Result<Command, CliError>
where
    I: IntoIterator<Item = S>,
    S: AsRef<str>,
{
    let args: Vec<String> = args
        .into_iter()
        .map(|arg| arg.as_ref().to_string())
        .collect();
    let Some(first) = args.first() else {
        return Err(CliError::new("missing command (try --help)"));
    };
    match first.as_str() {
        "help" | "--help" | "-h" => {
            if args.len() > 1 {
                return Err(CliError::new("help does not take arguments"));
            }
            Ok(Command::Help)
        }
        "version" | "--version" | "-V" => {
            if args.len() > 1 {
                return Err(CliError::new("version does not take arguments"));
            }
            Ok(Command::Version)
        }
        "generate" => parse_generate(&args[1..]),
        "batch" => parse_batch(&args[1..]),
        "replay" => parse_replay(&args[1..]),
        other => Err(CliError::new(format!("unknown command: {other}"))),
    }
}

fn take_value(args: &[String], index: &mut usize, flag: &str) -> Result<String, CliError> {
    *index += 1;
    args.get(*index)
        .cloned()
        .ok_or_else(|| CliError::new(format!("missing value for {flag}")))
}

fn parse_generate(args: &[String]) -> Result<Command, CliError> {
    let mut seed: Option<String> = None;
    let mut out: Option<PathBuf> = None;
    let mut index = 0;
    while index < args.len() {
        match args[index].as_str() {
            "--seed" => {
                if seed.is_some() {
                    return Err(CliError::new("duplicate --seed"));
                }
                seed = Some(take_value(args, &mut index, "--seed")?);
            }
            "--out" => {
                if out.is_some() {
                    return Err(CliError::new("duplicate --out"));
                }
                out = Some(PathBuf::from(take_value(args, &mut index, "--out")?));
            }
            other => {
                return Err(CliError::new(format!(
                    "unknown argument for generate: {other}"
                )));
            }
        }
        index += 1;
    }
    let seed = seed.ok_or_else(|| CliError::new("generate requires --seed <seed>"))?;
    let out = out.ok_or_else(|| CliError::new("generate requires --out <directory>"))?;
    Ok(Command::Generate { seed, out })
}

fn parse_batch(args: &[String]) -> Result<Command, CliError> {
    let mut seeds_raw: Option<String> = None;
    let mut out: Option<PathBuf> = None;
    let mut jobs: Option<usize> = None;
    let mut index = 0;
    while index < args.len() {
        match args[index].as_str() {
            "--seeds" => {
                if seeds_raw.is_some() {
                    return Err(CliError::new("duplicate --seeds"));
                }
                seeds_raw = Some(take_value(args, &mut index, "--seeds")?);
            }
            "--out" => {
                if out.is_some() {
                    return Err(CliError::new("duplicate --out"));
                }
                out = Some(PathBuf::from(take_value(args, &mut index, "--out")?));
            }
            "--jobs" => {
                if jobs.is_some() {
                    return Err(CliError::new("duplicate --jobs"));
                }
                let raw = take_value(args, &mut index, "--jobs")?;
                let parsed = raw
                    .parse::<usize>()
                    .map_err(|_| CliError::new(format!("invalid --jobs value: {raw}")))?;
                if parsed == 0 {
                    return Err(CliError::new("--jobs must be at least 1"));
                }
                jobs = Some(parsed);
            }
            other => {
                return Err(CliError::new(format!(
                    "unknown argument for batch: {other}"
                )));
            }
        }
        index += 1;
    }
    let seeds_raw =
        seeds_raw.ok_or_else(|| CliError::new("batch requires --seeds <seed1,seed2,...>"))?;
    let seeds: Vec<String> = seeds_raw.split(',').map(|part| part.to_string()).collect();
    if seeds.iter().any(|seed| seed.is_empty()) {
        return Err(CliError::new("--seeds contains an empty seed"));
    }
    let out = out.ok_or_else(|| CliError::new("batch requires --out <directory>"))?;
    Ok(Command::Batch {
        seeds,
        out,
        jobs: jobs.unwrap_or(1),
    })
}

fn parse_replay(args: &[String]) -> Result<Command, CliError> {
    let mut bundle: Option<PathBuf> = None;
    let mut index = 0;
    while index < args.len() {
        match args[index].as_str() {
            "--bundle" => {
                if bundle.is_some() {
                    return Err(CliError::new("duplicate --bundle"));
                }
                bundle = Some(PathBuf::from(take_value(args, &mut index, "--bundle")?));
            }
            other => {
                return Err(CliError::new(format!(
                    "unknown argument for replay: {other}"
                )));
            }
        }
        index += 1;
    }
    let bundle = bundle.ok_or_else(|| CliError::new("replay requires --bundle <directory>"))?;
    Ok(Command::Replay { bundle })
}

#[cfg(test)]
mod tests {
    use super::{parse_args, Command};
    use std::path::PathBuf;

    #[test]
    fn parses_help_and_version() {
        assert_eq!(parse_args(["--help"]), Ok(Command::Help));
        assert_eq!(parse_args(["help"]), Ok(Command::Help));
        assert_eq!(parse_args(["--version"]), Ok(Command::Version));
        assert_eq!(parse_args(["version"]), Ok(Command::Version));
        assert!(parse_args(["--help", "extra"]).is_err());
    }

    #[test]
    fn parses_generate() {
        assert_eq!(
            parse_args(["generate", "--seed", "cf1-demo", "--out", "out/demo"]),
            Ok(Command::Generate {
                seed: "cf1-demo".to_string(),
                out: PathBuf::from("out/demo"),
            })
        );
    }

    #[test]
    fn parses_batch_with_default_and_explicit_jobs() {
        assert_eq!(
            parse_args(["batch", "--seeds", "a,b", "--out", "out/batch"]),
            Ok(Command::Batch {
                seeds: vec!["a".to_string(), "b".to_string()],
                out: PathBuf::from("out/batch"),
                jobs: 1,
            })
        );
        assert_eq!(
            parse_args([
                "batch",
                "--seeds",
                "a,b",
                "--out",
                "out/batch",
                "--jobs",
                "4"
            ]),
            Ok(Command::Batch {
                seeds: vec!["a".to_string(), "b".to_string()],
                out: PathBuf::from("out/batch"),
                jobs: 4,
            })
        );
    }

    #[test]
    fn parses_replay() {
        assert_eq!(
            parse_args(["replay", "--bundle", "out/demo"]),
            Ok(Command::Replay {
                bundle: PathBuf::from("out/demo"),
            })
        );
    }

    #[test]
    fn rejects_bad_invocations() {
        let cases: &[&[&str]] = &[
            &[],
            &["unknown"],
            &["generate"],
            &["generate", "--seed"],
            &["generate", "--seed", "a"],
            &["generate", "--out", "dir"],
            &["generate", "--seed", "a", "--out", "dir", "--extra"],
            &["generate", "--seed", "a", "--seed", "b", "--out", "dir"],
            &["batch", "--seeds", "a,,b", "--out", "dir"],
            &["batch", "--seeds", "a,b", "--out", "dir", "--jobs", "0"],
            &["batch", "--seeds", "a,b", "--out", "dir", "--jobs", "x"],
            &["batch", "--out", "dir"],
            &["replay"],
            &["replay", "--bundle", "dir", "--extra"],
        ];
        for args in cases {
            assert!(
                parse_args(args.iter().copied()).is_err(),
                "expected error for {args:?}"
            );
        }
    }
}
