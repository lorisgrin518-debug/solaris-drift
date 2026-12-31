use bevy::prelude::*;
use rand::Rng;

use crate::buildings::{BuildStatus, Building};
use crate::colonists::Colonist;
use crate::map::MapLayout;
use crate::research::Species;
use crate::session::NewGameSet;
use crate::state::{
    ground_pos, height_at, AppScreen, BuildingType, ColonyState, DamageBuildingEvent,
    SpawnVfxEvent, TriggerRaidEvent,
};
use crate::world::AlienNest;

pub struct FaunaPlugin;

impl Plugin for FaunaPlugin {
    fn build(&self, app: &mut App) {
        app.add_event::<AcidSpit>().add_systems(PostStartup, spawn_peaceful_herds)
            .add_systems(OnExit(AppScreen::MainMenu), spawn_peaceful_herds.in_set(NewGameSet::Spawn))
            .add_systems(
                Update,
                (update_resonance_and_raids, update_hostiles, update_turrets, update_peaceful, renew_herds, age_carcasses)
                    .run_if(in_state(AppScreen::Playing)),
            );
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, serde::Serialize, serde::Deserialize)]
pub enum HostileKind {
    Skitter,
    Spitter,
    Burrower,
    Wasp,
    Brute,
    Golem,
}

impl HostileKind {
    pub fn species(self) -> Species {
        match self {
            Self::Skitter => Species::Skitter,
            Self::Spitter => Species::Spitter,
            Self::Burrower => Species::Burrower,
            Self::Wasp => Species::Wasp,
            Self::Brute => Species::Brute,
            Self::Golem => Species::Golem,
        }
    }
}

#[derive(Component)]
pub struct HostileCreature {
    pub kind: HostileKind,
    pub hp: f32,
    pub speed: f32,
    pub dmg: f32,
    pub attack_cd: f32,
}

#[derive(Component)]
pub struct PeacefulAnimal {
    pub species: Species,
    pub tamed: bool,
    pub hunted: bool,
    pub hp: f32,
    wander: Vec3,
    speed: f32,
    /// Secondes de fuite restantes après un tir.
    scared: f32,
    /// Secondes de pause restantes, pour brouter.
    pause: f32,
}

/// Dépouille d'un animal ou d'une créature abattue : elle tombe, reste un moment, puis s'enfonce dans le sable.
#[derive(Component, Default)]
pub struct Carcass {
    pub age: f32,
}

/// Secondes avant que la dépouille ne s'enfonce, puis ne disparaisse.
pub const CARCASS_SINKS: f32 = 6.0;
const CARCASS_GONE: f32 = 9.0;

/// L'animal ou la créature cesse aussitôt de compter ; seul son corps reste.
pub fn bring_down(commands: &mut Commands, body: Entity) {
    commands.entity(body).remove::<(PeacefulAnimal, HostileCreature)>().insert(Carcass::default());
}

fn age_carcasses(mut commands: Commands, time: Res<Time>, state: Res<ColonyState>, mut q: Query<(Entity, &mut Carcass)>) {
    if state.paused {
        return;
    }
    for (e, mut c) in &mut q {
        c.age += time.delta_secs() * state.speed;
        if c.age > CARCASS_GONE {
            commands.entity(e).despawn_recursive();
        }
    }
}

/// Nombre d'animaux, sauvages ou apprivoisés, que le désert maintient autour du camp.
const HERD_SIZE: usize = 4;
/// Heures avant qu'un nouvel animal ne remplace un disparu.
const HERD_RETURN_HOURS: f32 = 30.0;
/// Les animaux ne sortent pas de cette zone.
const HERD_RANGE: f32 = 80.0;

impl PeacefulAnimal {
    pub fn new(species: Species, pos: Vec3) -> Self {
        let (hp, speed) = match species {
            Species::Fennec => (40.0, 4.8),
            Species::Carapace => (75.0, 1.3),
            _ => (95.0, 2.4),
        };
        Self { species, tamed: false, hunted: false, hp, wander: pos, speed, scared: 0.0, pause: 0.0 }
    }

    pub fn meat(&self) -> f32 {
        match self.species {
            Species::Fennec => 6.0,
            Species::Carapace => 10.0,
            _ => 16.0,
        }
    }

