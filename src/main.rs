use std::{env, error::Error, io, process};

use elden_watch::{
    app::{self, HandleOutcome},
    cli::{self, CliCommand},
    output::text::DEFAULT_TEXT_TEMPLATE,
    save_locator, temp_copy, watcher,
};

const USAGE_ERROR_EXIT_CODE: i32 = 2;
const SAVE_NOT_FOUND_EXIT_CODE: i32 = 1;

fn main() -> Result<(), Box<dyn Error + Send + Sync>> {
    let cli_options = match cli::parse_args(env::args()) {
        Ok(CliCommand::Run(cli_options)) => cli_options,
        Ok(CliCommand::Help) => {
            print!("{}", cli::USAGE);
            return Ok(());
        }
        Err(message) => {
            eprintln!("error: {message}");
            process::exit(USAGE_ERROR_EXIT_CODE);
        }
    };
    let save_path = match cli_options.save_path {
        Some(save_path) => save_path,
        None => {
            let detected = save_locator::detect_saves().unwrap_or_else(|locate_error| {
                eprintln!("error: {locate_error}");
                process::exit(SAVE_NOT_FOUND_EXIT_CODE);
            });
            let profile_count = detected.profiles().len();
            if profile_count > 1 {
                eprintln!(
                    "warning: {profile_count} Steam profiles have a save; using the most recently active one (pass a path to choose another)"
                );
            }
            detected.most_active().save_path.clone()
        }
    };
    let temp_root = env::temp_dir();
    if let Err(message) = temp_copy::check_watchable(&save_path, &temp_root) {
        eprintln!("error: {message}");
        process::exit(USAGE_ERROR_EXIT_CODE);
    }
    let text_template = cli_options
        .text_template
        .unwrap_or_else(|| DEFAULT_TEXT_TEMPLATE.to_string());
    let mut handler =
        app::SaveChangeHandler::new(cli_options.output_mode, text_template, temp_root);

    watcher::watch_file(&save_path, |save_bytes| {
        if handler.handle(save_bytes, &mut io::stdout().lock()) == HandleOutcome::StdoutClosed {
            eprintln!("stdout was closed; exiting");
            process::exit(0);
        }
    })?;
    Ok(())
}
