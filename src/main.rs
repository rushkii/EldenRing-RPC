mod active_slot;
mod app;
mod cli;
mod config;
mod output;
mod save;
mod snapshot;
mod temp_copy;
mod watcher;

use std::{env, error::Error, io, process};

use output::text::DEFAULT_TEXT_TEMPLATE;

const USAGE_ERROR_EXIT_CODE: i32 = 2;

fn main() -> Result<(), Box<dyn Error>> {
    let cli_options = cli::parse_args(env::args()).unwrap_or_else(|message| {
        eprintln!("error: {message}");
        process::exit(USAGE_ERROR_EXIT_CODE);
    });
    let save_path = match cli_options.save_path {
        Some(save_path) => save_path,
        None => config::default_save_path()?,
    };
    let text_template = cli_options
        .text_template
        .unwrap_or_else(|| DEFAULT_TEXT_TEMPLATE.to_string());
    let mut handler =
        app::SaveChangeHandler::new(cli_options.output_mode, text_template, env::temp_dir());

    watcher::watch_file(&save_path, |save_bytes| {
        handler.handle(save_bytes, &mut io::stdout().lock())
    })
}
