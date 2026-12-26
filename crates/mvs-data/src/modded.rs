//! The Modded Perks package's entry (`path::MODDED_PERKS`, added by the package layer): which hidden perks a
//! custom game's Modded Perks rule offers, and what it writes over the data. No entry: no rule.

use serde::{Deserialize, Serialize};

use crate::value::Props;

/// The package's key.
pub const PACKAGE_KEY: &str = "modded-perks";
/// The "+" status icon over a fighter: its brush's name, and its picture's id in the package's `image` pack.
pub const PLUS_ICON: &str = "ModdedPerk_StatePlus";
pub const PLUS_ID: &str = "StatePlus";
/// Revenge's status icon; the package's picture, the "+" when its art has none.
pub const REVENGE_ICON: &str = "ModdedPerk_StateRevenge";
pub const REVENGE_ID: &str = "StateRevenge";

/// The `texture` kind entry of a package's status icon mask `id`, set on an original status material.
pub fn mask_path(id: &str) -> String {
    format!("/ModdedPerks/Mask_{id}")
}

#[derive(Clone, Debug, Default, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct ModdedPerks {
    pub perks: Vec<ModdedPerk>,
    /// Buff class -> the values laid over its defaults.
    #[serde(default)]
    pub buffs: indexmap::IndexMap<String, Props>,
    /// Actor class -> what changes on it.
    #[serde(default)]
    pub actors: indexmap::IndexMap<String, ModdedActor>,
}

#[derive(Clone, Debug, Default, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct ModdedPerk {
    /// The PerkData's id.
    pub id: String,
    /// The name of a perk the package makes itself (none: the id is a PerkData of the beta's).
    #[serde(default)]
    pub name: Option<String>,
    /// A made perk's: the PerkData whose fighter and icon it takes. It goes in that fighter's list.
    #[serde(default)]
    pub like: Option<String>,
    /// Added to the beta's name.
    #[serde(default)]
    pub suffix: String,
    /// Replaces the beta's description where it does not fit.
    #[serde(default)]
    pub description: Option<String>,
    #[serde(default)]
    pub stacked: Option<String>,
    /// The runs of the description shown in bold, as the beta's perks do: (first character, characters), after
    /// `typos`, in order and apart. Places, so that the file quotes none of the game's text.
    #[serde(default)]
    pub bold: Vec<(usize, usize)>,
    /// The same for the stacked text.
    #[serde(default)]
    pub bold_stacked: Vec<(usize, usize)>,
    /// Typos of the beta's text -> the word.
    #[serde(default)]
    pub typos: indexmap::IndexMap<String, String>,
    /// The perk list it goes in (0 offense, 1 defense, 2 utility), where not the beta's.
    #[serde(default)]
    pub category: Option<u32>,
    /// Numbers of the rule that is the game's code.
    #[serde(default)]
    pub values: indexmap::IndexMap<String, f64>,
}

#[derive(Clone, Debug, Default, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct ModdedActor {
    #[serde(default)]
    pub props: Props,
    #[serde(default)]
    pub components: Props,
    /// [old, new]: every component drawn at `old` on all axes is drawn at `new`.
    #[serde(default)]
    pub scale: Option<[f64; 2]>,
}

impl ModdedPerks {
    pub fn perk(&self, id: &str) -> Option<&ModdedPerk> {
        self.perks.iter().find(|p| p.id == id)
    }

    /// The store's entry, `None` without the package.
    pub fn load(store: &mvs_store::Store) -> Result<Option<ModdedPerks>, crate::DataError> {
        if store.version(crate::KIND).map(crate::format_of) != Some(crate::KIND_VERSION)
            || !store.kind(crate::KIND)?.has(crate::path::MODDED_PERKS)
        {
            return Ok(None);
        }
        Ok(Some(ModdedPerks::clone(&*crate::shared(store, crate::path::MODDED_PERKS)?)))
    }
}
