use bevy::prelude::*;
use rand::Rng;

use crate::food::Field;
use crate::session::NewGameSet;
use crate::state::{
    height_at, step_grid, AppScreen, BuildingType, ColonyState, DamageBuildingEvent, Weather,
    BASE_STORAGE, BATTERY_WH, DEPOT_STORAGE,
};
use crate::world::SharedMaterials;

pub struct BuildingsPlugin;

impl Plugin for BuildingsPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(PostStartup, spawn_starting_base)
            .add_systems(OnExit(AppScreen::MainMenu), spawn_starting_base.in_set(NewGameSet::Spawn))
            .add_systems(
                Update,
                (handle_building_damage, update_buildings, update_debris, enforce_storage).run_if(in_state(AppScreen::Playing)),
            );
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, serde::Serialize, serde::Deserialize)]
pub enum BuildStatus {
    Blueprint,
    Built,
    Ruined,
}

#[derive(Component, Clone, serde::Serialize, serde::Deserialize)]
pub struct Building {
    pub kind: BuildingType,
    pub hp: f32,
    pub max_hp: f32,
    pub progress: f32,
    pub status: BuildStatus,
    pub powered: bool,
    pub heat: f32,
    #[serde(with = "crate::save::vec2")]
    pub tilt: Vec2,
    pub shake: f32,
    /// Orientation au sol, pour les murs et les clôtures.
    #[serde(default)]
    pub turn: f32,
    #[serde(skip, default = "never_hit")]
    pub last_hit: f32,
    pub turret_cd: f32,
}

fn never_hit() -> f32 {
    -99.0
}

impl Building {
    /// Bâtiment terminé et intact.
    pub fn built(kind: BuildingType) -> Self {
        Self {
            kind,
            hp: kind.max_hp(),
            max_hp: kind.max_hp(),
            progress: 1.0,
            status: BuildStatus::Built,
            powered: true,
            heat: 0.0,
            tilt: Vec2::ZERO,
            shake: 0.0,
            turn: 0.0,
            last_hit: -99.0,
            turret_cd: 0.0,
        }
    }

    pub fn hp_ratio(&self) -> f32 {
        (self.hp / self.max_hp).clamp(0.0, 1.0)
    }

    pub fn efficiency(&self) -> f32 {
        if self.status != BuildStatus::Built {
            return 0.0;
        }
        if self.kind.power_use() > 0.0 && !self.powered {
            return 0.0;
        }
        let r = self.hp_ratio();
        if r < 0.2 { 0.0 } else { r.powf(0.8) }
    }

    pub fn state_label(&self) -> &'static str {
        match self.status {
            BuildStatus::Blueprint => "Chantier",
            BuildStatus::Ruined => "Effondre (ruines)",
            BuildStatus::Built => {
                if self.kind.power_use() > 0.0 && !self.powered {
                    "Coupure de courant"
                } else if self.heat > 75.0 {
                    "Surchauffe critique"
                } else {
                    let r = self.hp_ratio();
                    if r > 0.85 { "Intact" }
                    else if r > 0.55 { "Endommage" }
                    else if r > 0.20 { "Gravement endommage" }
                    else { "Hors service" }
                }
            }
        }
    }
}

#[derive(Component)]
pub struct BuildingPart {
    pub parent_building: Entity,
    pub local_dir: Vec3,
    pub dmg: f32,
    pub core: bool,
    pub attached: bool,
}

#[derive(Component)]
pub struct FallingDebris {
    pub vel: Vec3,
    pub spin: Vec3,
    pub life: f32,
}

/// Demi-longueur d'un mur ou d'une clôture.
pub const BARRIER_HALF: f32 = 1.65;

/// Colle le bout d'un mur au bout le plus proche d'un mur déjà posé, pour fermer une ligne sans trou.
pub fn snap_barrier(pos: Vec3, turn: f32, others: impl Iterator<Item = (Vec3, f32)>) -> Vec3 {
    let ends = |p: Vec3, turn: f32| {
        let side = Quat::from_rotation_y(turn) * Vec3::X * BARRIER_HALF;
        [p.with_y(0.0) + side, p.with_y(0.0) - side]
    };
    let mine = ends(pos, turn);
    others
        .flat_map(|(p, t)| ends(p, t))
        .flat_map(|theirs| mine.map(|m| theirs - m))
        .filter(|gap| gap.length() < 1.3)
        .min_by(|a, b| a.length().total_cmp(&b.length()))
        .map_or(pos, |gap| pos + gap)
}

