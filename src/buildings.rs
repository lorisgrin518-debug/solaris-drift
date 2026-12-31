use bevy::prelude::*;
use rand::Rng;

use crate::food::Field;
use crate::props::{crystal_mesh, tuft_mesh};
use crate::session::NewGameSet;
use crate::state::{
    ground_pos, height_at, step_grid, AppScreen, BuildingType, ColonyState, DamageBuildingEvent, Weather,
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

pub fn spawn_building(
    commands: &mut Commands,
    meshes: &mut Assets<Mesh>,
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
            Transform::from_translation(ground_pos(x, z, 0.0)),
            Visibility::default(),
        ))
        .id();

    if kind == BuildingType::Field {
        commands.entity(entity).insert(Field::default());
    }

    let mut add_part = |mesh: Handle<Mesh>, mat: Handle<StandardMaterial>, pos: Vec3, rot: Quat, core: bool| {
        let dir = Vec3::new(pos.x, 0.0, pos.z).normalize_or_zero();
        commands.entity(entity).with_children(|p| {
            p.spawn((
                BuildingPart {
                    parent_building: entity,
                    local_dir: dir,
                    dmg: 0.0,
                    core,
                    attached: true,
                },
                Mesh3d(mesh),
                MeshMaterial3d(mat),
                Transform::from_translation(pos).with_rotation(rot),
            ));
        });
    };

    // Raccourcis : boîte, cylindre et sphère posés à (x, y, z)
    use std::f32::consts::{FRAC_PI_2, TAU};
    let id = Quat::IDENTITY;
    let v = Vec3::new;
    let s = shared;
    match kind {
        BuildingType::Depot => {
            add_part(meshes.add(Cuboid::new(3.4, 0.16, 3.4)), s.wood.clone(), v(0.0, 0.08, 0.0), id, true);
            for (x, z, h, crate_mat) in [(-0.9, -0.9, 0.9, &s.wood), (0.2, -1.0, 0.7, &s.rust), (-0.9, 0.2, 0.7, &s.scrap)] {
                add_part(meshes.add(Cuboid::new(0.95, h, 0.95)), crate_mat.clone(), v(x, 0.16 + h * 0.5, z), Quat::from_rotation_y(x * 0.15), false);
            }
            add_part(meshes.add(Cuboid::new(0.75, 0.6, 0.75)), s.wood.clone(), v(-0.85, 1.36, -0.85), Quat::from_rotation_y(0.35), false);
            for (x, z) in [(1.1, 0.9), (0.4, 1.1), (1.2, 0.1)] {
                add_part(meshes.add(Cylinder::new(0.32, 0.85)), s.rust.clone(), v(x, 0.58, z), id, false);
                add_part(meshes.add(Cylinder::new(0.34, 0.07)), s.scrap.clone(), v(x, 0.80, z), id, false);
            }
        }
        BuildingType::Shelter => {
            // Cabane ouverte vers la caméra : murs bas, deux lits et toit partiel
            add_part(meshes.add(Cuboid::new(4.0, 0.16, 3.4)), s.wood.clone(), v(0.0, 0.08, 0.0), id, true);
            add_part(meshes.add(Cuboid::new(4.0, 1.9, 0.14)), s.sandstone.clone(), v(0.0, 1.1, -1.63), id, false);
            add_part(meshes.add(Cuboid::new(0.14, 1.9, 3.3)), s.sandstone.clone(), v(-1.93, 1.1, 0.0), id, false);
            add_part(meshes.add(Cuboid::new(0.14, 0.8, 3.3)), s.sandstone.clone(), v(1.93, 0.55, 0.0), id, false);
            for (x, z, h) in [(-1.93, 1.6, 2.1), (1.93, 1.6, 2.1), (-1.93, -1.6, 2.6), (1.93, -1.6, 2.6)] {
                add_part(meshes.add(Cylinder::new(0.09, h)), s.wood.clone(), v(x, h * 0.5, z), id, false);
            }
            add_part(meshes.add(Cuboid::new(4.3, 0.08, 1.7)), s.fabric.clone(), v(0.0, 2.42, -1.0), Quat::from_rotation_x(0.16), false);
            for x in [-1.1, 0.7] {
                add_part(meshes.add(Cuboid::new(0.95, 0.28, 2.0)), s.wood.clone(), v(x, 0.32, -0.4), id, false);
                add_part(meshes.add(Cuboid::new(0.85, 0.16, 1.9)), s.fabric.clone(), v(x, 0.53, -0.4), id, false);
                add_part(meshes.add(Cuboid::new(0.86, 0.06, 1.1)), s.red.clone(), v(x, 0.63, 0.0), id, false);
            }
        }
        BuildingType::Room => {
            // Petite chambre à un lit, ouverte vers la caméra : tapis, chevet et lampe
            add_part(meshes.add(Cuboid::new(3.0, 0.3, 3.0)), s.wood.clone(), v(0.0, 0.03, 0.0), id, true);
            add_part(meshes.add(Cuboid::new(3.0, 1.9, 0.14)), s.sandstone.clone(), v(0.0, 1.1, -1.43), id, false);
            add_part(meshes.add(Cuboid::new(0.14, 1.9, 2.9)), s.sandstone.clone(), v(-1.43, 1.1, 0.0), id, false);
            add_part(meshes.add(Cuboid::new(0.14, 0.9, 2.9)), s.sandstone.clone(), v(1.43, 0.6, 0.0), id, false);
            add_part(meshes.add(Cuboid::new(3.3, 0.08, 1.3)), s.rust.clone(), v(0.0, 2.12, -0.95), Quat::from_rotation_x(0.12), false);
            add_part(meshes.add(Cylinder::new(0.85, 0.03)), s.red.clone(), v(0.45, 0.2, 0.55), id, false);
            add_part(meshes.add(Cuboid::new(1.05, 0.3, 2.0)), s.wood.clone(), v(-0.75, 0.33, -0.3), id, false);
            add_part(meshes.add(Cuboid::new(0.95, 0.18, 1.9)), s.fabric.clone(), v(-0.75, 0.55, -0.3), id, false);
            add_part(meshes.add(Cuboid::new(0.97, 0.07, 1.15)), s.aloe.clone(), v(-0.75, 0.66, 0.08), id, false);
            add_part(meshes.add(Cuboid::new(0.5, 0.55, 0.5)), s.wood.clone(), v(0.2, 0.45, -1.05), id, false);
            add_part(meshes.add(Sphere::new(0.16)), s.amber.clone(), v(0.2, 0.88, -1.05), id, false);
        }
        BuildingType::Table => {
            add_part(meshes.add(Cuboid::new(2.3, 0.1, 1.1)), s.wood.clone(), v(0.0, 0.8, 0.0), id, true);
            for (x, z) in [(-0.95, -0.4), (0.95, -0.4), (-0.95, 0.4), (0.95, 0.4)] {
                add_part(meshes.add(Cuboid::new(0.1, 0.9, 0.1)), s.wood.clone(), v(x, 0.35, z), id, false);
            }
            for (i, (x, z)) in [(-0.6, -0.95), (0.6, -0.95), (-0.6, 0.95), (0.6, 0.95)].into_iter().enumerate() {
                add_part(meshes.add(Cylinder::new(0.26, 0.55)), s.rust.clone(), v(x, 0.22, z), id, false);
                let bowl = if i % 2 == 0 { s.sandstone.clone() } else { s.fabric.clone() };
                add_part(meshes.add(Cylinder::new(0.15, 0.09)), bowl, v(x, 0.89, z * 0.3), id, false);
            }
            // Grande toile d'ombrage
            add_part(meshes.add(Cylinder::new(0.05, 2.7)), s.wood.clone(), v(0.0, 1.35, 0.0), id, false);
            add_part(meshes.add(Cone::new(1.35, 0.5)), s.red.clone(), v(0.0, 2.75, 0.0), id, false);
        }
        BuildingType::Leisure => {
            // Tapis, plateau de jeu, coussins et tambour
            add_part(meshes.add(Cylinder::new(1.8, 0.24)), s.red.clone(), v(0.0, 0.04, 0.0), id, true);
            add_part(meshes.add(Cylinder::new(1.45, 0.02)), s.fabric.clone(), v(0.0, 0.17, 0.0), id, false);
            add_part(meshes.add(Cuboid::new(0.95, 0.35, 0.95)), s.wood.clone(), v(0.0, 0.34, 0.0), id, false);
            for i in 0..16 {
                let (x, z) = ((i % 4) as f32 * 0.2 - 0.3, (i / 4) as f32 * 0.2 - 0.3);
                let tile = if (i % 4 + i / 4) % 2 == 0 { s.basalt.clone() } else { s.sandstone.clone() };
                add_part(meshes.add(Cuboid::new(0.19, 0.03, 0.19)), tile, v(x, 0.53, z), id, false);
            }
            for (x, z) in [(-0.3, 0.1), (0.1, -0.3), (0.3, 0.3)] {
                add_part(meshes.add(Cylinder::new(0.06, 0.12)), s.crystal.clone(), v(x, 0.6, z), id, false);
            }
            for (i, mat) in [&s.red, &s.gourd, &s.aloe].into_iter().enumerate() {
                let a = 0.6 + i as f32 * 1.7;
                add_part(meshes.add(Cylinder::new(0.36, 0.18)), mat.clone(), v(a.cos() * 1.15, 0.27, a.sin() * 1.15), id, false);
            }
            add_part(meshes.add(Cylinder::new(0.3, 0.6)), s.rust.clone(), v(0.75, 0.46, -1.05), id, false);
            add_part(meshes.add(Cylinder::new(0.32, 0.06)), s.fabric.clone(), v(0.75, 0.78, -1.05), id, false);
        }
        BuildingType::Solar => {
            add_part(meshes.add(Cylinder::new(0.6, 0.3)), s.basalt.clone(), v(0.0, 0.15, 0.0), id, true);
            add_part(meshes.add(Cylinder::new(0.1, 1.4)), s.scrap.clone(), v(0.0, 0.9, 0.0), id, false);
            let tilt = Quat::from_rotation_x(0.45);
            for x in [-0.72, 0.72] {
                add_part(meshes.add(Cuboid::new(1.36, 0.08, 1.7)), s.solar_panel.clone(), v(x, 1.7, 0.0), tilt, false);
                for z in [-0.42, 0.0, 0.42] {
                    add_part(meshes.add(Cuboid::new(1.36, 0.02, 0.03)), s.scrap.clone(), tilt * v(x, 0.05, z) + v(0.0, 1.7, 0.0), tilt, false);
                }
            }
        }
        BuildingType::Battery => {
            add_part(meshes.add(Cuboid::new(2.2, 0.16, 1.3)), s.basalt.clone(), v(0.0, 0.08, 0.0), id, true);
            for x in [-0.68, 0.0, 0.68] {
                add_part(meshes.add(Cuboid::new(0.55, 1.05, 0.8)), s.scrap.clone(), v(x, 0.68, 0.0), id, false);
                add_part(meshes.add(Cuboid::new(0.30, 0.55, 0.04)), s.amber.clone(), v(x, 0.72, 0.42), id, false);
                add_part(meshes.add(Cylinder::new(0.08, 0.16)), s.rust.clone(), v(x, 1.28, 0.0), id, false);
            }
        }
        BuildingType::Condenser => {
            add_part(meshes.add(Cylinder::new(1.1, 0.25)), s.basalt.clone(), v(0.0, 0.12, 0.0), id, true);
            add_part(meshes.add(Cylinder::new(0.55, 1.3)), s.crystal.clone(), v(0.0, 0.95, 0.0), id, false);
            for a in 0..3 {
                let a = a as f32 / 3.0 * TAU;
                add_part(meshes.add(Cylinder::new(0.06, 2.5)), s.scrap.clone(), v(a.cos() * 0.8, 1.3, a.sin() * 0.8), id, false);
            }
            // Entonnoir collecteur de rosée
            add_part(meshes.add(ConicalFrustum { radius_top: 1.35, radius_bottom: 0.3, height: 0.7 }), s.fabric.clone(), v(0.0, 2.35, 0.0), id, false);
            add_part(meshes.add(Cylinder::new(0.38, 0.8)), s.wood.clone(), v(1.25, 0.4, 0.5), id, false);
        }
        BuildingType::Campfire => {
            add_part(meshes.add(Cylinder::new(0.75, 0.06)), s.soil.clone(), v(0.0, 0.03, 0.0), id, true);
            for k in 0..9 {
                let a = k as f32 / 9.0 * TAU;
                add_part(meshes.add(crate::props::rock_mesh(0.2, k)), s.basalt.clone(), v(a.cos() * 0.78, 0.1, a.sin() * 0.78), id, false);
            }
            for k in 0..5 {
                let turn = Quat::from_rotation_y(k as f32 / 5.0 * TAU);
                add_part(meshes.add(Cylinder::new(0.07, 0.95)), s.wood.clone(), turn * v(0.24, 0.36, 0.0), turn * Quat::from_rotation_z(0.6), false);
            }
            add_part(meshes.add(Cone::new(0.27, 0.85)), s.amber.clone(), v(0.0, 0.5, 0.0), id, false);
            commands.entity(entity).with_children(|p| {
                p.spawn((
                    PointLight { color: Color::srgb(1.0, 0.55, 0.2), intensity: 260_000.0, range: 18.0, ..default() },
                    Transform::from_xyz(0.0, 1.2, 0.0),
                ));
            });
        }
        BuildingType::Wall => {
            // Palissade de pieux taillés sur un soubassement de basalte
            add_part(meshes.add(Cuboid::new(3.4, 0.35, 0.55)), s.basalt.clone(), v(0.0, 0.17, 0.0), id, true);
            for k in 0..9 {
                let x = -1.52 + k as f32 * 0.38;
                let h = 1.55 + ((k * 7) % 4) as f32 * 0.11;
                add_part(meshes.add(Cylinder::new(0.175, h)), s.wood.clone(), v(x, h * 0.5 + 0.1, 0.0), id, false);
                add_part(meshes.add(Cone::new(0.175, 0.42)), s.sandstone.clone(), v(x, h + 0.31, 0.0), id, false);
            }
            for y in [0.65, 1.3] {
                add_part(meshes.add(Cuboid::new(3.3, 0.12, 0.1)), s.wood.clone(), v(0.0, y, 0.21), id, false);
            }
        }
        BuildingType::Turret => {
            // Mirador de bois surmonté d'un canon
            add_part(meshes.add(Cuboid::new(1.9, 0.2, 1.9)), s.basalt.clone(), v(0.0, 0.1, 0.0), id, true);
            for (x, z) in [(-0.75, -0.75), (0.75, -0.75), (-0.75, 0.75), (0.75, 0.75)] {
                add_part(meshes.add(Cylinder::new(0.11, 1.5)), s.wood.clone(), v(x, 0.85, z), id, false);
            }
            for r in [0.85, -0.85] {
                add_part(meshes.add(Cuboid::new(0.08, 1.9, 0.08)), s.wood.clone(), v(0.0, 0.85, 0.78), Quat::from_rotation_z(r), false);
            }
            add_part(meshes.add(Cuboid::new(1.9, 0.14, 1.9)), s.wood.clone(), v(0.0, 1.62, 0.0), id, false);
            add_part(meshes.add(Cylinder::new(0.28, 0.4)), s.scrap.clone(), v(0.0, 1.85, 0.0), id, false);
            add_part(meshes.add(Cuboid::new(0.65, 0.45, 0.9)), s.rust.clone(), v(0.0, 2.2, 0.0), id, false);
            add_part(meshes.add(Cylinder::new(0.09, 1.3)), s.scrap.clone(), v(0.0, 2.25, 0.9), Quat::from_rotation_x(FRAC_PI_2), false);
            add_part(meshes.add(Sphere::new(0.13)), s.crystal.clone(), v(0.0, 2.52, -0.1), id, false);
        }
        BuildingType::Farm => {
            // Parcelle labourée : sillons, plants et bornes blanches
            add_part(meshes.add(Cuboid::new(4.4, 0.12, 3.6)), s.soil.clone(), v(0.0, 0.05, 0.0), id, true);
            for row in 0..3 {
                let z = -1.15 + row as f32 * 1.15;
                add_part(meshes.add(Cuboid::new(4.0, 0.12, 0.55)), s.soil.clone(), v(0.0, 0.14, z), id, false);
                for col in 0..5 {
                    let x = -1.65 + col as f32 * 0.82;
                    let seed = (row * 5 + col) as u64;
                    add_part(meshes.add(tuft_mesh(13, 0.42, 0.72, seed)), s.plant.clone(), v(x, 0.18, z), id, false);
                }
            }
            for k in 0..22 {
                let (x, z) = if k < 12 {
                    (-2.4 + (k % 6) as f32 * 0.96, if k < 6 { -2.0 } else { 2.0 })
                } else {
                    (if k < 17 { -2.4 } else { 2.4 }, -1.35 + ((k - 12) % 5) as f32 * 0.68)
                };
                add_part(meshes.add(Cuboid::new(0.16, 0.1, 0.16)), s.fabric.clone(), v(x, 0.06, z), id, false);
            }
        }
        BuildingType::Field => {
            // Trois buttes de terre entre des planches, avec piquets et rigole ; les plants viennent de `food.rs`
            add_part(meshes.add(Cuboid::new(4.4, 0.9, 3.7)), s.soil.clone(), v(0.0, -0.15, 0.0), id, true);
            for z in [-1.15, 0.0, 1.15] {
                add_part(meshes.add(Cuboid::new(4.0, 0.16, 0.7)), s.soil.clone(), v(0.0, 0.36, z), id, false);
            }
            for z in [-1.88, 1.88] {
                add_part(meshes.add(Cuboid::new(4.6, 0.9, 0.1)), s.wood.clone(), v(0.0, -0.05, z), id, false);
            }
            for x in [-2.25, 2.25] {
                add_part(meshes.add(Cuboid::new(0.1, 0.9, 3.7)), s.wood.clone(), v(x, -0.05, 0.0), id, false);
                for z in [-1.88, 1.88] {
                    add_part(meshes.add(Cylinder::new(0.07, 0.9)), s.wood.clone(), v(x, 0.45, z), id, false);
                }
            }
        }
        BuildingType::Kitchen => {
            add_part(meshes.add(Cuboid::new(3.0, 0.14, 2.4)), s.sandstone.clone(), v(0.0, 0.07, 0.0), id, true);
            add_part(meshes.add(Cuboid::new(3.0, 1.5, 0.12)), s.rust.clone(), v(0.0, 0.85, -1.14), id, false);
            add_part(meshes.add(Cuboid::new(1.5, 0.75, 0.7)), s.wood.clone(), v(-0.6, 0.5, -0.65), id, false);
            add_part(meshes.add(Cuboid::new(1.6, 0.08, 0.8)), s.sandstone.clone(), v(-0.6, 0.91, -0.65), id, false);
            add_part(meshes.add(Cuboid::new(0.85, 0.85, 0.75)), s.basalt.clone(), v(0.85, 0.55, -0.65), id, false);
            add_part(meshes.add(Cuboid::new(0.45, 0.28, 0.04)), s.amber.clone(), v(0.85, 0.45, -0.26), id, false);
            add_part(meshes.add(Cylinder::new(0.26, 0.3)), s.scrap.clone(), v(0.85, 1.12, -0.65), id, false);
            add_part(meshes.add(Cylinder::new(0.1, 1.5)), s.scrap.clone(), v(1.2, 1.7, -0.95), id, false);
            add_part(meshes.add(Cylinder::new(0.3, 0.7)), s.wood.clone(), v(-1.1, 0.49, 0.6), id, false);
        }
        BuildingType::Medbay => {
            add_part(meshes.add(Cuboid::new(3.2, 0.14, 2.8)), s.scrap.clone(), v(0.0, 0.07, 0.0), id, true);
            // Tente en deux pans, ouverte à l'avant
            for (x, r) in [(-0.85, -0.75), (0.85, 0.75)] {
                add_part(meshes.add(Cuboid::new(2.5, 0.07, 2.3)), s.fabric.clone(), v(x, 1.15, -0.2), Quat::from_rotation_z(-r), false);
            }
            for (w, h) in [(0.75, 0.24), (0.24, 0.75)] {
                add_part(meshes.add(Cuboid::new(w, h, 0.06)), s.red.clone(), v(0.0, 2.55, 0.98), id, false);
            }
            add_part(meshes.add(Cuboid::new(0.08, 0.9, 0.05)), s.scrap.clone(), v(0.0, 2.2, 0.92), id, false);
            add_part(meshes.add(Cuboid::new(0.85, 0.42, 1.8)), s.fabric.clone(), v(0.0, 0.36, 0.1), id, false);
        }
        BuildingType::Workshop => {
            add_part(meshes.add(Cuboid::new(3.4, 0.14, 2.6)), s.basalt.clone(), v(0.0, 0.07, 0.0), id, true);
            add_part(meshes.add(Cuboid::new(3.4, 1.7, 0.12)), s.rust.clone(), v(0.0, 0.95, -1.24), id, false);
            for x in [-1.6, 1.6] {
                add_part(meshes.add(Cylinder::new(0.08, 2.3)), s.wood.clone(), v(x, 1.15, 1.1), id, false);
            }
            add_part(meshes.add(Cuboid::new(3.7, 0.08, 1.5)), s.scrap.clone(), v(0.0, 2.05, -0.75), Quat::from_rotation_x(0.14), false);
            add_part(meshes.add(Cuboid::new(2.0, 0.12, 0.8)), s.wood.clone(), v(-0.4, 0.95, 0.1), id, false);
            for x in [-1.3, 0.5] {
                add_part(meshes.add(Cuboid::new(0.12, 0.8, 0.7)), s.wood.clone(), v(x, 0.52, 0.1), id, false);
            }
            add_part(meshes.add(Cuboid::new(0.5, 0.22, 0.25)), s.scrap.clone(), v(-0.8, 1.12, 0.1), id, false);
            add_part(meshes.add(Torus::new(0.26, 0.44)), s.scrap.clone(), v(1.25, 0.62, 0.3), Quat::from_rotation_x(FRAC_PI_2), false);
            add_part(meshes.add(Sphere::new(0.12)), s.amber.clone(), v(0.1, 1.15, 0.1), id, false);
        }
        BuildingType::Lab => {
            // Bureau sous un auvent : microscope, carnets, spécimen sous verre et étagère de plantes
            add_part(meshes.add(Cuboid::new(3.4, 0.14, 2.6)), s.sandstone.clone(), v(0.0, 0.07, 0.0), id, true);
            add_part(meshes.add(Cuboid::new(3.4, 1.7, 0.12)), s.wood.clone(), v(0.0, 0.95, -1.24), id, false);
            for x in [-1.6, 1.6] {
                add_part(meshes.add(Cylinder::new(0.08, 2.3)), s.wood.clone(), v(x, 1.15, 1.1), id, false);
            }
            add_part(meshes.add(Cuboid::new(3.7, 0.06, 1.5)), s.fabric.clone(), v(0.0, 2.05, -0.75), Quat::from_rotation_x(0.14), false);
            add_part(meshes.add(Cuboid::new(2.2, 0.1, 0.9)), s.wood.clone(), v(-0.35, 0.92, 0.15), id, false);
            for (x, z) in [(-1.35, -0.2), (0.65, -0.2), (-1.35, 0.5), (0.65, 0.5)] {
                add_part(meshes.add(Cuboid::new(0.1, 0.76, 0.1)), s.wood.clone(), v(x, 0.52, z), id, false);
            }
            // Microscope
            add_part(meshes.add(Cuboid::new(0.34, 0.06, 0.4)), s.basalt.clone(), v(-0.95, 1.0, 0.15), id, false);
            add_part(meshes.add(Cylinder::new(0.08, 0.5)), s.scrap.clone(), v(-0.95, 1.28, 0.12), Quat::from_rotation_x(0.4), false);
            // Carnets et spécimen
            add_part(meshes.add(Cuboid::new(0.36, 0.07, 0.28)), s.red.clone(), v(-0.35, 1.0, 0.3), Quat::from_rotation_y(0.3), false);
            add_part(meshes.add(Cuboid::new(0.34, 0.05, 0.26)), s.fabric.clone(), v(-0.35, 1.06, 0.3), Quat::from_rotation_y(-0.1), false);
            add_part(meshes.add(Cylinder::new(0.2, 0.06)), s.basalt.clone(), v(0.35, 1.0, 0.1), id, false);
            add_part(meshes.add(crystal_mesh(0.1, 0.42)), s.crystal.clone(), v(0.35, 1.02, 0.1), id, false);
            // Étagère de plantes
            add_part(meshes.add(Cuboid::new(0.55, 1.1, 0.9)), s.wood.clone(), v(1.3, 0.69, -0.6), id, false);
            for (z, seed) in [(-0.85, 31), (-0.4, 32)] {
                add_part(meshes.add(Cylinder::new(0.14, 0.2)), s.rust.clone(), v(1.3, 1.34, z), id, false);
                add_part(meshes.add(tuft_mesh(9, 0.24, 0.45, seed)), s.plant.clone(), v(1.3, 1.42, z), id, false);
            }
        }
        BuildingType::Collector => {
            // Mât de recherche à trépied et coupole
            add_part(meshes.add(Cylinder::new(0.8, 0.2)), s.basalt.clone(), v(0.0, 0.1, 0.0), id, true);
            for k in 0..3 {
                let turn = Quat::from_rotation_y(k as f32 / 3.0 * TAU);
                add_part(meshes.add(Cylinder::new(0.05, 1.7)), s.red.clone(), turn * v(0.42, 0.8, 0.0), turn * Quat::from_rotation_z(0.42), false);
            }
            add_part(meshes.add(Cylinder::new(0.07, 3.0)), s.scrap.clone(), v(0.0, 1.7, 0.0), id, false);
            add_part(meshes.add(ConicalFrustum { radius_top: 0.85, radius_bottom: 0.15, height: 0.4 }), s.fabric.clone(), v(0.0, 3.2, 0.2), Quat::from_rotation_x(0.7), false);
            add_part(meshes.add(Sphere::new(0.16)), s.crystal.clone(), v(0.0, 3.5, 0.5), id, false);
        }
        BuildingType::Absorber => {
            add_part(meshes.add(Cylinder::new(1.2, 0.25)), s.basalt.clone(), v(0.0, 0.12, 0.0), id, true);
            add_part(meshes.add(crystal_mesh(0.42, 2.4)), s.crystal.clone(), v(0.0, 0.25, 0.0), id, false);
            for (y, r) in [(0.9, 0.95), (1.5, 0.8), (2.1, 0.65)] {
                add_part(meshes.add(Torus::new(r - 0.07, r + 0.07)), s.scrap.clone(), v(0.0, y, 0.0), id, false);
            }
        }
        BuildingType::Pylon => {
            add_part(meshes.add(Cylinder::new(0.6, 0.25)), s.basalt.clone(), v(0.0, 0.12, 0.0), id, true);
            add_part(meshes.add(Cylinder::new(0.1, 3.6)), s.wood.clone(), v(0.0, 2.0, 0.0), id, false);
            add_part(meshes.add(Cuboid::new(1.5, 0.1, 0.1)), s.wood.clone(), v(0.0, 3.4, 0.0), id, false);
        }
    }
    entity
}

