//! Attaques des nids : rares et petites au début, puis plus grosses et plus variées au fil des jours.
use bevy::prelude::*;
use rand::Rng;

use crate::fauna::{spawn_hostile, HostileKind};
use crate::state::{AppScreen, ColonyState, TriggerRaidEvent};
use crate::world::AlienNest;

pub struct AttacksPlugin;

impl Plugin for AttacksPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(Update, (count_down, send_creatures).chain().run_if(in_state(AppScreen::Playing)));
    }
}

/// Répit après l'atterrissage, puis entre deux attaques (en heures).
const FIRST_ATTACK: f32 = 52.0;
const BETWEEN_ATTACKS: std::ops::Range<f32> = 44.0..60.0;
/// L'attaque est annoncée à l'avance, le temps de se préparer.
pub const WARNING_HOURS: f32 = 6.0;
/// Un camp bruyant fait venir la prochaine attaque plus vite.
const NOISY: f32 = 60.0;
const NOISY_HASTE: f32 = 1.5;
const MOST_CREATURES: usize = 18;

/// Compte à rebours de la prochaine attaque.
#[derive(Clone, Copy, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct NextAttack {
    hours: f32,
    announced: bool,
}

impl Default for NextAttack {
    fn default() -> Self {
        Self { hours: FIRST_ATTACK, announced: false }
    }
}

impl NextAttack {
    /// Heures restantes, une fois l'attaque annoncée.
    pub fn announced_in(&self) -> Option<f32> {
        self.announced.then_some(self.hours)
    }
}

pub fn noise_label(resonance: f32) -> &'static str {
    match resonance {
        r if r >= NOISY => "fort, les attaques viennent plus vite",
        r if r >= 30.0 => "moyen",
        _ => "faible",
    }
}

/// Créature, premier jour où elle attaque, et poids dans une attaque.
const FORCES: [(HostileKind, u32, f32); 6] = [
    (HostileKind::Skitter, 1, 10.0),
    (HostileKind::Wasp, 4, 14.0),
    (HostileKind::Spitter, 5, 16.0),
    (HostileKind::Burrower, 7, 20.0),
    (HostileKind::Brute, 9, 36.0),
    (HostileKind::Golem, 12, 48.0),
];

fn strength(day: u32) -> f32 {
    let day = day as f32;
    6.5 * day + 0.28 * day * day
}

fn pick(day: u32, budget: f32, rng: &mut impl Rng) -> Option<(HostileKind, f32)> {
    let known: Vec<_> = FORCES.iter().filter(|(_, from, weight)| *from <= day && *weight <= budget).collect();
    (!known.is_empty()).then(|| known[rng.gen_range(0..known.len())]).map(|(k, _, w)| (*k, *w))
}

/// Créatures envoyées ce jour-là.
fn wave(day: u32, rng: &mut impl Rng) -> Vec<HostileKind> {
    let (mut left, mut wave) = (strength(day), Vec::new());
    while let Some((kind, weight)) = pick(day, left, rng).filter(|_| wave.len() < MOST_CREATURES) {
        left -= weight;
        wave.push(kind);
    }
    wave
}

fn nearest_nest(nests: &Query<(&AlienNest, &Transform)>) -> Option<Vec3> {
    nests
        .iter()
        .filter(|(n, _)| n.alive)
        .map(|(_, t)| t.translation)
        .min_by(|a, b| a.length().total_cmp(&b.length()))
}

fn count_down(mut commands: Commands, time: Res<Time>, mut state: ResMut<ColonyState>, nests: Query<(&AlienNest, &Transform)>) {
    if state.paused {
        return;
    }
    let hours = time.delta_secs() * state.speed / crate::state::HOUR;
    state.resonance = (state.resonance - hours * 0.4).clamp(0.0, 100.0);
    let Some(nest) = nearest_nest(&nests) else {
        if state.attack.announced {
            state.attack.announced = false;
            state.log("Plus un nid actif : l'attaque n'aura pas lieu.");
        }
        return;
    };
    // Une fois annoncée, l'heure ne change plus
    let haste = if state.resonance >= NOISY && !state.attack.announced { NOISY_HASTE } else { 1.0 };
    state.attack.hours -= hours * haste;
    if state.attack.hours <= 0.0 {
        let mut rng = rand::thread_rng();
        let wave = wave(state.day, &mut rng);
        for kind in &wave {
            spawn_hostile(&mut commands, *kind, nest);
        }
        state.attack = NextAttack { hours: rng.gen_range(BETWEEN_ATTACKS), announced: false };
        state.log(format!("ATTAQUE : {} creature(s) sortent du nid !", wave.len()));
    } else if state.attack.hours <= WARNING_HOURS && !state.attack.announced {
        state.attack.announced = true;
        state.log(format!("Le nid le plus proche s'agite : ATTAQUE dans {WARNING_HOURS:.0}h !"));
    }
}

/// Assauts provoqués par un événement : monolithe activé, balise forcée.
fn send_creatures(
    mut commands: Commands,
    mut state: ResMut<ColonyState>,
    mut raids: EventReader<TriggerRaidEvent>,
    nests: Query<(&AlienNest, &Transform)>,
) {
    let Some(nest) = nearest_nest(&nests) else {
        raids.clear();
        return;
    };
    let mut rng = rand::thread_rng();
    for raid in raids.read() {
        for _ in 0..raid.size {
            if let Some((kind, _)) = pick(state.day, f32::MAX, &mut rng) {
                spawn_hostile(&mut commands, kind, nest);
            }
        }
        state.log(format!("{} : {} creatures sortent du nid !", raid.label, raid.size));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn attacks_start_small_and_grow_with_the_days() {
        let mut rng = rand::thread_rng();
        assert_eq!(wave(3, &mut rng), [HostileKind::Skitter; 2]);
        let mut weight = |day: u32| {
            let w = wave(day, &mut rng);
            assert!(w.iter().all(|k| FORCES.iter().any(|(f, from, _)| f == k && *from <= day)) && w.len() <= MOST_CREATURES);
            w.iter().map(|k| FORCES.iter().find(|(f, ..)| f == k).unwrap().2).sum::<f32>()
        };
        let sizes = [3, 6, 10, 15, 20].map(&mut weight);
        assert!(sizes.windows(2).all(|w| w[0] < w[1]), "{sizes:?}");
        assert!(wave(200, &mut rand::thread_rng()).len() <= MOST_CREATURES);
    }
}
