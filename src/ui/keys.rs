//! Default key → column mappings.

use crossterm::event::KeyCode;

use crate::config::Config;

pub fn default_keys_for(key_count: u8) -> Vec<KeyCode> {
    default_keys_for_config(key_count, &Config::default())
}

pub fn default_keys_for_config(key_count: u8, config: &Config) -> Vec<KeyCode> {
    let k = config.keys_4k;
    match key_count {
        4 => vec![
            KeyCode::Char(k[0]),
            KeyCode::Char(k[1]),
            KeyCode::Char(k[2]),
            KeyCode::Char(k[3]),
        ],
        5 => vec![
            KeyCode::Char(k[0]),
            KeyCode::Char(k[1]),
            KeyCode::Char(' '),
            KeyCode::Char(k[2]),
            KeyCode::Char(k[3]),
        ],
        6 => vec![
            KeyCode::Char('s'),
            KeyCode::Char(k[0]),
            KeyCode::Char(k[1]),
            KeyCode::Char(k[2]),
            KeyCode::Char(k[3]),
            KeyCode::Char(';'),
        ],
        7 => vec![
            KeyCode::Char('s'),
            KeyCode::Char(k[0]),
            KeyCode::Char(k[1]),
            KeyCode::Char(' '),
            KeyCode::Char(k[2]),
            KeyCode::Char(k[3]),
            KeyCode::Char(';'),
        ],
        8 => vec![
            KeyCode::Char('a'),
            KeyCode::Char('s'),
            KeyCode::Char(k[0]),
            KeyCode::Char(k[1]),
            KeyCode::Char(k[2]),
            KeyCode::Char(k[3]),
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
