use slint::platform::Key;
use slint::SharedString;

/// Translates a Linux evdev keycode (as delivered by Wayland `wl_keyboard::key`)
/// plus current Shift / CapsLock state into a Slint key string.
pub fn evdev_to_slint_key(keycode: u32, shift: bool, caps_lock: bool) -> Option<SharedString> {
    let special: Option<Key> = match keycode {
        1 => Some(Key::Escape),
        14 => Some(Key::Backspace),
        15 => Some(Key::Tab),
        28 | 96 => Some(Key::Return),
        42 | 54 => Some(Key::Shift),
        29 | 97 => Some(Key::Control),
        56 => Some(Key::Alt),
        100 => Some(Key::AltGr),
        58 => Some(Key::CapsLock),
        59 => Some(Key::F1),
        60 => Some(Key::F2),
        61 => Some(Key::F3),
        62 => Some(Key::F4),
        63 => Some(Key::F5),
        64 => Some(Key::F6),
        65 => Some(Key::F7),
        66 => Some(Key::F8),
        67 => Some(Key::F9),
        68 => Some(Key::F10),
        87 => Some(Key::F11),
        88 => Some(Key::F12),
        102 => Some(Key::Home),
        103 => Some(Key::UpArrow),
        104 => Some(Key::PageUp),
        105 => Some(Key::LeftArrow),
        106 => Some(Key::RightArrow),
        107 => Some(Key::End),
        108 => Some(Key::DownArrow),
        109 => Some(Key::PageDown),
        110 => Some(Key::Insert),
        111 => Some(Key::Delete),
        125 | 126 => Some(Key::Meta),
        _ => None,
    };

    if let Some(k) = special {
        return Some(k.into());
    }

    let upper = shift ^ caps_lock;
    let ch: Option<char> = match keycode {
        // Number row (US QWERTY base)
        2 => Some(if shift { '!' } else { '1' }),
        3 => Some(if shift { '@' } else { '2' }),
        4 => Some(if shift { '#' } else { '3' }),
        5 => Some(if shift { '$' } else { '4' }),
        6 => Some(if shift { '%' } else { '5' }),
        7 => Some(if shift { '^' } else { '6' }),
        8 => Some(if shift { '&' } else { '7' }),
        9 => Some(if shift { '*' } else { '8' }),
        10 => Some(if shift { '(' } else { '9' }),
        11 => Some(if shift { ')' } else { '0' }),
        12 => Some(if shift { '_' } else { '-' }),
        13 => Some(if shift { '+' } else { '=' }),
        // QWERTY row
        16 => Some(if upper { 'Q' } else { 'q' }),
        17 => Some(if upper { 'W' } else { 'w' }),
        18 => Some(if upper { 'E' } else { 'e' }),
        19 => Some(if upper { 'R' } else { 'r' }),
        20 => Some(if upper { 'T' } else { 't' }),
        21 => Some(if upper { 'Y' } else { 'y' }),
        22 => Some(if upper { 'U' } else { 'u' }),
        23 => Some(if upper { 'I' } else { 'i' }),
        24 => Some(if upper { 'O' } else { 'o' }),
        25 => Some(if upper { 'P' } else { 'p' }),
        26 => Some(if shift { '{' } else { '[' }),
        27 => Some(if shift { '}' } else { ']' }),
        // ASDF row
        30 => Some(if upper { 'A' } else { 'a' }),
        31 => Some(if upper { 'S' } else { 's' }),
        32 => Some(if upper { 'D' } else { 'd' }),
        33 => Some(if upper { 'F' } else { 'f' }),
        34 => Some(if upper { 'G' } else { 'g' }),
        35 => Some(if upper { 'H' } else { 'h' }),
        36 => Some(if upper { 'J' } else { 'j' }),
        37 => Some(if upper { 'K' } else { 'k' }),
        38 => Some(if upper { 'L' } else { 'l' }),
        39 => Some(if shift { ':' } else { ';' }),
        40 => Some(if shift { '"' } else { '\'' }),
        41 => Some(if shift { '~' } else { '`' }),
        43 => Some(if shift { '|' } else { '\\' }),
        // ZXCV row
        44 => Some(if upper { 'Z' } else { 'z' }),
        45 => Some(if upper { 'X' } else { 'x' }),
        46 => Some(if upper { 'C' } else { 'c' }),
        47 => Some(if upper { 'V' } else { 'v' }),
        48 => Some(if upper { 'B' } else { 'b' }),
        49 => Some(if upper { 'N' } else { 'n' }),
        50 => Some(if upper { 'M' } else { 'm' }),
        51 => Some(if shift { '<' } else { ',' }),
        52 => Some(if shift { '>' } else { '.' }),
        53 => Some(if shift { '?' } else { '/' }),
        57 => Some(' '),
        // Numpad digits & operators
        55 => Some('*'),
        71 => Some('7'),
        72 => Some('8'),
        73 => Some('9'),
        74 => Some('-'),
        75 => Some('4'),
        76 => Some('5'),
        77 => Some('6'),
        78 => Some('+'),
        79 => Some('1'),
        80 => Some('2'),
        81 => Some('3'),
        82 => Some('0'),
        83 => Some('.'),
        98 => Some('/'),
        _ => None,
    };

    ch.map(|c| {
        let mut buf = [0u8; 4];
        SharedString::from(c.encode_utf8(&mut buf) as &str)
    })
}
