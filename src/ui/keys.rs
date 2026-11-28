//! Default key → column mappings.

use crossterm::event::KeyCode;

pub fn default_keys_for(key_count: u8) -> Vec<KeyCode> {
    match key_count {
        // User binding: 4K = w d k p
        4 => vec![
            KeyCode::Char('w'),
            KeyCode::Char('d'),
            KeyCode::Char('k'),
            KeyCode::Char('p'),
        ],
        5 => vec![
            KeyCode::Char('w'),
            KeyCode::Char('d'),
            KeyCode::Char(' '),
            KeyCode::Char('k'),
            KeyCode::Char('p'),
        ],
        6 => vec![
            KeyCode::Char('s'),
            KeyCode::Char('w'),
            KeyCode::Char('d'),
            KeyCode::Char('k'),
            KeyCode::Char('p'),
            KeyCode::Char(';'),
        ],
        7 => vec![
            KeyCode::Char('s'),
            KeyCode::Char('w'),
            KeyCode::Char('d'),
            KeyCode::Char(' '),
            KeyCode::Char('k'),
            KeyCode::Char('p'),
            KeyCode::Char(';'),
        ],
        8 => vec![
            KeyCode::Char('a'),
            KeyCode::Char('s'),
            KeyCode::Char('w'),
            KeyCode::Char('d'),
            KeyCode::Char('k'),
            KeyCode::Char('p'),
            KeyCode::Char(';'),
            KeyCode::Char('\''),
        ],
        n => (0..n)
            .map(|i| KeyCode::Char(char::from(b'1' + i.min(8))))
            .collect(),
    }
}

pub fn column_for_key(keys: &[KeyCode], code: KeyCode) -> Option<u8> {
    keys.iter()
        .position(|k| *k == code)
        .map(|i| i as u8)
}
