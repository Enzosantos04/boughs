use serde::{Deserialize, Serialize};

use crate::domain::settings::{CursorShape, TerminalColors};

/// The terminals Boughs can copy the look of.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum OtherTerminal {
    Ghostty,
    Warp,
}

/// `None` in what the other terminal does not say.
#[derive(Debug, Clone, Default, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ImportedLook {
    pub colors: Option<TerminalColors>,
    pub font: Option<String>,
    pub font_size: Option<f64>,
    pub cursor: Option<CursorShape>,
    pub cursor_blink: Option<bool>,
    pub padding: Option<f64>,
    pub background_opacity: Option<f64>,
}

impl ImportedLook {
    pub fn is_empty(&self) -> bool {
        *self == Self::default()
    }

    /// Other terminals accept more than the settings of Boughs do.
    pub fn within_limits(self) -> Self {
        let clamp = |value: Option<f64>, min, max| {
            value
                .filter(|value| value.is_finite())
                .map(|value| value.clamp(min, max))
        };
        Self {
            font_size: clamp(self.font_size, 6.0, 32.0),
            padding: clamp(self.padding, 0.0, 64.0).map(f64::round),
            background_opacity: clamp(self.background_opacity, 0.0, 1.0),
            ..self
        }
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    #[test]
    fn fits_the_settings() {
        let look = ImportedLook {
            font_size: Some(72.0),
            padding: Some(7.5),
            background_opacity: Some(-1.0),
            ..ImportedLook::default()
        };
        assert_eq!(
            serde_json::to_value(look.within_limits()).unwrap(),
            json!({
                "colors": null,
                "font": null,
                "fontSize": 32.0,
                "cursor": null,
                "cursorBlink": null,
                "padding": 8.0,
                "backgroundOpacity": 0.0,
            })
        );
        let look = ImportedLook {
            font_size: Some(f64::NAN),
            ..ImportedLook::default()
        };
        assert!(look.within_limits().is_empty());
    }
}
