//! Expéditions hors de la carte : une équipe part, rapporte du butin et retrouve parfois un survivant.
use bevy::prelude::*;
use rand::Rng;

use crate::colonists::{profiles, spawn_colonist, Away, Colonist};
use crate::mood::Cause;
use crate::skills::{Skill, Trait};
use crate::industry::find_cpu;
use crate::state::{ground_pos, AppScreen, ColonyState};

pub struct ExpeditionPlugin;

impl Plugin for ExpeditionPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(Update, (advance_expeditions, hide_travellers).chain().run_if(in_state(AppScreen::Playing)));
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default, serde::Serialize, serde::Deserialize)]
pub enum Destination {
    #[default]
    Wreck,
    Canyon,
    Oasis,
    Ruins,
    Signal,
}

/// Butin de base, avant l'effet de l'équipe.
#[derive(Clone, Copy, Default, Debug)]
struct Loot {
    scrap: f32,
    stone: f32,
    crystal: f32,
    water: f32,
    food: f32,
    science: f32,
    meds: f32,
    cpu: f32,
}

impl Destination {
    pub const ALL: [Self; 5] = [Self::Wreck, Self::Canyon, Self::Oasis, Self::Ruins, Self::Signal];

    pub fn name(self) -> &'static str {
        match self {
            Self::Wreck => "Epave dans les dunes",
            Self::Canyon => "Canyon de verre",
            Self::Oasis => "Oasis cachee",
            Self::Ruins => "Ruines enfouies",
            Self::Signal => "Signal de detresse",
        }
    }

    pub fn promise(self) -> &'static str {
        match self {
            Self::Wreck => "Ferraille et kits medicaux",
            Self::Canyon => "Cristal et roche",
            Self::Oasis => "Eau et rations",
            Self::Ruins => "Science et cristal",
            Self::Signal => "Quelqu'un appelle a l'aide",
        }
    }

    pub fn hours(self) -> f32 {
        match self {
            Self::Wreck => 10.0,
            Self::Oasis | Self::Signal => 12.0,
            Self::Canyon => 14.0,
            Self::Ruins => 18.0,
        }
    }

    /// Compétence qui augmente le butin.
    pub fn skill(self) -> Skill {
        match self {
            Self::Wreck | Self::Canyon => Skill::Mining,
            Self::Oasis => Skill::Botany,
            Self::Ruins => Skill::Science,
            Self::Signal => Skill::Medicine,
        }
    }

    /// Rations et eau emportées par chaque membre de l'équipe.
    pub fn provisions(self) -> f32 {
        (self.hours() / 3.0).ceil()
    }

    fn danger(self) -> f32 {
        match self {
            Self::Oasis => 0.12,
            Self::Wreck => 0.18,
            Self::Signal => 0.22,
            Self::Canyon => 0.28,
            Self::Ruins => 0.38,
        }
    }

    fn loot(self) -> Loot {
        let none = Loot::default();
        match self {
            Self::Wreck => Loot { scrap: 40.0, meds: 1.0, cpu: 1.0, ..none },
            Self::Canyon => Loot { crystal: 26.0, stone: 25.0, ..none },
            Self::Oasis => Loot { water: 40.0, food: 30.0, ..none },
            Self::Ruins => Loot { science: 35.0, crystal: 8.0, ..none },
            Self::Signal => Loot { scrap: 8.0, ..none },
        }
    }

    /// Point de départ et de retour, au bord de la zone du camp.
    fn trailhead(self) -> Vec3 {
        let a = 0.7 + self as usize as f32 * 1.26;
        ground_pos(a.cos() * 38.0, a.sin() * 38.0, 0.0)
    }
}

pub const TEAM_MAX: usize = 3;
/// Un site fouillé ne redevient intéressant qu'après ce délai.
const SITE_REST_HOURS: f32 = 60.0;
const FIRST_SIGNAL_HOURS: f32 = 30.0;
const SIGNAL_EVERY_HOURS: f32 = 72.0;
const SIGNAL_LASTS_HOURS: f32 = 60.0;

