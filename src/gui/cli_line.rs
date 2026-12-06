use crate::output::OutputMode;

const CLI_NAME: &str = "safe-watch";

/// The `safe-watch` command that prints what the GUI prints, as one PowerShell line.
/// `save_path` is given only when auto-detection would pick another file.
pub fn cli_command(
    output_mode: OutputMode,
    text_template: &str,
    save_path: Option<&str>,
) -> String {
    let command = match output_mode {
        OutputMode::Text => format!(
            "{CLI_NAME} --format \"{}\"",
            escape_for_powershell_double_quotes(text_template)
        ),
        OutputMode::Json => format!("{CLI_NAME} --output json"),
        OutputMode::PrettyJson => format!("{CLI_NAME} --output pretty-json"),
    };
    match save_path {
        Some(save_path) => format!(
            "{command} \"{}\"",
            escape_for_powershell_double_quotes(save_path)
        ),
        None => command,
    }
}

/// stdout is one line per change, so a pasted line break becomes a space.
pub fn single_line_template(input: &str) -> String {
    input.replace("\r\n", " ").replace(['\n', '\r'], " ")
}

// Inside PowerShell double quotes, backtick escapes, `"` ends the string and
// `$` expands variables; the backtick itself must be escaped first.
fn escape_for_powershell_double_quotes(text: &str) -> String {
    let mut escaped = String::with_capacity(text.len());
    for character in text.chars() {
        if matches!(character, '`' | '"' | '$') {
            escaped.push('`');
        }
        escaped.push(character);
    }
    escaped
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_non_default_save_is_passed_as_the_path_argument() {
        assert_eq!(
            cli_command(OutputMode::Text, "{name}", Some(r"D:\Saves $1\ER0000.sl2")),
            r#"safe-watch --format "{name}" "D:\Saves `$1\ER0000.sl2""#
        );
        assert_eq!(
            cli_command(OutputMode::Json, "{name}", Some(r"D:\ER0000.sl2")),
            r#"safe-watch --output json "D:\ER0000.sl2""#
        );
    }

    #[test]
    fn cli_line_escapes_powershell() {
        assert_eq!(
            cli_command(OutputMode::Text, "a \"b\" $c `d", None),
            "safe-watch --format \"a `\"b`\" `$c ``d\""
        );
        assert_eq!(
            cli_command(OutputMode::Json, "{name}", None),
            "safe-watch --output json"
        );
        assert_eq!(
            cli_command(OutputMode::PrettyJson, "{name}", None),
            "safe-watch --output pretty-json"
        );
    }

    #[test]
    fn pasted_newlines_become_spaces() {
        assert_eq!(single_line_template("a\r\nb\nc\rd"), "a b c d");
    }
}
