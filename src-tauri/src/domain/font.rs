use serde::Serialize;

/// A font family installed in the system.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Font {
    pub name: String,
    pub monospaced: bool,
}