#[derive(Clone, serde::Serialize, serde::Deserialize)]
pub struct Trip {
    pub dest: Destination,
    /// Remise en place par la sauvegarde.
    #[serde(skip)]
    pub team: Vec<Entity>,
    pub left: f32,
}

#[derive(PartialEq, Debug)]
enum SignalEvent {
    Heard,
    Lost,
}

#[derive(Clone, serde::Serialize, serde::Deserialize)]
pub struct Expeditions {
    pub trip: Option<Trip>,
    pub report: Option<String>,
    /// Heures avant que chaque site mérite une nouvelle visite.
    rest: [f32; Destination::ALL.len()],
    /// Heures restantes pour répondre au signal en cours.
    signal: Option<f32>,
    next_signal: f32,
    /// Survivants encore perdus dans le désert (indices dans `profiles`).
    lost: Vec<usize>,
}

impl Default for Expeditions {
    fn default() -> Self {
        Self {
            trip: None,
            report: None,
            rest: [0.0; Destination::ALL.len()],
            signal: None,
            next_signal: FIRST_SIGNAL_HOURS,
            lost: vec![4, 5, 6, 7],
        }
    }
}

impl Expeditions {
    pub fn is_ready(&self, dest: Destination) -> bool {
        if dest == Destination::Signal { self.signal.is_some() } else { self.rest[dest as usize] <= 0.0 }
    }

    /// Heures avant la réouverture d'un site, ou avant que le signal s'éteigne.
    pub fn hours_left(&self, dest: Destination) -> f32 {
        if dest == Destination::Signal { self.signal.unwrap_or(0.0) } else { self.rest[dest as usize] }
    }

    fn tick(&mut self, hours: f32) -> Option<SignalEvent> {
        for r in &mut self.rest {
            *r = (*r - hours).max(0.0);
        }
        if let Some(left) = &mut self.signal {
            *left -= hours;
            if *left > 0.0 {
                return None;
            }
            self.signal = None;
            self.next_signal = SIGNAL_EVERY_HOURS;
            // Une autre personne appellera la prochaine fois
            self.lost.rotate_left(1);
            return Some(SignalEvent::Lost);
        }
        let answering = self.trip.as_ref().is_some_and(|t| t.dest == Destination::Signal);
        if self.lost.is_empty() || answering {
            return None;
        }
        self.next_signal -= hours;
        (self.next_signal <= 0.0).then(|| {
            self.signal = Some(SIGNAL_LASTS_HOURS);
            SignalEvent::Heard
        })
    }
}

/// Multiplicateur de butin et risque de blessure de chaque membre.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Forecast {
    pub yields: f32,
    pub risk: f32,
}

pub fn forecast(dest: Destination, team: &[&Colonist]) -> Forecast {
    let best = |skill: Skill| team.iter().map(|c| c.skills.level(skill) as f32).fold(0.0, f32::max);
    let fight = team
        .iter()
        .map(|c| c.skills.level(Skill::Combat) as f32 * if c.traits.contains(&Trait::Pacifist) { 0.5 } else { 1.0 })
        .fold(0.0, f32::max);
    let (size, safety) = match team.len() {
        0 => (0.0, 1.0),
        1 => (1.0, 1.0),
        2 => (1.4, 0.75),
        _ => (1.7, 0.55),
    };
    Forecast {
        yields: (0.6 + 0.06 * best(dest.skill())) * size,
        risk: (dest.danger() * (1.0 - 0.06 * fight) * safety).max(0.02),
    }
}

/// Raison pour laquelle un colon ne peut pas partir.
pub fn unfit(c: &Colonist) -> Option<&'static str> {
    if !c.is_alive() {
        Some("Decede")
    } else if c.away != Away::Here {
        Some("En route")
    } else if c.mood.crisis().is_some() {
        Some("En crise")
    } else if c.body.is_ill() {
        Some("Blesse ou malade")
    } else if c.health < 40.0 {
        Some("Trop faible")
    } else {
        None
    }
}

