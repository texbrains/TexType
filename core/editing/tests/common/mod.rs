//! What the replays of recorded sessions share: a recorded key as the editor takes it.
// each replay uses its own part of this module
#![allow(dead_code)]

use editing::editor::{Key, Modifiers};
use editing::model::Mode;

/// A recorded key: a named key ("Backspace", "Shift+ArrowLeft", "Ctrl+z") or one character typed.
pub fn key_of(name: &str) -> (Key, Modifiers) {
    let mut m = Modifiers::default();
    let mut rest = name;
    if name.len() > 1 {
        while let Some((modifier, tail)) = rest
            .split_once('+')
            .filter(|(a, _)| matches!(*a, "Shift" | "Ctrl" | "Alt"))
        {
            match modifier {
                "Shift" => m.shift = true,
                "Ctrl" => m.ctrl = true,
                _ => m.alt = true,
            }
            rest = tail;
        }
    }
    let key = match rest {
        "Backspace" => Key::Backspace,
        "Delete" => Key::Delete,
        "Tab" => Key::Tab,
        "Enter" => Key::Enter,
        "Escape" => Key::Escape,
        "ArrowLeft" => Key::Left,
        "ArrowRight" => Key::Right,
        "ArrowUp" => Key::Up,
        "ArrowDown" => Key::Down,
        "Home" => Key::Home,
        "End" => Key::End,
        c => {
            let ch = c.chars().next().expect("a character");
            if ch.is_uppercase() {
                m.shift = true;
            }
            Key::Char(ch)
        }
    };
    (key, m)
}

/// The input mode as recorded.
pub fn mode_name(mode: Mode) -> &'static str {
    match mode {
        Mode::Math => "math",
        Mode::Text => "text",
        Mode::Latex => "latex",
    }
}
