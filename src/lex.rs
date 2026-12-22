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

pub fn lex(source: &str) -> Result<Vec<Line>, Error> {
    split(source, false)
}
/// The same for a program, which also has whole numbers, `->`, `?` and `\n`, `\"` and `\\` in texts.
/// `compiler/lex.noira` does the same work in Noira and must give the same tokens and mistakes.
pub fn lex_program(source: &str) -> Result<Vec<Line>, Error> {
    split(source, true)
}
fn split(source: &str, program: bool) -> Result<Vec<Line>, Error> {
    let source = source.strip_prefix('\u{feff}').unwrap_or(source);
    let mut lines = vec![];
    for (i, raw) in source.lines().enumerate() {
        let chars: Vec<char> = if program {
            raw.trim_end_matches([' ', '\t', '\r']).chars().collect()
        } else {
            raw.trim_end().chars().collect()
        };
        let spaces = chars.iter().take_while(|c| **c == ' ').count();
        // `# ` starts a comment and `#4cb05a` is a color.
        let comment = |i: usize| chars[i] == '#' && matches!(chars.get(i + 1), None | Some(' '));
        if spaces == chars.len() || comment(spaces) {
            continue;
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
        lines.push(Line { indent: spaces / 2, tokens, end: pos(chars.len()) });
    }
    Ok(lines)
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