fn spawn_starting_base(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    shared: Res<SharedMaterials>,
) {
    spawn_building(&mut commands, &mut meshes, &shared, BuildingType::Depot, 0.0, 0.0, true);
    spawn_building(&mut commands, &mut meshes, &shared, BuildingType::Campfire, 4.0, 3.0, true);
    spawn_building(&mut commands, &mut meshes, &shared, BuildingType::Shelter, -5.0, 2.0, true);
    spawn_building(&mut commands, &mut meshes, &shared, BuildingType::Solar, 5.0, -5.0, true);
    spawn_building(&mut commands, &mut meshes, &shared, BuildingType::Condenser, -3.0, -6.0, true);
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
    let hours = dt / 10.0;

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
        let base_pos = ground_pos(tr.translation.x, tr.translation.z, 0.0);
        tr.translation.y = base_pos.y;
        tr.rotation = Quat::from_euler(EulerRot::XYZ, b.tilt.x, 0.0, b.tilt.y);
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
    fn storage_blocks_gains_but_never_destroys_stock() {
        assert_eq!(capped(210.0, 195.0, 200.0), 200.0);
        // Dépôt détruit : le stock existant est conservé, mais n'augmente plus
        assert_eq!(capped(180.0, 180.0, 50.0), 180.0);
        assert_eq!(capped(186.0, 180.0, 50.0), 180.0);
    }
}