pub fn launch(
    state: &mut ColonyState,
    colonists: &mut Query<(Entity, &mut Colonist)>,
    dest: Destination,
    team: &[Entity],
) -> Result<(), &'static str> {
    if state.expeditions.trip.is_some() {
        return Err("Une expedition est deja en route.");
    }
    if !state.expeditions.is_ready(dest) {
        return Err("Ce lieu n'a plus rien a offrir pour le moment.");
    }
    if team.is_empty() || team.len() > TEAM_MAX {
        return Err("Choisissez de 1 a 3 colons.");
    }
    if team.iter().any(|e| colonists.get(*e).map_or(true, |(_, c)| unfit(c).is_some())) {
        return Err("Un membre de l'equipe ne peut pas partir.");
    }
    if !colonists.iter().any(|(e, c)| c.is_present() && !team.contains(&e)) {
        return Err("Quelqu'un doit rester au camp.");
    }
    let cost = dest.provisions() * team.len() as f32;
    if state.food < cost || state.water < cost {
        return Err("Pas assez de rations ou d'eau pour le voyage.");
    }
    state.food -= cost;
    state.water -= cost;
    let mut names = Vec::new();
    for e in team {
        if let Ok((_, mut c)) = colonists.get_mut(*e) {
            c.depart(dest.trailhead());
            names.push(c.name);
        }
    }
    state.log(format!("Expedition vers {} : {}.", dest.name(), names.join(", ")));
    if dest == Destination::Signal {
        state.expeditions.signal = None;
    }
    state.expeditions.trip = Some(Trip { dest, team: team.to_vec(), left: dest.hours() });
    Ok(())
}

fn advance_expeditions(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    time: Res<Time>,
    mut state: ResMut<ColonyState>,
    mut colonists: Query<(&mut Colonist, &mut Transform)>,
) {
    let hours = if state.paused { 0.0 } else { time.delta_secs() * state.speed / crate::state::HOUR };
    if hours <= 0.0 {
        return;
    }
    match state.expeditions.tick(hours) {
        Some(SignalEvent::Heard) => state.log("SIGNAL DE DETRESSE capte ! Envoyez une expedition."),
        Some(SignalEvent::Lost) => state.log("Le signal de detresse s'est eteint."),
        None => {}
    }
    let Some(mut trip) = state.expeditions.trip.take() else { return };
    trip.left -= hours;
    if trip.left > 0.0 {
        state.expeditions.trip = Some(trip);
        return;
    }

    let dest = trip.dest;
    let team: Vec<Entity> = trip.team.into_iter().filter(|e| colonists.get(*e).is_ok_and(|(c, _)| c.is_alive())).collect();
    if dest == Destination::Signal {
        state.expeditions.next_signal = SIGNAL_EVERY_HOURS;
    } else if !team.is_empty() {
        state.expeditions.rest[dest as usize] = SITE_REST_HOURS;
    }
    if team.is_empty() {
        state.log("L'expedition a ete perdue avant d'arriver.");
        return;
    }
    let members: Vec<&Colonist> = team.iter().filter_map(|e| colonists.get(*e).ok().map(|(c, _)| c)).collect();
    let odds = forecast(dest, &members);

    let mut found = bring_back(&mut state, dest.loot(), odds.yields);
    let mut rng = rand::thread_rng();
    let mut hurt = Vec::new();
    for (i, e) in team.iter().enumerate() {
        let Ok((mut c, mut tr)) = colonists.get_mut(*e) else { continue };
        if rng.gen_bool(odds.risk as f64) {
            let damage = rng.gen_range(30.0..55.0) * c.armor.dmg_mult() * c.mods().damage_taken;
            c.health = (c.health - damage).max(10.0);
            c.body.catch(crate::health::Ailment::Wound);
            hurt.push(c.name);
        }
        c.come_back(dest.hours());
        if c.skills.can(dest.skill()) {
            c.practice(dest.skill(), dest.hours(), &mut state);
        }
        c.mood.remember(Cause::Adventure);
        let gate = dest.trailhead();
        tr.translation = ground_pos(gate.x + i as f32 * 1.5, gate.z, 0.0);
    }
    if dest == Destination::Signal && !state.expeditions.lost.is_empty() {
        let id = state.expeditions.lost.remove(0);
        let profile = profiles().swap_remove(id);
        let name = profile.name;
        let gate = dest.trailhead();
        let post = ground_pos((id as f32 * 1.57).cos() * 5.0, (id as f32 * 1.57).sin() * 5.0 - 2.5, 0.0);
        let pos = ground_pos(gate.x - 1.5, gate.z, 0.0);
        let e = spawn_colonist(&mut commands, &mut meshes, &mut materials, profile, id, pos);
        commands.entity(e).entry::<Colonist>().and_modify(move |mut c| {
            c.post = post;
            c.away = Away::Returning;
            (c.health, c.food, c.water, c.rest) = (60.0, 40.0, 40.0, 45.0);
        });
        found.push(format!("{name} rejoint la colonie"));
    }
    let mut report = format!("{} : {}", dest.name(), found.join(", "));
    if !hurt.is_empty() {
        report += &format!(". Blesse(s) : {}", hurt.join(", "));
    }
    state.log(format!("Retour d'expedition - {report}."));
    state.expeditions.report = Some(report);
}

