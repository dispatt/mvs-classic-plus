//! Jason's own bot nodes, for the subtrees the importer builds for him (`custom::jason::bots` of mvs-import): his
//! rage, his empowered hit and his sleeping bag as decorators, and the turn to the nearer edge before the bag's throw.
//! Deviation: the beta has no AI for Jason; these classes are the fork's, named as the beta names its own.

use crate::ai::cx::{Cx, Dec, Resume, Step, Task};
use crate::math;

/// JasonUndying_BTD_C: the bot has Undying (Unstoppable Rage is on).
#[derive(Clone, Debug, Default)]
pub struct JasonUndying;

impl Dec for JasonUndying {
    fn test(&mut self, cx: &mut Cx) -> bool {
        super::undying::has_undying(cx.w, cx.me)
    }
}

/// JasonEmpowered_BTD_C: his next attack carries the rage (UndyingRage).
#[derive(Clone, Debug, Default)]
pub struct JasonEmpowered;

impl Dec for JasonEmpowered {
    fn test(&mut self, cx: &mut Cx) -> bool {
        super::undying::has_rage(cx.w, cx.me)
    }
}

/// JasonBagHolding_BTD_C: someone is in his sleeping bag.
#[derive(Clone, Debug, Default)]
pub struct JasonBagHolding;

impl Dec for JasonBagHolding {
    fn test(&mut self, cx: &mut Cx) -> bool {
        !super::grabs::bagged(cx.w, cx.me).is_empty()
    }
}

/// JasonFaceNearerEdge_BTT_C: the stick towards the nearer side of the stage's ground for 0.1 s, then back to 0, so
/// the bag's throw that follows flies towards the nearer blast zone.
#[derive(Clone, Debug, Default)]
pub struct JasonFaceNearerEdge;

impl Task for JasonFaceNearerEdge {
    fn run(&mut self, cx: &mut Cx, r: Resume) -> Step {
        match r {
            Resume::Execute => {
                let g = &cx.w.stage.ground;
                let centre = math::narrow((g.left + g.right) / 2.0);
                let x = cx.w.fighter(cx.me).body.x;
                cx.bot.pad.set_x(if x >= centre { 1.0 } else { -1.0 });
                Step::Delay { secs: 0.1, node: 0 }
            }
            Resume::Delay => {
                cx.bot.pad.set_x(0.0);
                Step::Finish(true)
            }
        }
    }

    fn abort(&mut self, cx: &mut Cx) {
        cx.bot.pad.set_x(0.0);
    }
}