/// Un mur tourné de `turn`, posé en `wall`, coupe-t-il le chemin à moins de `reach` ?
pub fn blocks_way(wall: Vec3, turn: f32, from: Vec3, goal: Vec3, reach: f32) -> bool {
    let local = |p: Vec3| Quat::from_rotation_y(-turn) * (p - wall).with_y(0.0);
    let (a, b) = (local(from), local(goal));
    if a.z * b.z >= 0.0 || a.z.abs() > reach {
        return false;
    }
    let cross = a.x + (b.x - a.x) * a.z / (a.z - b.z);
    cross.abs() <= BARRIER_HALF + 0.3
}

/// Hauteur du plancher de la tour de guet.
pub const PERCH: f32 = 2.72;

/// Surface surélevée sur laquelle on marche : demi-taille, puis hauteur au-dessus du pied du bâtiment.
pub fn deck(kind: BuildingType) -> Option<(Vec2, f32)> {
    let (x, z, top) = match kind {
        BuildingType::Shelter => (2.0, 1.7, 0.16),
        BuildingType::Depot => (1.7, 1.7, 0.16),
        BuildingType::Room => (1.5, 1.5, 0.16),
        BuildingType::Kitchen | BuildingType::Bench => (1.5, 1.2, 0.16),
        BuildingType::Workshop | BuildingType::Lab => (1.7, 1.3, 0.16),
        BuildingType::Medbay => (1.6, 1.4, 0.16),
        BuildingType::Leisure => (1.25, 1.25, 0.18),
        BuildingType::Farm => (2.2, 1.8, 0.14),
        BuildingType::Field => (2.2, 1.85, 0.40),
        _ => return None,
    };
    Some((Vec2::new(x, z), top))
}

/// Hauteur du pied : un plancher se pose sur le point le plus haut du terrain, des pilotis comblent le reste.
pub fn footing(kind: BuildingType, x: f32, z: f32) -> f32 {
    let Some((half, _)) = deck(kind) else { return height_at(x, z) };
    let steps = [-1.0, 0.0, 1.0];
    let spots = steps.iter().flat_map(|i| steps.iter().map(move |j| height_at(x + i * half.x, z + j * half.y)));
    spots.fold(f32::MIN, f32::max)
}

pub fn spawn_building(
    commands: &mut Commands,
    shared: &SharedMaterials,
    kind: BuildingType,
    x: f32,
    z: f32,
    built: bool,
) -> Entity {
    let entity = commands
        .spawn((
            if built {
                Building::built(kind)
            } else {
                Building { hp: 1.0, progress: 0.0, status: BuildStatus::Blueprint, ..Building::built(kind) }
            },
            Transform::from_xyz(x, footing(kind, x, z), z),
            Visibility::default(),
        ))
        .id();

    if kind == BuildingType::Field {
        commands.entity(entity).insert(Field::default());
    }

    commands.entity(entity).with_children(|p| {
        for piece in shared.models.pieces(kind) {
            let mut part = p.spawn((
                BuildingPart {
                    parent_building: entity,
                    local_dir: piece.pos.with_y(0.0).normalize_or_zero(),
                    dmg: 0.0,
                    core: piece.core,
                    attached: true,
                },
                Transform::from_translation(piece.pos),
                Visibility::default(),
            ));
            if let Some(motion) = piece.motion {
                part.insert(motion);
            }
            part.with_children(|q| {
                for (mesh, material) in &piece.looks {
                    q.spawn((Mesh3d(mesh.clone()), MeshMaterial3d(material.clone())));
                }
            });
        }
        if kind == BuildingType::Campfire {
            p.spawn((
                PointLight { color: Color::srgb(1.0, 0.55, 0.2), intensity: 260_000.0, range: 18.0, ..default() },
                Transform::from_xyz(0.0, 0.55, 0.0),
            ));
        }
    });
    entity
}

