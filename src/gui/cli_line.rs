use crate::output::OutputMode;

const CLI_NAME: &str = "elden-watch";

/// The `elden-watch` command that prints what the GUI prints, as one PowerShell line.
/// `save_path` is given only when auto-detection would pick another file.
pub fn cli_command(
    output_mode: OutputMode,
    text_template: &str,
    save_path: Option<&str>,
) -> String {
    let command = match output_mode {
        OutputMode::Text => format!("{CLI_NAME} --format {}", powershell_literal(text_template)),
        OutputMode::Json => format!("{CLI_NAME} --output json"),
        OutputMode::PrettyJson => format!("{CLI_NAME} --output pretty-json"),
    };
    match save_path {
        Some(save_path) => format!("{command} {}", powershell_literal(save_path)),
        None => command,
    }
}

/// stdout is one line per change, so a pasted line break becomes a space.
pub fn single_line_template(input: &str) -> String {
    input.replace("\r\n", " ").replace(['\n', '\r'], " ")
}

// A single-quoted string expands nothing; the only escape is doubling a quote,
// and PowerShell counts the typographic single quotes as quotes too.
fn powershell_literal(text: &str) -> String {
    let mut quoted = String::with_capacity(text.len() + 2);
    quoted.push('\'');
    for character in text.chars() {
        if matches!(
            character,
            '\'' | '\u{2018}' | '\u{2019}' | '\u{201A}' | '\u{201B}'
        ) {
            quoted.push(character);
        }
        quoted.push(character);
    }
    quoted.push('\'');
    quoted
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_non_default_save_is_passed_as_the_path_argument() {
        assert_eq!(
            cli_command(OutputMode::Text, "{name}", Some(r"D:\Saves $1\ER0000.sl2")),
            r"elden-watch --format '{name}' 'D:\Saves $1\ER0000.sl2'"
        );
        assert_eq!(
            cli_command(OutputMode::Json, "{name}", Some(r"D:\Kii's\ER0000.sl2")),
            r"elden-watch --output json 'D:\Kii''s\ER0000.sl2'"
        );
    }

    #[test]
    fn smart_single_quotes_are_doubled_because_powershell_treats_them_as_quotes() {
        assert_eq!(
            cli_command(OutputMode::Text, "\u{2018}a\u{2019}\u{201A}\u{201B}", None),
            "elden-watch --format '\u{2018}\u{2018}a\u{2019}\u{2019}\u{201A}\u{201A}\u{201B}\u{201B}'"
        );
    }

    #[test]
    fn an_empty_template_keeps_its_empty_argument() {
        assert_eq!(
            cli_command(OutputMode::Text, "", None),
            "elden-watch --format ''"
        );
    }

    #[test]
    fn cli_line_quotes_for_powershell() {
        assert_eq!(
            cli_command(OutputMode::Text, "a \"b\" $c `d it's", None),
            "elden-watch --format 'a \"b\" $c `d it''s'"
        );
        assert_eq!(
            cli_command(OutputMode::Json, "{name}", None),
            "elden-watch --output json"
        );
        assert_eq!(
            cli_command(OutputMode::PrettyJson, "{name}", None),
            "elden-watch --output pretty-json"
        );
    }

    #[test]
    fn pasted_newlines_become_spaces() {
        assert_eq!(single_line_template("a\r\nb\nc\rd"), "a b c d");
    }
}
