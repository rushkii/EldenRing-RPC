use std::fmt;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ParseError {
    pub block: &'static str,
    pub offset: usize,
    pub kind: ParseErrorKind,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ParseErrorKind {
    UnexpectedEnd { needed: usize },
    BadMagic,
    WrongFileSize { actual: usize },
    LayoutMismatch(String),
}

impl fmt::Display for ParseError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            formatter,
            "{} at offset {:#x}: {}",
            self.block, self.offset, self.kind
        )
    }
}

impl fmt::Display for ParseErrorKind {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::UnexpectedEnd { needed } => {
                write!(formatter, "unexpected end of data, needed {needed} bytes")
            }
            Self::BadMagic => write!(formatter, "bad magic"),
            Self::WrongFileSize { actual } => write!(formatter, "wrong file size {actual}"),
            Self::LayoutMismatch(reason) => write!(formatter, "layout mismatch: {reason}"),
        }
    }
}

impl std::error::Error for ParseError {}
