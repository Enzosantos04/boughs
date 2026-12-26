//! The fonts installed in the system.

use std::collections::BTreeMap;

use fontdb::Database;

use crate::domain::font::Font;

/// Reads the header of every font file. Blocks.
pub fn list() -> Vec<Font> {
    let mut fonts = Database::new();
    fonts.load_system_fonts();
    families(fonts.faces().filter_map(|face| {
        // The first name is the one in English, which CSS finds in any system.
        let (name, _) = face.families.first()?;
        Some((name.as_str(), face.monospaced))
    }))
}

/// By name, from the name of the family of each face.
fn families<'a>(faces: impl Iterator<Item = (&'a str, bool)>) -> Vec<Font> {
    let mut families = BTreeMap::new();
    for (name, monospaced) in faces {
        let name = name.trim();
        // The system hides the ones that start with a dot, which are its own.
        if name.is_empty() || name.starts_with('.') {
            continue;
        }
        let font = families.entry(name.to_lowercase()).or_insert(Font {
            name: name.to_string(),
            monospaced: false,
        });
        font.monospaced |= monospaced;
    }
    families.into_values().collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lists_each_family_once() {
        let faces = [
            ("menlo", true),
            ("Zapfino", false),
            (".SF NS Mono", true),
            ("Arial", false),
            ("Menlo", false),
            ("Arial", false),
            (" ", false),
        ];
        let font = |name: &str, monospaced| Font {
            name: name.to_string(),
            monospaced,
        };
        assert_eq!(
            families(faces.into_iter()),
            [
                font("Arial", false),
                font("menlo", true),
                font("Zapfino", false)
            ]
        );
    }
}