    /// Marque ou démarque l'animal pour la chasse. Renvoie le message à afficher.
    pub fn toggle_hunt(&mut self) -> &'static str {
        if self.tamed {
            return "Cet animal est apprivoise : on ne le chasse pas.";
        }
        self.hunted = !self.hunted;
        if self.hunted { "Animal marque pour la chasse." } else { "Chasse annulee." }
    }

    /// Touché, l'animal s'enfuit à l'opposé du tireur.
    pub fn hit(&mut self, damage: f32, pos: Vec3, from: Vec3) {
        self.hp -= damage;
        self.scared = 3.0;
        self.pause = 0.0;
        let away = pos + (pos - from).with_y(0.0).normalize_or_zero() * 16.0;
        let clamp = |v: f32| v.clamp(-HERD_RANGE, HERD_RANGE);
        self.wander = ground_pos(clamp(away.x), clamp(away.z), 0.0);
    }
}

fn spawn_peaceful_herds(
    mut commands: Commands,
    layout: Res<MapLayout>,
) {
    let herds = [Species::Dromacristal, Species::Dromacristal, Species::Fennec, Species::Carapace];
    for (species, p) in herds.into_iter().zip(layout.herds) {
        spawn_animal(&mut commands, species, p);
    }
}

pub fn spawn_animal(
    commands: &mut Commands,
    species: Species,
    at: Vec2,
) -> Entity {
    let pos = ground_pos(at.x, at.y, 0.0);
    commands
        .spawn((PeacefulAnimal::new(species, pos), Transform::from_translation(pos), Visibility::default()))
        .id()
}

/// Un animal chassé finit par être remplacé : le gibier ne s'épuise pas définitivement.
fn renew_herds(
    mut commands: Commands,
    time: Res<Time>,
    mut state: ResMut<ColonyState>,
    animals: Query<(), With<PeacefulAnimal>>,
) {
    if state.paused || animals.iter().count() >= HERD_SIZE {
        return;
    }
    state.herd_timer += time.delta_secs() * state.speed / 10.0;
    if state.herd_timer < HERD_RETURN_HOURS {
        return;
    }
    state.herd_timer = 0.0;
    let mut rng = rand::thread_rng();
    let species = [Species::Dromacristal, Species::Fennec, Species::Carapace][rng.gen_range(0..3)];
    let at = Vec2::from_angle(rng.gen_range(0.0..std::f32::consts::TAU)) * 65.0;
    spawn_animal(&mut commands, species, at);
    let name = state.research.name_of(species);
    state.log(format!("Un nouvel animal approche : {name}."));
}

pub fn spawn_hostile(commands: &mut Commands, kind: HostileKind, origin: Vec3) -> Entity {
    let (hp, speed, dmg) = match kind {
        HostileKind::Skitter => (35.0, 4.4, 5.0),
        HostileKind::Spitter => (45.0, 3.2, 9.0),
        HostileKind::Burrower => (65.0, 3.6, 11.0),
        HostileKind::Wasp => (32.0, 5.8, 7.0),
        HostileKind::Brute => (130.0, 2.2, 16.0),
        HostileKind::Golem => (190.0, 1.7, 18.0),
    };
    let mut rng = rand::thread_rng();
    let p = ground_pos(origin.x + rng.gen_range(-4.0..4.0), origin.z + rng.gen_range(-4.0..4.0), hover(kind));
    commands
        .spawn((HostileCreature { kind, hp, speed, dmg, attack_cd: 0.0 }, Transform::from_translation(p), Visibility::default()))
        .id()
}

/// Altitude de vol de la guêpe solaire.
pub const WASP_HEIGHT: f32 = 1.9;

/// Jet d'acide du cracheur, de sa gueule à sa cible.
#[derive(Event)]
pub struct AcidSpit {
    pub from: Vec3,
    pub to: Vec3,
}

fn mouth(tr: &Transform) -> Vec3 {
    tr.translation + Vec3::Y * 1.75 + tr.forward() * 0.7
}

fn hover(kind: HostileKind) -> f32 {
    if kind == HostileKind::Wasp { WASP_HEIGHT } else { 0.0 }
}

/// Tourne en douceur vers une cible, sans se pencher.
fn face(tr: &mut Transform, target: Vec3, dt: f32) {
    let dir = (target - tr.translation).with_y(0.0);
    if dir.length() > 0.1 {
        let heading = Transform::default().looking_to(dir, Vec3::Y).rotation;
        tr.rotation = tr.rotation.slerp(heading, (dt * 5.0).min(1.0));
    }
}

