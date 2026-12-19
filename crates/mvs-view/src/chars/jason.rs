//! Jason's render module (the fork's custom fighter): the entry's head scale node and the pose hook that shows his
//! props.
//!
//! His props are his skin's sub-meshes (Machete, Axe, SleepingBag, SleepingBagFull, Bed: the fighter entry's
//! `subMeshes`, on the body's pose), each shown while its curve of the playing sequence is at least 0.5: show_Machete,
//! show_Axe, show_SleepingBag, show_SleepingBagFilled, show_Bed. A sequence without the curve reads 0 (hidden).
//!
//! Unverified: his UE5 AnimBP (Mvs_Jason_AnimBlueprint) is not the beta's; its head scale is taken as the beta
//! fighters' ModifyBone on fml_un_C_head.
//! Deviation: nothing in his UE5 AnimBP or pawn reads the show_ curves (the UE5 build's own code does, not exported);
//! they are taken as the beta's ToggleSubmeshVisibility (LeBron's showBall: curve >= 0.5 shows the sub-mesh), read on
//! the frame's sequence and time with no crossfade between two sequences' values. The sim keeps no tag of these parts.
//!
//! The thrown bag (`mvs_sim::chars::jason::grabs::thrown_by`): its filled mesh stays shown, its bones
//! (sleepingBag_att and under it) moved so the occupant's socket (sleepingBag3) is at the occupant's place.
//! Deviation: UE5 draws the flying bag as its own actor (Mvs_Jason_SleepingBag_Projectile's mesh, spun by its
//! launch); here it keeps the throw clip's turn and is drawn with Jason's view.

use mvs_sim::World;
use mvs_sim::fighter::FighterId;

use super::{CharRender, PoseHook, PoseOf, PreviewOf, PreviewStep};
use crate::actors::MeshRule;
use crate::anim::{Clips, HeadScaleNode, Pose};
use crate::curves::CurveTable;
use crate::math::{self, Mat4};
use crate::view::{CharView, PoseCx, PoseRules};

pub(crate) const RENDER: CharRender = CharRender { head_scale: &HEAD, pose: Some(jason_pose), ..CharRender::GENERIC };

/// His classes' own mesh drawing: none.
pub(crate) const RULES: &[(&str, MeshRule)] = &[];

const HEAD: [HeadScaleNode; 1] = [HeadScaleNode {
    node: "ModifyBone",
    bone: "fml_un_C_head",
    factor: 1.0,
    gated: false,
    moves: [0.0; 3],
    scale: true,
}];

/// The curves, in the order of PROPS.
const CURVES: CurveTable =
    CurveTable::new(&["show_Machete", "show_Axe", "show_SleepingBag", "show_SleepingBagFilled", "show_Bed"]);
/// The sub-mesh keys the curves show.
const PROPS: [&str; N] = ["Machete", "Axe", "SleepingBag", "SleepingBagFull", "Bed"];
const N: usize = 5;
const THRESHOLD: f64 = 0.5;
/// The filled bag's index in PROPS.
const FULL: usize = 3;
/// The bag's root bone, and the occupant's socket bone under it.
const BAG_ROOT: &str = "sleepingBag_att";
const BAG_SOCKET: &str = "sleepingBag3";

/// The hook's state on one view: each prop's part and the curves of the frame's sequence.
#[derive(Debug)]
struct JasonPose {
    parts: [Option<usize>; N],
    cur: [f64; N],
    /// The thrown bag's occupant in the rig's space (metres), this frame.
    thrown: Option<[f64; 3]>,
}

fn jason_pose(_view: &mut CharView, _clips: &Clips, of: &PoseOf<'_>) -> Box<dyn PoseHook> {
    let parts = PROPS.map(|k| {
        let p = of.part_keys.iter().position(|x| x == k);
        if p.is_none() {
            eprintln!("warning: Jason pose: the skin has no sub-mesh {k}");
        }
        p
    });
    Box::new(JasonPose { parts, cur: [0.0; N], thrown: None })
}

