//! Jason's effects: the two states of Unstoppable Rage (`mvs_sim::chars::jason::undying`) on him, as his buffs'
//! OnBuffAdded spawn them: Undying's shadow (Mvs_Jason_Undying_Buff) and, through the attack the rage goes on, the
//! fire aura and the eyes (Mvs_Jason_UndyingRage_Buff). The systems and the eyes' sockets are his package's: its
//! buffs' data names them (`undying::look`). His moves' particles are montage notifies, drawn by the shared path.

use indexmap::IndexMap;
use mvs_sim::World;
use mvs_sim::chars::jason::undying::{has_rage, has_undying, look};
use mvs_vfx::SystemId;
use mvs_vfx::math::IDENTITY;

use super::{CharFxHooks, ProjRule};
use crate::fx::{Follow, Fx};

/// What Jason's effects keep between steps: per fighter id, each buff's systems while he has it.
#[derive(Debug, Default)]
pub(crate) struct Jason {
    undying: IndexMap<i32, Vec<Option<SystemId>>>,
    rage: IndexMap<i32, Vec<Option<SystemId>>>,
}

/// A system on his root component at scale 1 (the buffs' MvsParticleSpawnData with no bone).
fn on_root(fx: &mut Fx, w: &World, id: i32, ps: &str, params: &[(&str, f64)]) -> Option<SystemId> {
    fx.spawn_follow(w, ps, Follow::CapsuleRel { id, rel: [0.0; 3], scale: [1.0; 3] }, 1.0, params)
}

fn kill(fx: &mut Fx, on: Option<Vec<Option<SystemId>>>) {
    for h in on.unwrap_or_default().into_iter().flatten() {
        fx.player.kill(h);
    }
}

impl CharFxHooks for Jason {
    fn place(&mut self, fx: &mut Fx, w: &World) {
        let ids: Vec<i32> = fx.pawns.keys().copied().collect();
        for id in ids {
            let f = w.by_id(id);
            let params = [("Team", fx.team(id))];
            match (f.is_some_and(|f| has_undying(w, f)), self.undying.contains_key(&id)) {
                (true, false) => {
                    let names = f.map(|f| look(w, f, false, "ShadowFx")).unwrap_or_default();
                    let on = names.iter().map(|ps| on_root(fx, w, id, ps, &params)).collect();
                    self.undying.insert(id, on);
                }
                (false, true) => kill(fx, self.undying.shift_remove(&id)),
                _ => {}
            }
            match (f.is_some_and(|f| has_rage(w, f)), self.rage.contains_key(&id)) {
                (true, false) => {
                    let data = |k| f.map(|f| look(w, f, true, k)).unwrap_or_default();
                    let (aura, eyes, sockets) = (data("AuraFx"), data("EyesFx"), data("EyesSockets"));
                    let mut on: Vec<_> = aura.iter().map(|ps| on_root(fx, w, id, ps, &params)).collect();
                    for ps in &eyes {
                        for eye in &sockets {
                            on.push(fx.attach_socket(w, id, ps, eye, [0.0; 3], &IDENTITY, [1.0; 3], &params));
                        }
                    }
                    self.rage.insert(id, on);
                }
                (false, true) => kill(fx, self.rage.shift_remove(&id)),
                _ => {}
            }
        }
    }

    fn reset(&mut self, fx: &mut Fx) {
        self.clear(fx);
    }

    fn end(&mut self, fx: &mut Fx) {
        self.clear(fx);
    }
}

impl Jason {
    fn clear(&mut self, fx: &mut Fx) {
        for h in self.undying.values().chain(self.rage.values()).flatten().flatten() {
            fx.player.kill(*h);
        }
        *self = Jason::default();
    }
}

/// The classes' own effects, by class name.
pub(crate) const RULES: &[(&str, ProjRule)] = &[];
