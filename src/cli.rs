use std::path::PathBuf;

use crate::output::OutputMode;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CliOptions {
    pub save_path: Option<PathBuf>,
    pub output_mode: OutputMode,
    pub text_template: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CliCommand {
    Run(CliOptions),
    Help,
}

pub const USAGE: &str = "Usage: elden-watch [--output text|json|pretty-json] [--format \"<template>\"] [<save path>]

Watches an Elden Ring ER0000.sl2 save (read-only) and prints one entry per change.

Arguments:
  <save path>                        Optional path to an .sl2 file (default: the configured profile save)
  --output text|json|pretty-json     Output mode (default: text)
  --format \"<template>\"              Text-mode template, e.g. \"{name} Lv {level}\"
  -h, --help                         Print this help and exit
";

/// `args` includes the program name as its first item.
pub fn parse_args(args: impl Iterator<Item = String>) -> Result<CliCommand, String> {
    let mut options = CliOptions {
        save_path: None,
        output_mode: OutputMode::Text,
        text_template: None,
    };
    let mut args = args.skip(1);

    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--output" => {
                let value = args
                    .next()
                    .ok_or("--output requires a value (text, json or pretty-json)")?;
                options.output_mode = match value.as_str() {
                    "text" => OutputMode::Text,
                    "json" => OutputMode::Json,
                    "pretty-json" => OutputMode::PrettyJson,
                    other => {
                        return Err(format!(
                            "unknown output mode '{other}' (use text, json or pretty-json)"
                        ))
                    }
                };
            }
            "--help" | "-h" => return Ok(CliCommand::Help),
            "--format" => {
                let template = args.next().ok_or("--format requires a template value")?;
                options.text_template = Some(template);
            }
            flag if flag.starts_with("--") => return Err(format!("unknown flag '{flag}'")),
            _ if options.save_path.is_none() => options.save_path = Some(PathBuf::from(arg)),
            _ => return Err(format!("unexpected extra argument '{arg}'")),
        }
    }

    Ok(CliCommand::Run(options))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parse_command(arguments: &[&str]) -> Result<CliCommand, String> {
        parse_args(arguments.iter().map(|argument| argument.to_string()))
    }

    fn parse(arguments: &[&str]) -> Result<CliOptions, String> {
        match parse_command(arguments)? {
            CliCommand::Run(options) => Ok(options),
            CliCommand::Help => Err("unexpected help command".to_string()),
        }
    }

    #[test]
    fn defaults() {
        let options = parse(&["elden-watch"]).unwrap();
        assert_eq!(options.output_mode, OutputMode::Text);
        assert_eq!(options.save_path, None);
        assert_eq!(options.text_template, None);
    }

    #[test]
    fn json_output_with_path() {
        let options = parse(&["elden-watch", "--output", "json", "C:/x.sl2"]).unwrap();
        assert_eq!(options.output_mode, OutputMode::Json);
        assert_eq!(options.save_path, Some(PathBuf::from("C:/x.sl2")));
    }

    #[test]
    fn pretty_json_output() {
        let options = parse(&["elden-watch", "--output", "pretty-json"]).unwrap();
        assert_eq!(options.output_mode, OutputMode::PrettyJson);
    }

    #[test]
    fn format_template() {
        let options = parse(&["elden-watch", "--format", "{name}"]).unwrap();
        assert_eq!(options.text_template.as_deref(), Some("{name}"));
    }

    #[test]
    fn invalid_output_mode_is_error() {
        let message = parse(&["elden-watch", "--output", "xml"]).unwrap_err();
        assert!(message.contains("pretty-json"));
    }

    #[test]
    fn missing_flag_values_are_errors() {
        assert!(parse(&["elden-watch", "--output"]).is_err());
        assert!(parse(&["elden-watch", "--format"]).is_err());
    }

    #[test]
    fn unknown_flag_is_error() {
        assert!(parse(&["elden-watch", "--bogus"]).is_err());
    }

    #[test]
    fn help_flags() {
        assert_eq!(
            parse_command(&["elden-watch", "--help"]),
            Ok(CliCommand::Help)
        );
        assert_eq!(parse_command(&["elden-watch", "-h"]), Ok(CliCommand::Help));
        assert_eq!(
            parse_command(&["elden-watch", "--output", "json", "-h"]),
            Ok(CliCommand::Help)
        );
    }

    #[test]
    fn usage_lists_every_argument() {
        for argument in [
            "<save path>",
            "--output text|json|pretty-json",
            "--format",
            "--help",
        ] {
            assert!(USAGE.contains(argument), "usage is missing {argument}");
        }
    }
}
