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
use crate::world::{AlienNest, SharedMaterials};

pub struct FaunaPlugin;

impl Plugin for FaunaPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(PostStartup, spawn_peaceful_herds)
            .add_systems(OnExit(AppScreen::MainMenu), spawn_peaceful_herds.in_set(NewGameSet::Spawn))
            .add_systems(
                Update,
                (update_resonance_and_raids, update_hostiles, update_turrets, update_peaceful, renew_herds)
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
        Self { species, tamed: false, hunted: false, hp, wander: pos, speed, scared: 0.0 }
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
        let away = pos + (pos - from).with_y(0.0).normalize_or_zero() * 16.0;
        let clamp = |v: f32| v.clamp(-HERD_RANGE, HERD_RANGE);
        self.wander = ground_pos(clamp(away.x), clamp(away.z), 0.0);
    }
}

fn spawn_peaceful_herds(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    shared: Res<SharedMaterials>,
    layout: Res<MapLayout>,
) {
    let herds = [Species::Dromacristal, Species::Dromacristal, Species::Fennec, Species::Carapace];
    for (species, p) in herds.into_iter().zip(layout.herds) {
        spawn_animal(&mut commands, &mut meshes, &mut materials, &shared, species, p);
    }
}

pub fn spawn_animal(
    commands: &mut Commands,
    meshes: &mut Assets<Mesh>,
    materials: &mut Assets<StandardMaterial>,
    shared: &SharedMaterials,
    species: Species,
    at: Vec2,
) -> Entity {
    let (color, scale) = match species {
        Species::Fennec => (Color::srgb(0.91, 0.59, 0.25), 0.5),
        Species::Carapace => (Color::srgb(0.31, 0.53, 0.47), 0.8),
        _ => (Color::srgb(0.83, 0.64, 0.42), 0.9),
    };
    let mat = materials.add(StandardMaterial { base_color: color, ..default() });
    let pos = ground_pos(at.x, at.y, 0.0);
    commands
        .spawn((PeacefulAnimal::new(species, pos), Transform::from_translation(pos), Visibility::default()))
        .with_children(|ch| {
            ch.spawn((
                Mesh3d(meshes.add(Cuboid::new(scale, scale * 0.7, scale * 1.5))),
                MeshMaterial3d(mat.clone()),
                Transform::from_xyz(0.0, scale * 0.75, 0.0),
            ));
            for (lx, lz) in [(-0.35, 0.45), (0.35, 0.45), (-0.35, -0.45), (0.35, -0.45)] {
                ch.spawn((
                    Mesh3d(meshes.add(Cylinder::new(scale * 0.1, scale * 0.65))),
                    MeshMaterial3d(mat.clone()),
                    Transform::from_xyz(lx * scale, scale * 0.32, lz * scale),
                ));
            }
            ch.spawn((
                Mesh3d(meshes.add(Sphere::new(scale * 0.32))),
                MeshMaterial3d(shared.crystal.clone()),
                Transform::from_xyz(0.0, scale * 1.2, 0.0),
            ));
        })
        .id()
}

/// Un animal chassé finit par être remplacé : le gibier ne s'épuise pas définitivement.
fn renew_herds(
    mut commands: Commands,
    time: Res<Time>,
    mut state: ResMut<ColonyState>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    shared: Res<SharedMaterials>,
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
    spawn_animal(&mut commands, &mut meshes, &mut materials, &shared, species, at);
    let name = state.research.name_of(species);
    state.log(format!("Un nouvel animal approche : {name}."));
}

