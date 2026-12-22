//! Splits a file into indented lines of tokens.

use std::fmt;

use crate::{Error, Pos, fail};

#[derive(Clone, Debug, PartialEq)]
pub enum Token {
    Word(String),
    Number(f32),
    /// A number without a dot. Only programs have these.
    Int(i64),
    Text(String),
    Color([u8; 4]),
    Sign(&'static str),
}

impl fmt::Display for Token {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        match self {
            Token::Word(w) => write!(f, "`{w}`"),
            Token::Number(n) => write!(f, "`{n}`"),
            Token::Int(n) => write!(f, "`{n}`"),
            Token::Text(t) => write!(f, "`\"{t}\"`"),
            Token::Color(_) => write!(f, "a color"),
            Token::Sign(s) => write!(f, "`{s}`"),
        }
    }
}

pub struct Line {
    /// In levels of two spaces.
    pub indent: usize,
    pub tokens: Vec<(Pos, Token)>,
    /// Just past the last token.
    pub end: Pos,
    /// Whether it has a mistake that keeps it from being split up.
    pub broken: bool,
}

// Longer signs come first, so `<=` isn't read as `<`.
const SIGNS: [&str; 25] = [
    "==", "!=", "<=", ">=", "+=", "-=", "*=", "/=", "..", "+", "-", "*", "/", "%", "<", ">", "=", "(", ")", "[", "]",
    ",", ".", ":", "!",
];

/// The signs that only programs have.
const PROGRAM_SIGNS: [&str; 2] = ["->", "?"];
/// Digits in a number of a program. That many always fit in 64 bits, with room to work out an exact `f32`.
const MAX_DIGITS: usize = 18;

/// Gives all lines, and what is wrong with some of them. Those are `broken`, and end where the first mistake is.
pub fn lex(source: &str) -> (Vec<Line>, Vec<Error>) {
    let (mut lines, mut errors) = (vec![], Vec::<Error>::new());
    for (i, raw) in without_mark(source).lines().enumerate() {
        match line(i, raw, false) {
            Ok(line) => lines.extend(line),
            Err(e) => {
                let space: String = raw.chars().take_while(|c| c.is_whitespace()).collect();
                let tabs = space.matches('\t').count();
                let indent = tabs + (space.chars().count() - tabs).div_ceil(2);
                lines.push(Line { indent, tokens: vec![], end: e.pos, broken: true });
                // A file with the wrong indents has them everywhere, and once is enough to say so.
                if !e.message.contains(PER_LEVEL) || errors.iter().all(|other| other.message != e.message) {
                    errors.push(e);
                }
            }
        }
    }
    (lines, errors)
}
/// The same for a program, which also has whole numbers, `->`, `?` and `\n`, `\"` and `\\` in texts. It stops at the
/// first mistake.
/// `compiler/lex.noira` does the same work in Noira and must give the same tokens and mistakes.
pub fn lex_program(source: &str) -> Result<Vec<Line>, Error> {
    let lines = without_mark(source).lines().enumerate();
    lines.filter_map(|(i, raw)| line(i, raw, true).transpose()).collect()
}
fn without_mark(source: &str) -> &str {
    source.strip_prefix('\u{feff}').unwrap_or(source)
}
/// In both mistakes about indents.
const PER_LEVEL: &str = "two spaces per level";