impl JasonPose {
    /// Each prop shown by its curve.
    fn show(&self, view: &mut CharView) {
        for (p, v) in self.parts.iter().zip(self.cur) {
            if let Some(p) = *p {
                view.set_part_visible(p, v >= THRESHOLD);
            }
        }
    }
}

/// Bone `b`'s component-space matrix in `p`.
fn bone_cs(p: &Pose, parents: &[i32], b: usize) -> Mat4 {
    let local = |i: usize| {
        let g = |v: &[f32], k: usize| f64::from(v[k]);
        let (t, r, s) = (&p.t[i * 3..i * 3 + 3], &p.r[i * 4..i * 4 + 4], &p.s[i * 3..i * 3 + 3]);
        math::compose([g(t, 0), g(t, 1), g(t, 2)], [g(r, 0), g(r, 1), g(r, 2), g(r, 3)], [g(s, 0), g(s, 1), g(s, 2)])
    };
    let mut m = local(b);
    let mut i = parents[b];
    while let Ok(u) = usize::try_from(i) {
        m = math::mul(&local(u), &m);
        i = parents[u];
    }
    m
}

fn apply(m: &Mat4, v: [f64; 3]) -> [f64; 3] {
    [
        m[0] * v[0] + m[4] * v[1] + m[8] * v[2] + m[12],
        m[1] * v[0] + m[5] * v[1] + m[9] * v[2] + m[13],
        m[2] * v[0] + m[6] * v[1] + m[10] * v[2] + m[14],
    ]
}

impl PoseRules for JasonPose {
    fn rule(&mut self, cx: &mut PoseCx<'_>, p: &mut Pose, _dt: f64) {
        let Some(target) = self.thrown else { return };
        let bone = |n: &str| cx.rig.names.iter().position(|x| x.eq_ignore_ascii_case(n));
        let (Some(root), Some(socket)) = (bone(BAG_ROOT), bone(BAG_SOCKET)) else { return };
        let Ok(parent) = usize::try_from(cx.parents[root]) else { return };
        let at = |m: &Mat4| [m[12], m[13], m[14]];
        let (a, b) = (at(&bone_cs(p, cx.parents, root)), at(&bone_cs(p, cx.parents, socket)));
        let want = [a[0] + target[0] - b[0], a[1] + target[1] - b[1], a[2] + target[2] - b[2]];
        let local = apply(&math::invert(&bone_cs(p, cx.parents, parent)), want);
        for (k, v) in local.iter().enumerate() {
            #[allow(clippy::cast_possible_truncation)]
            {
                p.t[root * 3 + k] = *v as f32;
            }
        }
    }
}

impl PoseHook for JasonPose {
    fn set(&mut self, w: &World, f: FighterId, view: &mut CharView, clips: &Clips) {
        let a = &w.fighter(f).anim;
        CURVES.fill(clips, w.names.str(a.anim), f64::from(a.anim_time), &mut self.cur);
        self.thrown = mvs_sim::chars::jason::state::jason_of(w, f).and_then(|s| s.bag_thrown).map(|v| {
            let o = w.fighter(v);
            let world = [0.0, f64::from(o.body.y) / 100.0, -f64::from(o.body.x) / 100.0];
            apply(&math::invert(&view.model_world()), world)
        });
        if self.thrown.is_some() {
            self.cur[FULL] = 1.0;
        }
        self.show(view);
    }

    fn preview(&mut self, view: &mut CharView, _of: &PreviewOf<'_>) {
        self.cur = [0.0; N];
        self.thrown = None;
        self.show(view);
    }

    fn preview_step(&mut self, view: &mut CharView, clips: &Clips, s: &PreviewStep<'_>) {
        CURVES.fill(clips, s.anim, s.time, &mut self.cur);
        self.show(view);
    }

    fn reset(&mut self, _part_scalar: &mut dyn FnMut(usize, &str, f64)) {
        self.cur = [0.0; N];
        self.thrown = None;
    }
}
