//! Interned names: the strings the state holds (a montage's, an anim's, a sound event's, a buff class's, a tag)
//! are a [`Name`] into the match's [`Names`], made at bind from the data and the code's own literals. A name in the
//! state costs four bytes, compares as an integer and copies without allocating.

use crate::state::{StateHash, StateHasher};
use indexmap::IndexSet;

/// An interned string of the match's [`Names`]. `Name::NONE` stands for `''` / `null` where one is held.
#[derive(Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Debug, Default)]
pub struct Name(pub u32);

impl Name {
    /// The empty name, interned first.
    pub const NONE: Name = Name(0);

    pub fn is_none(self) -> bool {
        self == Name::NONE
    }

    /// (the fork's own) Whether only the cosmetics brought the name ([`COSMETIC_BASE`]).
    pub fn is_cosmetic(self) -> bool {
        (COSMETIC_BASE..FORK_BASE).contains(&self.0)
    }
}

impl StateHash for Name {
    #[inline]
    fn hash_state(&self, h: &mut StateHasher) {
        h.write_u32(self.0);
    }
}

/// The match's string table. Filled at bind and read-only during the match (the World holds it behind an `Arc`),
/// so a step never interns: a string built at run time (`'proj' + id`) is a typed key instead.
#[derive(Clone, Debug)]
pub struct Names {
    set: IndexSet<Box<str>>,
    /// Match-local portion of the condition table, shared with every rollback copy.
    #[cfg(feature = "custom-fighters")]
    pub(crate) conditions: std::collections::BTreeMap<(Name, Name), crate::registry::entries::Condition>,
    /// (the fork's own) The names only the cosmetics brought, numbered from [`COSMETIC_BASE`].
    cosmetic: IndexSet<Box<str>>,
}

impl Default for Names {
    fn default() -> Self {
        let mut set = IndexSet::with_capacity(CODE.len() + 1);
        set.insert(Box::from(""));
        for s in CODE {
            set.insert(Box::from(*s));
        }
        Names {
            set,
            cosmetic: IndexSet::new(),
            #[cfg(feature = "custom-fighters")]
            conditions: Default::default(),
        }
    }
}

include!(concat!(env!("OUT_DIR"), "/code_names.rs"));

/// (the fork's own) The first id of `FORK_CODE`'s names: far above any id the table gives, so the names only a
/// package fighter's rules code holds never shift the beta's (whose ids go into the state hash).
pub const FORK_BASE: u32 = 0x8000_0000;
/// (the fork's own) The first id of the names only the cosmetics brought (`world::bind::intern_cosmetics`), as far
/// above the table's.
pub const COSMETIC_BASE: u32 = 0x4000_0000;

const fn same(a: &[u8], b: &[u8]) -> bool {
    if a.len() != b.len() {
        return false;
    }
    let mut j = 0;
    while j < a.len() {
        if a[j] != b[j] {
            return false;
        }
        j += 1;
    }
    true
}

/// The `Name` of `s` when it is one of `FORK_CODE`'s literals.
fn fork_id(s: &str) -> Option<Name> {
    let i = FORK_CODE.binary_search(&s).ok()?;
    Some(Name(FORK_BASE + u32::try_from(i).expect("few fork names")))
}

/// The `Name` of one of the code's literals, at compile time: the build script lists every literal the `name!`
/// macro is given in `CODE`, which every `Names` interns first, so the id is the literal's place there. A string
/// `CODE` lacks fails the build (the const evaluation panics).
pub const fn code_id(s: &str) -> Name {
    let s = s.as_bytes();
    let mut i = 0;
    while i < CODE.len() {
        if same(CODE[i].as_bytes(), s) {
            #[allow(clippy::cast_possible_truncation)]
            return Name(i as u32 + 1);
        }
        i += 1;
    }
    let mut i = 0;
    while i < FORK_CODE.len() {
        if same(FORK_CODE[i].as_bytes(), s) {
            #[allow(clippy::cast_possible_truncation)]
            return Name(FORK_BASE + i as u32);
        }
        i += 1;
    }
    panic!("a name literal the build script did not collect")
}