fn update_resonance_and_raids(
    mut commands: Commands,
    time: Res<Time>,
    mut state: ResMut<ColonyState>,
    mut raid_evs: EventReader<TriggerRaidEvent>,
    nests: Query<(&AlienNest, &Transform)>,
) {
    let dt = if state.paused { 0.0 } else { time.delta_secs() * state.speed };
    if dt > 0.0 {
        state.resonance = (state.resonance - dt / 10.0 * 0.4).clamp(0.0, 100.0);
    }

    let closest_nest = nests
        .iter()
        .filter(|(n, _)| n.alive)
        .min_by(|(_, a), (_, b)| a.translation.length().total_cmp(&b.translation.length()))
        .map(|(_, t)| t.translation);

    let Some(nest_pos) = closest_nest else { return };
    let mut rng = rand::thread_rng();
    let pool = [
        HostileKind::Skitter, HostileKind::Spitter, HostileKind::Burrower,
        HostileKind::Wasp, HostileKind::Brute, HostileKind::Golem,
    ];

    let mut trigger_size: Option<(usize, String)> = None;
    for ev in raid_evs.read() {
        trigger_size = Some((ev.size, ev.label.clone()));
    }
    if state.resonance >= 75.0 && trigger_size.is_none() {
        state.resonance -= 38.0;
        trigger_size = Some((3 + state.day as usize, "ASSAUT DE RESONANCE".into()));
    }

    if let Some((count, label)) = trigger_size {
        for _ in 0..count {
            let kind = pool[rng.gen_range(0..pool.len())];
            spawn_hostile(&mut commands, kind, nest_pos);
        }
        state.log(format!("{label} : {count} creatures sortent du nid !"));
    }
}

fn update_hostiles(
    time: Res<Time>,
    mut state: ResMut<ColonyState>,
    mut dmg_ev: EventWriter<DamageBuildingEvent>,
    mut vfx_ev: EventWriter<SpawnVfxEvent>,
    mut spits: EventWriter<AcidSpit>,
    mut hostiles: Query<(&mut HostileCreature, &mut Transform)>,
    buildings: Query<(Entity, &Building, &Transform), Without<HostileCreature>>,
    mut colonists: Query<(&mut Colonist, &Transform), (Without<HostileCreature>, Without<Building>)>,
) {
    let dt = if state.paused { 0.0 } else { time.delta_secs() * state.speed };
    if dt <= 0.0 { return; }
    let mut rng = rand::thread_rng();

    for (mut h, mut tr) in &mut hostiles {
        h.attack_cd = (h.attack_cd - dt).max(0.0);

        // Si un colon est tout proche (< 4.2m), la créature peut l'attaquer
        if h.attack_cd <= 0.0 {
            if let Some((mut col, ctr)) = colonists
                .iter_mut()
                .find(|(c, ctr)| c.is_present() && ctr.translation.distance(tr.translation) < 4.2)
            {
                let dmg = h.dmg * col.armor.dmg_mult() * col.mods().damage_taken;
                col.health = (col.health - dmg).max(0.0);
                if rng.gen_bool(0.28) && !col.injured {
                    col.injured = true;
                    state.log(format!("{} a ete blesse(e) ! Utilisez un Kit medical.", col.name));
                }
                vfx_ev.send(SpawnVfxEvent::Spark {
                    pos: ctr.translation + Vec3::Y * 1.1,
                    color: Color::srgb(1.0, 0.25, 0.15),
                });
                h.attack_cd = 1.35;
                // Elle fait face d'un coup à sa proie
                face(&mut tr, ctr.translation, 1.0);
                if h.kind == HostileKind::Spitter {
                    spits.send(AcidSpit { from: mouth(&tr), to: ctr.translation + Vec3::Y * 1.1 });
                }
                continue;
            }
        }

        let target = buildings
            .iter()
            .filter(|(_, b, _)| b.status != BuildStatus::Ruined)
            .min_by(|(_, _, a), (_, _, b)| {
                a.translation.distance(tr.translation).total_cmp(&b.translation.distance(tr.translation))
            });
        let Some((b_ent, _, b_tr)) = target else { continue };
        let diff = (b_tr.translation - tr.translation).with_y(0.0);
        let dist = diff.length();
        if h.attack_cd <= 0.0 || dist > 4.2 {
            face(&mut tr, b_tr.translation, dt);
        }
        let reach = if h.kind == HostileKind::Spitter { 10.5 } else { 2.3 };
        if dist > reach {
            let d = diff / dist;
            tr.translation += d * (h.speed * dt * 0.5).min(dist);
            tr.translation.y = height_at(tr.translation.x, tr.translation.z) + hover(h.kind);
        } else if h.attack_cd <= 0.0 {
            dmg_ev.send(DamageBuildingEvent { target: b_ent, amount: h.dmg, from: tr.translation });
            let hit = b_tr.translation + Vec3::Y;
            if h.kind == HostileKind::Spitter {
                spits.send(AcidSpit { from: mouth(&tr), to: hit });
            } else {
                vfx_ev.send(SpawnVfxEvent::Spark { pos: hit, color: Color::srgb(1.0, 0.65, 0.2) });
            }
            h.attack_cd = 1.25;
        }
    }
}

