//! Reads the parts of a `.scene` file that a game's rules need: its entities and their components.

use crate::ast::Default;
use crate::rules::Value;
use crate::{Error, Pos, fail};

/// An entity in a scene.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SceneEntity {
    pub id: String,
    pub line: usize,
    pub components: Vec<SceneComponent>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SceneComponent {
    pub name: String,
    pub line: usize,
    /// Field names and their values, as written.
    pub fields: Vec<(String, String)>,
}

/// The entities in a `.scene` file. Lines above the first one, such as `view 320 180`, are left to NoirEngine.
pub fn read_scene(scene: &str) -> Result<Vec<SceneEntity>, Error> {
    let mut entities: Vec<SceneEntity> = vec![];
    for (i, line) in scene.lines().enumerate() {
        let (line, number) = (line.trim(), i + 1);
        let pos = Pos { line: number, col: 1 };
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        if let Some(id) = line.strip_prefix('[') {
            let Some(id) = id.strip_suffix(']') else {
                return fail(pos, format!("`{line}` needs a closing `]`."));
            };
            if let Some(other) = entities.iter().find(|e| e.id == id) {
                return fail(pos, format!("the id `{id}` is already used on line {}.", other.line));
            }
            entities.push(SceneEntity { id: id.to_string(), line: number, components: vec![] });
            continue;
        }
        let Some(entity) = entities.last_mut() else { continue };
        if line.starts_with("include ") {
            // shortcut: parts from other files are not read; read them when a Noira game uses one.
            entity.components.push(SceneComponent { name: "include".into(), line: number, fields: vec![] });
            continue;
        }
        let mut words = words(line).or_else(|message| fail(pos, message))?.into_iter();
        let name = words.next().unwrap_or_default();
        if let Some(other) = entity.components.iter().find(|c| c.name == name) {
            return fail(pos, format!("`{}` already has a `{name}` on line {}.", entity.id, other.line));
        }
        let mut fields: Vec<(String, String)> = vec![];
        for word in words {
            let Some((field, value)) = word.split_once('=') else {
                return fail(pos, format!("expected `field=value`, not `{word}`."));
            };
            if fields.iter().any(|(f, _)| f == field) {
                return fail(pos, format!("`{field}` is already set on this line."));
            }
            fields.push((field.to_string(), value.to_string()));
        }
        entity.components.push(SceneComponent { name, line: number, fields });
    }
    for e in &mut entities {
        // The engine gives a velocity to whatever it steers.
        let has = |name| e.components.iter().find(|c| c.name == name);
        if let (Some(steered), None) = (has("Move"), has("Velocity")) {
            let line = steered.line;
            e.components.push(SceneComponent { name: "Velocity".into(), line, fields: vec![] });
        }
    }
    Ok(entities)
}

/// Splits a line at spaces. Quotes keep the spaces inside them, and `\` in quotes keeps the next character.
fn words(line: &str) -> Result<Vec<String>, String> {
    let (mut words, mut word, mut quoted, mut any) = (vec![], String::new(), false, false);
    let mut chars = line.chars();
    while let Some(c) = chars.next() {
        match c {
            '"' => (quoted, any) = (!quoted, true),
            '\\' if quoted => match chars.next() {
                Some('n') => word.push('\n'),
                Some('r') => word.push('\r'),
                Some(c) => word.push(c),
                None => return Err("a line can't end with `\\`.".into()),
            },
            c if c.is_whitespace() && !quoted => {
                if any || !word.is_empty() {
                    words.push(std::mem::take(&mut word));
                }
                any = false;
            }
            c => word.push(c),
        }
    }
    if quoted {
        return Err("a `\"` is never closed on this line.".into());
    }
    if any || !word.is_empty() {
        words.push(word);
    }
    Ok(words)
}

/// Reads a scene value for a field that starts out as `default`.
/// `target` gives the entity with an id, if it has the component the field asks for.
pub fn read_value(text: &str, default: &Default, target: impl Fn(&str, &str) -> Option<u64>) -> Result<Value, String> {
    let number = || text.parse::<f32>().ok().filter(|n| n.is_finite());
    let (value, expected) = match default {
        Default::Number(_) => (number().map(Value::Number), "a number".to_string()),
        Default::Whole(_) => (
            number().filter(|n| crate::shared::is_whole_field(*n)).map(Value::Number),
            "a whole number from 0 to 16777216".to_string(),
        ),
        Default::Bool(_) => (text.parse().ok().map(Value::Bool), "true or false".to_string()),
        Default::Text(_) => (Some(Value::Text(text.into())), String::new()),
        Default::Color(_) => (
            text.starts_with('#').then(|| crate::lex::color(text)).flatten().map(Value::Color),
            "a color such as `#ff8800`".to_string(),
        ),
        Default::Target(component) => {
            (target(text, component).map(Value::Thing), format!("the id of an entity with `{component}`"))
        }
    };
    value.ok_or_else(|| format!("expected {expected}, not `{text}`."))
}