fn spawn_starting_base(
    mut commands: Commands,
    shared: Res<SharedMaterials>,
) {
    spawn_building(&mut commands, &shared, BuildingType::Depot, 0.0, 0.0, true);
    spawn_building(&mut commands, &shared, BuildingType::Campfire, 4.0, 3.0, true);
    spawn_building(&mut commands, &shared, BuildingType::Shelter, -5.0, 2.0, true);
    spawn_building(&mut commands, &shared, BuildingType::Solar, 5.0, -5.0, true);
    spawn_building(&mut commands, &shared, BuildingType::Condenser, -3.0, -6.0, true);
}

/// Dégâts dynamiques localisés : les pièces exposées à l'impact encaissent, s'inclinent et se détachent en débris !
fn handle_building_damage(
    mut commands: Commands,
    time: Res<Time>,
    mut evs: EventReader<DamageBuildingEvent>,
    mut state: ResMut<ColonyState>,
    mut meshes: ResMut<Assets<Mesh>>,
    shared: Res<SharedMaterials>,
    mut buildings: Query<(&mut Building, &Transform)>,
    mut parts: Query<(&mut BuildingPart, &mut Visibility, &GlobalTransform)>,
) {
    let mut rng = rand::thread_rng();
    for ev in evs.read() {
        let Ok((mut b, b_tr)) = buildings.get_mut(ev.target) else { continue };
        if b.status == BuildStatus::Ruined { continue; }
        b.hp = (b.hp - ev.amount).max(0.0);
        b.last_hit = time.elapsed_secs();
        b.shake = (b.shake + ev.amount / 60.0).min(0.35);

        let dir = (ev.from - b_tr.translation).with_y(0.0).normalize_or_zero();
        b.tilt.x = (b.tilt.x - dir.z * ev.amount / b.max_hp * 0.25).clamp(-0.18, 0.18);
        b.tilt.y = (b.tilt.y + dir.x * ev.amount / b.max_hp * 0.25).clamp(-0.18, 0.18);

        let collapsed = b.hp <= 0.0;
        if collapsed {
            b.status = BuildStatus::Ruined;
            state.log(format!("{} s'est effondre !", b.kind.name()));
        }

        for (mut part, mut vis, gtr) in &mut parts {
            if part.parent_building != ev.target || !part.attached { continue; }
            let weight = (part.local_dir.dot(dir) * 0.5 + 0.5).max(0.2);
            part.dmg += (ev.amount / b.max_hp) * weight * 2.2;
            if (part.dmg > 1.0 || collapsed) && !part.core {
                part.attached = false;
                *vis = Visibility::Hidden;
                // Éjecte des débris physiques qui rebondissent sur le sable
                let wp = gtr.translation();
                for _ in 0..3 {
                    commands.spawn((
                        FallingDebris {
                            vel: Vec3::new(rng.gen_range(-4.0..4.0), rng.gen_range(2.5..6.0), rng.gen_range(-4.0..4.0)),
                            spin: Vec3::new(rng.gen_range(-6.0..6.0), rng.gen_range(-6.0..6.0), 0.0),
                            life: 5.5,
                        },
                        Mesh3d(meshes.add(Cuboid::new(0.35, 0.35, 0.35))),
                        MeshMaterial3d(shared.basalt.clone()),
                        Transform::from_translation(wp),
                    ));
                }
            }
        }
    }
}

