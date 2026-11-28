//! Three-layer design tokens for the TUI.
//!
//! Primitive → Semantic → Component

pub mod component;
pub mod primitive;
pub mod semantic;

pub use component::ComponentTokens;
pub use primitive::Primitives;
pub use semantic::SemanticTokens;

/// Resolved theme used by all UI surfaces.
#[derive(Debug, Clone, Copy)]
pub struct Theme {
    /// Kept so callers can inspect/rebuild the token stack.
    #[allow(dead_code)]
    pub primitives: Primitives,
    /// Kept so callers can inspect/rebuild the token stack.
    #[allow(dead_code)]
    pub semantic: SemanticTokens,
    pub component: ComponentTokens,
}

impl Theme {
    pub fn new(primitives: Primitives) -> Self {
        let semantic = SemanticTokens::from_primitives(&primitives);
        let component = ComponentTokens::from_semantic(&semantic);
        Self {
            primitives,
            semantic,
            component,
        }
    }
}

impl Default for Theme {
    fn default() -> Self {
        Self::new(Primitives::default())
    }
}