pub fn spawn_hostile(
    commands: &mut Commands,
    meshes: &mut Assets<Mesh>,
    materials: &mut Assets<StandardMaterial>,
    kind: HostileKind,
    origin: Vec3,
) -> Entity {
    let (hp, speed, dmg, col, scale) = match kind {
        HostileKind::Skitter => (35.0, 4.4, 5.0, Color::srgb(0.55, 0.16, 0.35), 0.85),
        HostileKind::Spitter => (45.0, 3.2, 9.0, Color::srgb(0.30, 0.56, 0.16), 0.90),
        HostileKind::Burrower => (65.0, 3.6, 11.0, Color::srgb(0.60, 0.38, 0.18), 1.05),
        HostileKind::Wasp => (32.0, 5.8, 7.0, Color::srgb(0.92, 0.62, 0.14), 0.75),
        HostileKind::Brute => (130.0, 2.2, 16.0, Color::srgb(0.28, 0.16, 0.12), 1.50),
        HostileKind::Golem => (190.0, 1.7, 18.0, Color::srgb(0.14, 0.75, 0.72), 1.70),
    };
    let mut rng = rand::thread_rng();
    let p = ground_pos(origin.x + rng.gen_range(-4.0..4.0), origin.z + rng.gen_range(-4.0..4.0), 0.0);
    let mat = materials.add(StandardMaterial {
        base_color: col,
        emissive: if kind == HostileKind::Golem { LinearRgba::rgb(0.25, 1.6, 1.5) } else { LinearRgba::BLACK },
        perceptual_roughness: 0.6,
        ..default()
    });
    let eye_mat = materials.add(StandardMaterial {
        base_color: Color::srgb(1.0, 0.75, 0.2),
        emissive: LinearRgba::rgb(4.0, 1.8, 0.2),
        ..default()
    });
    let leg_mat = materials.add(StandardMaterial { base_color: Color::srgb(0.2, 0.12, 0.10), ..default() });

    commands
        .spawn((
            HostileCreature { kind, hp, speed, dmg, attack_cd: 0.0 },
            Transform::from_translation(p),
            Visibility::default(),
        ))
        .with_children(|ch| {
            // Corps articulé + tête + yeux lumineux
            ch.spawn((
                Mesh3d(meshes.add(Cuboid::new(0.7 * scale, 0.45 * scale, 1.15 * scale))),
                MeshMaterial3d(mat.clone()),
                Transform::from_xyz(0.0, 0.55 * scale, 0.0),
            ));
            ch.spawn((
                Mesh3d(meshes.add(Sphere::new(0.28 * scale))),
                MeshMaterial3d(mat.clone()),
                Transform::from_xyz(0.0, 0.62 * scale, 0.62 * scale),
            ));
            ch.spawn((
                Mesh3d(meshes.add(Sphere::new(0.11 * scale))),
                MeshMaterial3d(eye_mat),
                Transform::from_xyz(0.0, 0.72 * scale, 0.85 * scale),
            ));
            if kind == HostileKind::Wasp {
                // Ailes pour les Guêpes solaires
                for s in [-1.0_f32, 1.0] {
                    ch.spawn((
                        Mesh3d(meshes.add(Cuboid::new(1.1 * scale, 0.04, 0.42 * scale))),
                        MeshMaterial3d(mat.clone()),
                        Transform::from_xyz(s * 0.72 * scale, 0.82 * scale, 0.0),
                    ));
                }
            } else {
                // 4 pattes pour les créatures terrestres
                for (lx, lz) in [(-0.45, 0.35), (0.45, 0.35), (-0.45, -0.35), (0.45, -0.35)] {
                    ch.spawn((
                        Mesh3d(meshes.add(Cone::new(0.09 * scale, 0.72 * scale))),
                        MeshMaterial3d(leg_mat.clone()),
                        Transform::from_xyz(lx * scale, 0.32 * scale, lz * scale)
                            .with_rotation(Quat::from_rotation_x(std::f32::consts::PI)),
                    ));
                }
            }
        })
        .id()
}

fn update_resonance_and_raids(
    mut commands: Commands,
    time: Res<Time>,
    mut state: ResMut<ColonyState>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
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
            spawn_hostile(&mut commands, &mut meshes, &mut materials, kind, nest_pos);
        }
        state.log(format!("{label} : {count} creatures sortent du nid !"));
    }
}

fn update_hostiles(
    time: Res<Time>,
    mut state: ResMut<ColonyState>,
    mut dmg_ev: EventWriter<DamageBuildingEvent>,
    mut vfx_ev: EventWriter<SpawnVfxEvent>,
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
        let reach = if h.kind == HostileKind::Spitter { 10.5 } else { 2.3 };
        if dist > reach {
            let d = diff / dist;
            tr.translation += d * (h.speed * dt * 0.5).min(dist);
            let hover = if h.kind == HostileKind::Wasp { 2.6 } else { 0.55 };
            tr.translation.y = height_at(tr.translation.x, tr.translation.z) + hover;
        } else if h.attack_cd <= 0.0 {
            dmg_ev.send(DamageBuildingEvent { target: b_ent, amount: h.dmg, from: tr.translation });
            if h.kind == HostileKind::Spitter {
                vfx_ev.send(SpawnVfxEvent::Laser {
                    from: tr.translation + Vec3::Y * 0.8,
                    to: b_tr.translation + Vec3::Y * 1.0,
                    color: Color::srgb(0.45, 0.95, 0.2),
                });
            }
            vfx_ev.send(SpawnVfxEvent::Spark {
                pos: b_tr.translation + Vec3::Y * 1.0,
                color: Color::srgb(1.0, 0.65, 0.2),
            });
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
            .find(|(_, _, htr)| htr.translation.distance(b_tr.translation) < 20.0)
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
                commands.entity(h_ent).despawn_recursive();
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
        }
        a.scared = (a.scared - dt).max(0.0);
        let pace = if a.scared > 0.0 { 0.7 } else { 0.4 };
        let dir = (a.wander - tr.translation).with_y(0.0);
        let d = dir.length();
        if d > 0.2 {
            tr.translation += (dir / d) * (a.speed * pace * dt).min(d);
            tr.translation.y = height_at(tr.translation.x, tr.translation.z);
            let look = tr.translation + dir / d;
            let y = tr.translation.y;
            tr.look_at(Vec3::new(look.x, y, look.z), Vec3::Y);
        }
    }
}