/// Reads one line. `None` when there is nothing on it.
fn line(i: usize, raw: &str, program: bool) -> Result<Option<Line>, Error> {
    let chars: Vec<char> = if program {
        raw.trim_end_matches([' ', '\t', '\r']).chars().collect()
    } else {
        raw.trim_end().chars().collect()
    };
    let spaces = chars.iter().take_while(|c| **c == ' ').count();
    // `# ` starts a comment and `#4cb05a` is a color.
    let comment = |i: usize| chars[i] == '#' && matches!(chars.get(i + 1), None | Some(' '));
    if spaces == chars.len() || comment(spaces) {
        return Ok(None);
    }
    let pos = |at: usize| Pos { line: i + 1, col: at + 1 };
    if let Some(at) = chars.iter().position(|c| *c == '\t') {
        return fail(pos(at), "use spaces, not tabs. Indent with two spaces per level.");
    }
    if spaces % 2 != 0 {
        return fail(pos(spaces), format!("indent with two spaces per level; this line has {spaces}."));
    }
    let (mut at, mut tokens) = (spaces, vec![]);
    while at < chars.len() {
        let start = at;
        // Consumes characters while `ok` holds, and returns everything since `start`.
        let mut take = |ok: &dyn Fn(usize) -> bool| {
            while at < chars.len() && ok(at) {
                at += 1;
            }
            chars[start..at].iter().collect::<String>()
        };
        let token = match chars[start] {
            ' ' => {
                at += 1;
                continue;
            }
            '#' if comment(start) => break,
            c if c.is_ascii_alphabetic() || c == '_' => {
                Token::Word(take(&|i| chars[i].is_ascii_alphanumeric() || chars[i] == '_'))
            }
            c if c.is_ascii_digit() => {
                // A dot belongs to the number only before a digit, so `0..4` is a range.
                let digit = |i: usize| chars.get(i).is_some_and(|c| c.is_ascii_digit());
                let text = take(&|i| digit(i) || (chars[i] == '.' && digit(i + 1)));
                let digits = text.chars().filter(char::is_ascii_digit).count();
                if program && digits > MAX_DIGITS {
                    return fail(
                        pos(start),
                        format!("a number has at most {MAX_DIGITS} digits, and this has {digits}."),
                    );
                }
                match text.parse::<f32>() {
                    _ if program && !text.contains('.') => Token::Int(text.parse().expect("18 digits fit")),
                    Ok(n) if n.is_finite() => Token::Number(n),
                    _ => return fail(pos(start), format!("`{text}` is not a number Noira can hold.")),
                }
            }
            '"' if program => {
                at += 1;
                let mut text = String::new();
                loop {
                    match chars.get(at) {
                        None => return fail(pos(start), "this text has no closing `\"` on its line."),
                        Some('"') => break,
                        Some('\\') => {
                            text.push(match chars.get(at + 1) {
                                Some('n') => '\n',
                                Some(c @ ('"' | '\\')) => *c,
                                _ => {
                                    let message = "after `\\` in a text comes `n` for a new line, `\"` or `\\`.";
                                    return fail(pos(at), message);
                                }
                            });
                            at += 2;
                        }
                        Some(c) => {
                            text.push(*c);
                            at += 1;
                        }
                    }
                }
                at += 1;
                Token::Text(text)
            }
            '"' => {
                let text = take(&|i| i == start || chars[i] != '"');
                if at == chars.len() {
                    return fail(pos(start), "this text has no closing `\"` on its line.");
                }
                at += 1;
                Token::Text(text[1..].to_string())
            }
            '#' => match color(&take(&|i| i == start || chars[i].is_ascii_alphanumeric())) {
                Some(c) => Token::Color(c),
                None => {
                    return fail(
                        pos(start),
                        "put a space after `#` to write a comment. A color has 6 or 8 digits, such as `#ff8800`.",
                    );
                }
            },
            c => {
                let rest: String = chars[start..].iter().take(2).collect();
                let more = if program { &PROGRAM_SIGNS[..] } else { &[] };
                let Some(sign) = more.iter().chain(&SIGNS).find(|s| rest.starts_with(**s)) else {
                    return fail(pos(start), format!("Noira doesn't use `{c}`."));
                };
                at += sign.len();
                Token::Sign(sign)
            }
        };
        tokens.push((pos(start), token));
    }
    Ok(Some(Line { indent: spaces / 2, tokens, end: pos(chars.len()), broken: false }))
}

/// Reads `#rrggbb` or `#rrggbbaa`.
pub fn color(text: &str) -> Option<[u8; 4]> {
    let hex = &text[1..];
    let value = u32::from_str_radix(hex, 16).ok()?;
    match hex.len() {
        6 => Some((value << 8 | 0xff).to_be_bytes()),
        8 => Some(value.to_be_bytes()),
        _ => None,
    }
}
