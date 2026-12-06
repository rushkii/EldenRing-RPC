mod active_slot;
mod app;
mod cli;
mod config;
mod output;
mod save;
mod save_locator;
mod snapshot;
mod temp_copy;
#[cfg(test)]
mod test_scratch;
mod watcher;

use std::{env, error::Error, io, path::Path, process};

use app::HandleOutcome;
use cli::CliCommand;
use output::text::DEFAULT_TEXT_TEMPLATE;

const USAGE_ERROR_EXIT_CODE: i32 = 2;

fn main() -> Result<(), Box<dyn Error>> {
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
            let located = save_locator::default_save_path()?;
            if located.profile_count > 1 {
                eprintln!(
                    "warning: {} Steam profiles have a save; using the most recently written one (pass a path to choose another)",
                    located.profile_count
                );
            }
            located.path
        }
    };
    let temp_root = env::temp_dir();
    let save_folder = match save_path.parent() {
        Some(parent) if !parent.as_os_str().is_empty() => parent,
        _ => Path::new("."),
    };
    let copy_dir = temp_copy::temp_copy_dir(&temp_root);
    if temp_copy::is_inside(&copy_dir, save_folder) {
        eprintln!(
            "error: the temp copy folder {} is inside the save folder {}; refusing to write there",
            copy_dir.display(),
            save_folder.display()
        );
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
    })
}
