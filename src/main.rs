use std::process::ExitCode;

use synth_consumer_finance::bundle::{generate, generate_batch, replay, write_batch, write_bundle};
use synth_consumer_finance::cli::{parse_args, Command, USAGE};
use synth_consumer_finance::model::GENERATOR_VERSION;

fn main() -> ExitCode {
    match run() {
        Ok(()) => ExitCode::SUCCESS,
        Err(message) => {
            eprintln!("error: {message}");
            ExitCode::from(1)
        }
    }
}

fn run() -> Result<(), String> {
    let command = parse_args(std::env::args().skip(1)).map_err(|error| error.to_string())?;
    match command {
        Command::Help => {
            print!("{USAGE}");
            Ok(())
        }
        Command::Version => {
            println!("synth-consumer-finance {GENERATOR_VERSION}");
            Ok(())
        }
        Command::Generate { seed, out } => {
            let bundle = generate(&seed).map_err(|error| error.to_string())?;
            write_bundle(&bundle, &out).map_err(|error| error.to_string())?;
            println!(
                "generated {} output_bundle_hash={} in {}",
                bundle.case.id,
                bundle.manifest.output_bundle_hash,
                out.display()
            );
            Ok(())
        }
        Command::Batch { seeds, out, jobs } => {
            let bundles = generate_batch(&seeds, jobs).map_err(|error| error.to_string())?;
            write_batch(&bundles, &out).map_err(|error| error.to_string())?;
            println!("generated {} cases in {}", bundles.len(), out.display());
            Ok(())
        }
        Command::Replay { bundle } => {
            let case_ids = replay(&bundle).map_err(|error| error.to_string())?;
            println!(
                "replay verified {} case(s): {}",
                case_ids.len(),
                case_ids.join(", ")
            );
            Ok(())
        }
    }
}
