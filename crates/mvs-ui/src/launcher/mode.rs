//! (the fork's own) What the launcher plays: the official game as it is (Standard: Classic) or the fork's with its
//! characters and features (Modded: Classic +), Home's + button switching them; and the pictures of the `art` folder
//! (`Art`) in place of the drawn stand-ins.

/// The game PLAY starts.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Mode {
    /// The official program on its own store and settings.
    Standard,
    /// The fork's program.
    #[default]
    Modded,
}

/// A picture of the `art` folder: the launcher draws its own stand-in for one that is not there.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Art {
    /// In place of the wordmark, at its own proportions.
    Logo,
    /// Behind the splash and the setup.
    Splash,
    /// Behind Home, in each mode.
    HomeStandard,
    HomeModded,
}

impl Art {
    pub const ALL: [Art; 4] = [Art::Logo, Art::Splash, Art::HomeStandard, Art::HomeModded];

    /// Its file in the `art` folder.
    pub fn file(self) -> &'static str {
        match self {
            Art::Logo => "logo.png",
            Art::Splash => "splash.png",
            Art::HomeStandard => "home-standard.png",
            Art::HomeModded => "home-modded.png",
        }
    }

    /// Home's background in `mode`.
    pub fn home(mode: Mode) -> Art {
        match mode {
            Mode::Standard => Art::HomeStandard,
            Mode::Modded => Art::HomeModded,
        }
    }

    /// The painter's slot: after Home's picture and the notes'.
    pub(super) fn slot(self) -> u32 {
        super::NOTE_PICTURES + super::notes::PICTURES.len() as u32 + self as u32
    }
}

#[cfg(test)]
mod tests {
    use super::super::NOTE_PICTURES;
    use super::super::notes::PICTURES;
    use super::*;

    #[test]
    fn every_picture_has_its_own_slot_and_file() {
        let first = NOTE_PICTURES + PICTURES.len() as u32;
        for (k, a) in Art::ALL.into_iter().enumerate() {
            assert_eq!(a.slot(), first + k as u32);
            assert!(Art::ALL.iter().all(|b| *b == a || b.file() != a.file()));
        }
    }
}