fn update_buildings(
    time: Res<Time>,
    mut state: ResMut<ColonyState>,
    mut dmg_ev: EventWriter<DamageBuildingEvent>,
    mut buildings: Query<(Entity, &mut Building, &mut Transform)>,
) {
    let rdt = time.delta_secs();
    let dt = if state.paused { 0.0 } else { rdt * state.speed };
    let hours = dt / crate::state::HOUR;

    // 1. Calcul du réseau électrique global (jour/nuit + éruptions)
    let solar_mult = if state.is_night() {
        0.0
    } else if state.weather == Weather::Flare {
        1.8
    } else if state.weather == Weather::Storm {
        0.55
    } else {
        1.0
    };

    let mut total_gen = 0.0;
    let mut total_use = 0.0;
    let mut capacity = 0.0;
    let mut storage = BASE_STORAGE;
    for (_, b, _) in &buildings {
        if b.status != BuildStatus::Built || b.hp_ratio() < 0.2 { continue; }
        let r = b.hp_ratio().powf(0.8);
        if b.kind == BuildingType::Solar { total_gen += b.kind.power_gen() * r * solar_mult * state.research.solar(); }
        else if b.kind == BuildingType::Collector { total_gen += b.kind.power_gen() * r; }
        total_use += b.kind.power_use();
        if b.kind == BuildingType::Battery { capacity += BATTERY_WH; }
        if b.kind == BuildingType::Depot { storage += DEPOT_STORAGE; }
    }
    let (stored, grid_ok) = step_grid(state.power_stored, capacity, total_gen, total_use, hours);
    if state.grid_ok && !grid_ok {
        state.log("Coupure de courant : construisez des batteries ou des panneaux.");
    }
    state.grid_ok = grid_ok;
    state.power_stored = stored;
    state.power_capacity = capacity;
    state.storage_cap = storage;
    state.power_gen = total_gen;
    state.power_use = total_use;

    // 2. Animation d'impact, production passive, surchauffe et usure météo
    let mut rng = rand::thread_rng();
    for (ent, mut b, mut tr) in &mut buildings {
        b.shake = (b.shake - rdt * 1.5).max(0.0);
        tr.translation.y = footing(b.kind, tr.translation.x, tr.translation.z);
        tr.rotation = Quat::from_rotation_y(b.turn) * Quat::from_euler(EulerRot::XYZ, b.tilt.x, 0.0, b.tilt.y);
        if b.shake > 0.01 {
            tr.rotation *= Quat::from_rotation_z(rng.gen_range(-b.shake..b.shake) * 0.4);
        }

        if b.status != BuildStatus::Built { continue; }
        b.powered = grid_ok || b.kind.power_use() == 0.0;
        let e = b.efficiency();

        // Production passive
        if dt > 0.0 {
            if b.kind == BuildingType::Condenser {
                state.water += hours * 1.8 * e * state.research.condenser();
            } else if b.kind == BuildingType::Farm {
                state.food += hours * 0.5 * e * state.research.farm();
            } else if b.kind == BuildingType::Collector {
                state.science += hours * 1.4 * e;
                state.crystal += hours * 0.35 * e;
                state.resonance = (state.resonance + hours * 0.55 * e).min(100.0);
            } else if b.kind == BuildingType::Absorber {
                state.resonance = (state.resonance - hours * 1.4 * e).max(0.0);
            }
            // Surchauffe pendant les éruptions solaires
            if b.kind.power_gen() > 0.0 || b.kind.power_use() > 0.0 {
                let heat_gain = if state.weather == Weather::Flare { 20.0 } else { 0.0 } + (1.0 - b.hp_ratio()) * 8.0;
                let cool = if state.weather == Weather::Flare { 6.0 } else { 14.0 };
                b.heat = (b.heat + (heat_gain - cool) * hours).clamp(0.0, 100.0);
                if b.heat >= 100.0 {
                    b.heat = 40.0;
                    dmg_ev.send(DamageBuildingEvent { target: ent, amount: 15.0, from: tr.translation + Vec3::X });
                    state.log(format!("Court-circuit sur {} !", b.kind.name()));
                }
            }
        }
    }
}

/// Plafonne une ressource au stockage disponible, sans détruire un stock déjà excédentaire.
fn capped(value: f32, previous: f32, cap: f32) -> f32 {
    value.min(previous.max(cap))
}

fn enforce_storage(mut state: ResMut<ColonyState>, mut previous: Local<[f32; 6]>, mut warned: Local<[bool; 6]>) {
    const NAMES: [&str; 6] = ["Ferraille", "Roche", "Cristal", "Eau", "Rations", "Viande"];
    let cap = state.storage_cap;
    let mut values = [state.scrap, state.stone, state.crystal, state.water, state.food, state.meat];
    for i in 0..values.len() {
        let kept = capped(values[i], previous[i], cap);
        if kept < values[i] && !warned[i] {
            warned[i] = true;
            state.log(format!("Stock plein : {}. Construisez un Depot.", NAMES[i]));
        } else if kept < cap * 0.9 {
            warned[i] = false;
        }
        values[i] = kept;
    }
    [state.scrap, state.stone, state.crystal, state.water, state.food, state.meat] = values;
    *previous = values;
}