fn update_turrets(
    mut commands: Commands,
    time: Res<Time>,
    mut state: ResMut<ColonyState>,
    mut vfx_ev: EventWriter<SpawnVfxEvent>,
    mut buildings: Query<(&mut Building, &Transform)>,
    mut hostiles: Query<(Entity, &mut HostileCreature, &Transform), Without<Building>>,
) {
    let dt = if state.paused { 0.0 } else { time.delta_secs() * state.speed };
    if dt <= 0.0 { return; }

    for (mut b, b_tr) in &mut buildings {
        if b.kind != BuildingType::Turret { continue; }
        let e = b.efficiency();
        b.turret_cd = (b.turret_cd - dt).max(0.0);
        if e <= 0.0 || b.turret_cd > 0.0 { continue; }
        if let Some((h_ent, mut h, htr)) = hostiles
            .iter_mut()
            .find(|(_, h, htr)| h.hp > 0.0 && htr.translation.distance(b_tr.translation) < 20.0)
        {
            h.hp -= 15.0 * e * state.research.damage_against(h.kind.species());
            b.turret_cd = 1.25 / e.max(0.35);
            vfx_ev.send(SpawnVfxEvent::Laser {
                from: b_tr.translation + Vec3::Y * 2.1,
                to: htr.translation + Vec3::Y * 0.7,
                color: Color::srgb(1.0, 0.55, 0.12),
            });
            vfx_ev.send(SpawnVfxEvent::Spark {
                pos: htr.translation + Vec3::Y * 0.7,
                color: Color::srgb(1.0, 0.75, 0.25),
            });
            if h.hp <= 0.0 {
                state.record_kill(h.kind.species());
                state.crystal += 2.5;
                bring_down(&mut commands, h_ent);
            }
        }
    }
}

fn update_peaceful(
    time: Res<Time>,
    mut state: ResMut<ColonyState>,
    mut q: Query<(&mut PeacefulAnimal, &mut Transform)>,
) {
    let dt = if state.paused { 0.0 } else { time.delta_secs() * state.speed };
    if dt <= 0.0 { return; }
    let mut rng = rand::thread_rng();
    for (mut a, mut tr) in &mut q {
        if a.tamed {
            // Les animaux apprivoisés produisent des ressources près du camp
            state.food += 0.5 * dt / 10.0 * state.research.tamed_yield(a.species);
        }
        if tr.translation.distance(a.wander) < 1.5 {
            let (nx, nz) = if a.tamed {
                (rng.gen_range(-14.0..14.0), rng.gen_range(-14.0..14.0))
            } else {
                (
                    (tr.translation.x + rng.gen_range(-24.0..24.0)).clamp(-HERD_RANGE, HERD_RANGE),
                    (tr.translation.z + rng.gen_range(-24.0..24.0)).clamp(-HERD_RANGE, HERD_RANGE),
                )
            };
            a.wander = ground_pos(nx, nz, 0.0);
            a.pause = if a.scared > 0.0 { 0.0 } else { rng.gen_range(2.0..9.0) };
        }
        if a.pause > 0.0 {
            a.pause -= dt;
            continue;
        }
        a.scared = (a.scared - dt).max(0.0);
        let pace = if a.scared > 0.0 { 0.7 } else { 0.4 };
        let dir = (a.wander - tr.translation).with_y(0.0);
        let d = dir.length();
        if d > 0.2 {
            tr.translation += (dir / d) * (a.speed * pace * dt).min(d);
            tr.translation.y = height_at(tr.translation.x, tr.translation.z);
            let heading = Transform::default().looking_to(dir, Vec3::Y).rotation;
            tr.rotation = tr.rotation.slerp(heading, (dt * 4.0).min(1.0));
        }
    }
}
