//! A custom fighter's menu scene previews: its fighter module's [`super::CustomFighter::previews`].

use indexmap::IndexMap;
use mvs_material::menuscene::{Placement, SceneMontage};

/// One skin's preview, less the rig's lights.
#[derive(Clone, Debug)]
pub struct Preview {
    /// "" the default skin, else its SkinData name.
    pub skin: String,
    /// The SkinData name.
    pub skin_name: String,
    pub placements: IndexMap<String, Placement>,
    pub preview_idle: Option<SceneMontage>,
    pub homescreen_idle: Option<SceneMontage>,
    /// The CharacterLighting class's object path (a beta rig).
    pub rig: String,
}