/// The `Name` of a string the code itself holds (an event, class, socket or tag name written as a literal),
/// as a constant: the macro takes one string literal, no escapes. The build script collects every use, so a literal
/// is interned in every match whether or not the data holds it.
#[macro_export]
macro_rules! name {
    ($s:literal) => {{
        const N: $crate::names::Name = $crate::names::code_id($s);
        N
    }};
}

/// The string of a `name!` literal's [`Name`] (the same in every match), `None` for a name the data brought in:
/// what holds a literal's name with no [`Names`] at hand reads it here.
pub fn code_str(n: Name) -> Option<&'static str> {
    if n.0 >= FORK_BASE {
        return FORK_CODE.get((n.0 - FORK_BASE) as usize).copied();
    }
    CODE.get((n.0 as usize).checked_sub(1)?).copied()
}

fn name_at(i: usize) -> Name {
    Name(u32::try_from(i).expect("fewer than u32::MAX names"))
}

impl Names {
    pub fn intern(&mut self, s: &str) -> Name {
        if let Some(n) = fork_id(s) {
            return n;
        }
        if let Some(i) = self.set.get_index_of(s) {
            return name_at(i);
        }
        let (i, _) = self.set.insert_full(Box::from(s));
        name_at(i)
    }

    /// (the fork's own) Interns a name the cosmetics brought: in a range of its own when the match's data lacks it.
    pub fn intern_cosmetic(&mut self, s: &str) {
        if fork_id(s).is_none() && !self.set.contains(s) {
            self.cosmetic.insert(Box::from(s));
        }
    }

    /// The name of `s` if it was interned at bind.
    pub fn get(&self, s: &str) -> Option<Name> {
        if let Some(n) = fork_id(s) {
            return Some(n);
        }
        let cosmetic = || self.cosmetic.get_index_of(s).map(|i| Name(COSMETIC_BASE + name_at(i).0));
        self.set.get_index_of(s).map(name_at).or_else(cosmetic)
    }

    pub fn str(&self, n: Name) -> &str {
        if n.0 >= FORK_BASE {
            return code_str(n).unwrap_or("");
        }
        if n.0 >= COSMETIC_BASE {
            return self.cosmetic.get_index((n.0 - COSMETIC_BASE) as usize).map_or("", |s| s);
        }
        self.set.get_index(n.0 as usize).map_or("", |s| s)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_code_literal_is_interned_at_its_compile_time_id() {
        let names = Names::default();
        let n = crate::name!("SmallForceFeedbackRumbleEffect");
        assert_eq!(names.get("SmallForceFeedbackRumbleEffect"), Some(n));
        assert_eq!(names.str(n), "SmallForceFeedbackRumbleEffect");
        assert_eq!(names.get(""), Some(Name::NONE));
    }

    #[test]
    fn a_cosmetics_name_shifts_no_other() {
        let mut names = Names::default();
        names.intern("ZqBefore");
        let mut plain = names.clone();
        names.intern_cosmetic("Mod_ZqTaunt");
        names.intern_cosmetic("ZqBefore");
        let n = names.get("Mod_ZqTaunt").expect("interned");
        assert!(n.is_cosmetic());
        assert_eq!(names.str(n), "Mod_ZqTaunt");
        assert_eq!(names.get("ZqBefore"), plain.get("ZqBefore"));
        assert_eq!(names.intern("ZqAfter"), plain.intern("ZqAfter"));
        assert_eq!(code_str(n), None);
    }

    #[test]
    fn a_fork_literal_has_an_id_of_its_own_range() {
        // (no `name!` here: a literal written outside the fork's folders is one of the beta's)
        let mut names = Names::default();
        let s = FORK_CODE.last().expect("the fork has literals");
        let n = code_id(s);
        assert!(n.0 >= FORK_BASE);
        assert_eq!(names.get(s), Some(n));
        assert_eq!(names.intern(s), n);
        assert_eq!(names.str(n), *s);
        assert_eq!(code_str(n), Some(*s));
        assert!(!CODE.contains(s));
        // the beta's literals sit right after "" with no fork name among them
        assert_eq!(names.set.len(), CODE.len() + 1);
    }
}
