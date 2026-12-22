//! The parts of NoirEngine that Noira knows: some of its components, and their short field names.

use crate::ast::Component;

/// NoirEngine's own components, with the fields and defaults they have there.
// shortcut: only what the examples need, add the rest when Noira runs inside the engine.
const COMPONENTS: &str = r#"noira 1
component Position x=0 y=0
component Velocity x=0 y=0
component Sprite w=0 h=0 color=#ffffff
component Text text="" size=1 color=#ffffff font=""
component Counter value=0 label="" end_at=-1 end_text=""
component Again action="fire" text="PLAY AGAIN?" wait:whole=45 ticks:whole=0
component Move left="left" right="right" up="up" down="down" speed=100
component Clamp min_x=-340282350000000000000000000000000000000 max_x=340282350000000000000000000000000000000 min_y=-340282350000000000000000000000000000000 max_y=340282350000000000000000000000000000000
"#;

// Where each one sits in the list above, and so in every program's list.
pub const POSITION: usize = 0;
pub const VELOCITY: usize = 1;
pub const SPRITE: usize = 2;
pub const TEXT: usize = 3;
pub const COUNTER: usize = 4;
pub const AGAIN: usize = 5;
pub const MOVE: usize = 6;
pub const CLAMP: usize = 7;
/// How many there are. A program's own components come after them.
pub const COUNT: usize = 8;

/// Short names for engine fields: `thing.vx` is `thing.Velocity.x`.
pub const SHORT: [(&str, &str, &str); 6] = [
    ("x", "Position", "x"),
    ("y", "Position", "y"),
    ("vx", "Velocity", "x"),
    ("vy", "Velocity", "y"),
    ("w", "Sprite", "w"),
    ("h", "Sprite", "h"),
];

pub fn components() -> Vec<Component> {
    let lines = crate::lex::lex(COMPONENTS).expect("valid source");
    crate::parse::parse(&lines).expect("valid source").components
}