fn update_debris(
    mut commands: Commands,
    time: Res<Time>,
    mut q: Query<(Entity, &mut FallingDebris, &mut Transform)>,
) {
    let dt = time.delta_secs();
    for (ent, mut d, mut tr) in &mut q {
        d.life -= dt;
        d.vel.y -= 13.0 * dt;
        tr.translation += d.vel * dt;
        tr.rotate_x(d.spin.x * dt);
        tr.rotate_y(d.spin.y * dt);
        let floor = height_at(tr.translation.x, tr.translation.z) + 0.18;
        if tr.translation.y < floor {
            tr.translation.y = floor;
            d.vel *= 0.4;
            d.vel.y = d.vel.y.abs() * 0.3;
        }
        if d.life < 1.0 {
            tr.scale = Vec3::splat(d.life.max(0.01));
        }
        if d.life <= 0.0 {
            commands.entity(ent).despawn();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn walls_line_up_end_to_end() {
        let first = (Vec3::ZERO, 0.0);
        let next = snap_barrier(Vec3::new(3.8, 0.0, 0.5), 0.0, [first].into_iter());
        assert!(next.distance(Vec3::new(2.0 * BARRIER_HALF, 0.0, 0.0)) < 0.001, "{next}");
        // À angle droit, le coin se ferme aussi
        let turn = std::f32::consts::FRAC_PI_2;
        let corner = snap_barrier(Vec3::new(2.0, 0.0, 1.9), turn, [first].into_iter());
        assert!(corner.distance(Vec3::new(BARRIER_HALF, 0.0, BARRIER_HALF)) < 0.001, "{corner}");
        let far = Vec3::new(12.0, 0.0, 0.0);
        assert_eq!(snap_barrier(far, 0.0, [first].into_iter()), far);
    }

    #[test]
    fn a_wall_only_blocks_what_crosses_it() {
        let (from, goal) = (Vec3::new(0.0, 0.0, 1.5), Vec3::new(0.0, 0.0, -8.0));
        assert!(blocks_way(Vec3::ZERO, 0.0, from, goal, 2.0));
        assert!(!blocks_way(Vec3::ZERO, 0.0, from, goal, 1.0), "encore trop loin");
        assert!(!blocks_way(Vec3::ZERO, 0.0, from, -goal, 2.0), "elle s'en va");
        assert!(!blocks_way(Vec3::ZERO, std::f32::consts::FRAC_PI_2, from + Vec3::X * 0.5, goal + Vec3::X * 0.5, 2.0), "elle longe le mur");
        assert!(!blocks_way(Vec3::X * 4.0, 0.0, from, goal, 2.0), "elle passe a cote");
    }

    #[test]
    fn battery_charges_by_day_and_carries_the_night() {
        let (stored, on) = step_grid(0.0, 120.0, 18.0, 4.0, 5.0);
        assert_eq!((stored, on), (70.0, true));
        let (stored, on) = step_grid(stored, 120.0, 0.0, 4.0, 10.0);
        assert_eq!((stored, on), (30.0, true));
        let (stored, on) = step_grid(stored, 120.0, 0.0, 4.0, 10.0);
        assert_eq!((stored, on), (0.0, false));
        // Sans batterie, la nuit coupe le courant
        assert_eq!(step_grid(0.0, 0.0, 0.0, 4.0, 1.0), (0.0, false));
    }

    #[test]
    fn a_floor_is_never_buried_in_the_slope() {
        for (x, z) in [(-5.0, 2.0), (0.0, 0.0), (18.0, -22.0), (-30.0, 14.0)] {
            let foot = footing(BuildingType::Shelter, x, z);
            for (dx, dz) in [(-2.0, -1.7), (2.0, -1.7), (-2.0, 1.7), (2.0, 1.7), (0.0, 0.0)] {
                assert!(foot >= height_at(x + dx, z + dz));
            }
        }
        assert_eq!(footing(BuildingType::Campfire, 4.0, 3.0), height_at(4.0, 3.0));
    }

    #[test]
    fn storage_blocks_gains_but_never_destroys_stock() {
        assert_eq!(capped(210.0, 195.0, 200.0), 200.0);
        // Dépôt détruit : le stock existant est conservé, mais n'augmente plus
        assert_eq!(capped(180.0, 180.0, 50.0), 180.0);
        assert_eq!(capped(186.0, 180.0, 50.0), 180.0);
    }
}