/// Ajoute le butin aux réserves et le décrit.
fn bring_back(state: &mut ColonyState, loot: Loot, yields: f32) -> Vec<String> {
    let mut found = Vec::new();
    let mut add = |stock: &mut f32, amount: f32, name: &str| {
        let n = (amount * yields).round();
        if n > 0.0 {
            *stock += n;
            found.push(format!("+{n:.0} {name}"));
        }
    };
    add(&mut state.scrap, loot.scrap, "Ferraille");
    add(&mut state.stone, loot.stone, "Roche");
    add(&mut state.crystal, loot.crystal, "Cristal");
    add(&mut state.water, loot.water, "Eau");
    add(&mut state.food, loot.food, "Rations");
    add(&mut state.science, loot.science, "Science");
    let mut kits = 0.0;
    add(&mut kits, loot.meds, "Kit medical");
    let mut cpus = 0.0;
    add(&mut cpus, loot.cpu, "Processeur");
    state.meds += kits as u32;
    find_cpu(state, cpus as u32);
    found
}

/// Les voyageurs ne sont plus visibles sur la carte.
fn hide_travellers(mut colonists: Query<(&Colonist, &mut Visibility)>) {
    for (c, mut vis) in &mut colonists {
        vis.set_if_neq(if c.away == Away::Gone { Visibility::Hidden } else { Visibility::Inherited });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::skills::{Interest, Skills};

    #[test]
    fn skill_and_numbers_improve_the_odds() {
        let novice = Colonist::new("A", "A", Vec3::ZERO);
        let mut expert = Colonist::new("B", "B", Vec3::ZERO);
        expert.skills = Skills::new([9; 7], [Interest::Neutral; 7]);
        for dest in Destination::ALL {
            let (one, best, two) = (forecast(dest, &[&novice]), forecast(dest, &[&expert]), forecast(dest, &[&novice, &expert]));
            assert!(best.yields > one.yields && best.risk < one.risk);
            assert!(two.yields > best.yields && two.risk < best.risk);
        }
    }

    #[test]
    fn a_signal_comes_fades_and_another_survivor_calls_later() {
        let mut e = Expeditions::default();
        assert!(!e.is_ready(Destination::Signal));
        assert_eq!(e.tick(29.0), None);
        assert_eq!(e.tick(2.0), Some(SignalEvent::Heard));
        assert!(e.is_ready(Destination::Signal));
        assert_eq!(e.tick(59.0), None);
        assert_eq!(e.tick(2.0), Some(SignalEvent::Lost));
        assert_eq!(e.lost, [5, 6, 7, 4]);
        assert_eq!(e.tick(73.0), Some(SignalEvent::Heard));
        // Tout le monde a été retrouvé : plus aucun signal
        (e.signal, e.next_signal) = (None, 0.0);
        e.lost.clear();
        assert_eq!(e.tick(500.0), None);
    }
}
