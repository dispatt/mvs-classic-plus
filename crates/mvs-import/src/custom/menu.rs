//! What the menu and the HUD list of a custom fighter: its fighter module's [`super::CustomFighter::menu`].

/// A taunt the Collection lists.
#[derive(Clone, Debug)]
pub struct MenuTaunt {
    /// The TauntData's object path (its package name is the match's taunt name).
    pub path: String,
    pub slug: String,
    pub display_name: String,
    pub rarity: String,
    pub is_default: bool,
    /// RewardThumbnail's object path (a texture).
    pub thumb: Option<String>,
    pub unlock: Option<String>,
}

/// A skin the menu lists.
#[derive(Clone, Debug)]
pub struct MenuSkin {
    pub name: String,
    pub path: String,
    pub slug: String,
    pub display_name: String,
    pub rarity: String,
    pub is_default: bool,
    /// VariantIconMaterial's object path.
    pub icon: Option<String>,
    /// RewardThumbnail's object path.
    pub thumb: Option<String>,
    pub unlock: Option<String>,
}

/// What the menu and the HUD list of a custom fighter.
#[derive(Clone, Debug)]
pub struct Menu {
    /// Its fighter id as the cosmetics name it (a beta fighter's `C0..`).
    pub code: &'static str,
    pub slug: String,
    pub display_name: String,
    pub bio: String,
    pub property: String,
    pub class: String,
    pub ty: String,
    pub difficulty: String,
    pub background: [f64; 4],
    /// CharacterSelectPortraitMaterial / CollectionsPortraitMaterial object paths.
    pub portrait: String,
    pub collections_portrait: Option<String>,
    pub skins: Vec<MenuSkin>,
    /// The MoveList's rows: name, title, description, out of date.
    pub moves: Vec<(String, String, String, bool)>,
    pub taunts: Vec<MenuTaunt>,
    /// Its ability slots' icons (texture object paths), for the HUD.
    pub ability_icons: Vec<String>,
    /// Its signature perks.
    pub perks: Vec<MenuPerk>,
    /// The beta fighter whose general perk lists and mastery track it takes: its key, slug and EFighter name.
    pub base: (&'static str, &'static str, &'static str),
    /// The beta fighter it follows in the character select's order (none: after the beta's roster), and the beta
    /// fighters moved to between the two. The select's grid has two rows and fills column by column, so one fighter
    /// between puts it in the same row as the one he follows.
    pub after: Option<&'static str>,
    pub between: &'static [&'static str],
    /// The beta fighters moved to right after it, in order.
    pub then: &'static [&'static str],
}

#[derive(Clone, Debug)]
/// A signature perk: the sim's id, its Slug, DisplayName and Description.
pub struct MenuPerk {
    pub id: String,
    pub slug: String,
    pub name: String,
    pub description: String,
    /// Its Icon's object path.
    pub icon: Option<String>,
}
