/// `#rrggbb` in lower case, from `#rgb` or `#rrggbb`.
pub fn from_hex(text: &str) -> Option<String> {
    let digits = text.trim().strip_prefix('#')?;
    if !digits.bytes().all(|digit| digit.is_ascii_hexdigit()) {
        return None;
    }
    let digits = match digits.len() {
        3 => digits.chars().flat_map(|digit| [digit, digit]).collect(),
        6 => digits.to_string(),
        _ => return None,
    };
    Some(format!("#{}", digits.to_ascii_lowercase()))
}

/// The one halfway between two colors in `#rrggbb`.
pub fn middle(one: &str, other: &str) -> Option<String> {
    let channel =
        |color: &str, start: usize| u16::from_str_radix(color.get(start..start + 2)?, 16).ok();
    let mut middle = "#".to_string();
    for start in [1, 3, 5] {
        let value = (channel(one, start)? + channel(other, start)?) / 2;
        middle.push_str(&format!("{value:02x}"));
    }
    Some(middle)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn normalizes_colors() {
        assert_eq!(from_hex(" #AbCdEf ").as_deref(), Some("#abcdef"));
        assert_eq!(from_hex("#1aF").as_deref(), Some("#11aaff"));
        for wrong in ["", "#", "abcdef", "#abcd", "#ggg", "#ééé", "#12345678"] {
            assert_eq!(from_hex(wrong), None, "{wrong}");
        }
    }

    #[test]
    fn finds_the_middle_of_two_colors() {
        assert_eq!(middle("#000010", "#ff0020").as_deref(), Some("#7f0018"));
    }
}
