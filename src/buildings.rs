use bevy::prelude::*;
use rand::Rng;

use crate::session::NewGameSet;
use crate::state::{ground_pos, height_at, AppScreen, BuildingType, ColonyState, DamageBuildingEvent, Weather};
use crate::world::SharedMaterials;

pub struct BuildingsPlugin;

impl Plugin for BuildingsPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(PostStartup, spawn_starting_base)
            .add_systems(OnExit(AppScreen::MainMenu), spawn_starting_base.in_set(NewGameSet::Spawn))
            .add_systems(
                Update,
                (handle_building_damage, update_buildings, update_debris).run_if(in_state(AppScreen::Playing)),
            );
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum BuildStatus {
    Blueprint,
    Built,
    Ruined,
}

#[derive(Component)]
pub struct Building {
    pub kind: BuildingType,
    pub hp: f32,
    pub max_hp: f32,
    pub progress: f32,
    pub status: BuildStatus,
    pub powered: bool,
    pub heat: f32,
    pub tilt: Vec2,
    pub shake: f32,
    pub last_hit: f32,
    pub turret_cd: f32,
}

impl Building {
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
    let max_hp = kind.max_hp();
    let entity = commands
        .spawn((
            Building {
                kind,
                hp: if built { max_hp } else { 1.0 },
                max_hp,
                progress: if built { 1.0 } else { 0.0 },
                status: if built { BuildStatus::Built } else { BuildStatus::Blueprint },
                powered: true,
                heat: 0.0,
                tilt: Vec2::ZERO,
                shake: 0.0,
                last_hit: -99.0,
                turret_cd: 0.0,
            },
            Transform::from_translation(ground_pos(x, z, 0.0)),
            Visibility::default(),
        ))
        .id();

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

    match kind {
        BuildingType::Depot => {
            add_part(meshes.add(Cuboid::new(3.0, 0.2, 3.0)), shared.basalt.clone(), Vec3::new(0.0, 0.1, 0.0), Quat::IDENTITY, true);
            add_part(meshes.add(Cuboid::new(1.1, 0.9, 1.1)), shared.scrap.clone(), Vec3::new(-0.7, 0.65, -0.7), Quat::IDENTITY, false);
            add_part(meshes.add(Cuboid::new(1.1, 0.7, 1.1)), shared.rust.clone(), Vec3::new(0.7, 0.55, -0.7), Quat::IDENTITY, false);
            add_part(meshes.add(Cuboid::new(1.1, 0.8, 1.1)), shared.scrap.clone(), Vec3::new(-0.7, 0.6, 0.7), Quat::IDENTITY, false);
            add_part(meshes.add(Cuboid::new(1.1, 1.1, 1.1)), shared.rust.clone(), Vec3::new(0.7, 0.75, 0.7), Quat::IDENTITY, false);
        }
        BuildingType::Shelter => {
            add_part(meshes.add(Cuboid::new(3.0, 0.2, 3.0)), shared.sandstone.clone(), Vec3::new(0.0, 0.1, 0.0), Quat::IDENTITY, true);
            for (px, pz) in [(-1.3, -1.3), (1.3, -1.3), (-1.3, 1.3), (1.3, 1.3)] {
                add_part(meshes.add(Cylinder::new(0.09, 2.2)), shared.scrap.clone(), Vec3::new(px, 1.2, pz), Quat::IDENTITY, false);
            }
            add_part(meshes.add(Cuboid::new(3.4, 0.14, 1.7)), shared.rust.clone(), Vec3::new(0.0, 2.35, -0.8), Quat::from_rotation_x(0.25), false);
            add_part(meshes.add(Cuboid::new(3.4, 0.14, 1.7)), shared.rust.clone(), Vec3::new(0.0, 2.35, 0.8), Quat::from_rotation_x(-0.25), false);
        }
        BuildingType::Solar => {
            add_part(meshes.add(Cylinder::new(0.6, 0.4)), shared.basalt.clone(), Vec3::new(0.0, 0.2, 0.0), Quat::IDENTITY, true);
            add_part(meshes.add(Cylinder::new(0.16, 1.3)), shared.scrap.clone(), Vec3::new(0.0, 0.9, 0.0), Quat::IDENTITY, false);
            add_part(meshes.add(Cuboid::new(2.5, 0.1, 1.5)), shared.solar_panel.clone(), Vec3::new(0.0, 1.7, 0.0), Quat::from_rotation_x(0.45), false);
            add_part(meshes.add(Cuboid::new(2.6, 0.12, 0.12)), shared.amber.clone(), Vec3::new(0.0, 1.7, 0.0), Quat::from_rotation_x(0.45), false);
        }
        BuildingType::Condenser => {
            add_part(meshes.add(Cylinder::new(1.0, 0.4)), shared.basalt.clone(), Vec3::new(0.0, 0.2, 0.0), Quat::IDENTITY, true);
            add_part(meshes.add(Cylinder::new(0.55, 1.8)), shared.crystal.clone(), Vec3::new(0.0, 1.3, 0.0), Quat::IDENTITY, false);
            add_part(meshes.add(Sphere::new(0.62)), shared.scrap.clone(), Vec3::new(0.0, 2.2, 0.0), Quat::IDENTITY, false);
        }
        BuildingType::Campfire => {
            add_part(meshes.add(Torus::new(0.6, 0.9)), shared.basalt.clone(), Vec3::new(0.0, 0.15, 0.0), Quat::IDENTITY, true);
            add_part(meshes.add(Cone::new(0.45, 0.9)), shared.amber.clone(), Vec3::new(0.0, 0.55, 0.0), Quat::IDENTITY, false);
            commands.entity(entity).with_children(|p| {
                p.spawn((
                    PointLight { color: Color::srgb(1.0, 0.55, 0.2), intensity: 220_000.0, range: 16.0, ..default() },
                    Transform::from_xyz(0.0, 1.2, 0.0),
                ));
            });
        }
        BuildingType::Wall => {
            add_part(meshes.add(Cuboid::new(3.2, 0.9, 1.0)), shared.basalt.clone(), Vec3::new(0.0, 0.45, 0.0), Quat::IDENTITY, true);
            add_part(meshes.add(Cuboid::new(1.5, 0.9, 0.9)), shared.sandstone.clone(), Vec3::new(-0.8, 1.35, 0.0), Quat::IDENTITY, false);
            add_part(meshes.add(Cuboid::new(1.5, 0.9, 0.9)), shared.basalt.clone(), Vec3::new(0.8, 1.35, 0.0), Quat::IDENTITY, false);
        }
        BuildingType::Turret => {
            add_part(meshes.add(Cylinder::new(0.95, 0.8)), shared.basalt.clone(), Vec3::new(0.0, 0.4, 0.0), Quat::IDENTITY, true);
            add_part(meshes.add(Cylinder::new(0.42, 1.0)), shared.scrap.clone(), Vec3::new(0.0, 1.3, 0.0), Quat::IDENTITY, false);
            add_part(meshes.add(Cuboid::new(0.85, 0.55, 1.1)), shared.rust.clone(), Vec3::new(0.0, 2.0, 0.0), Quat::IDENTITY, false);
            add_part(meshes.add(Cylinder::new(0.12, 1.4)), shared.crystal.clone(), Vec3::new(0.0, 2.05, 0.8), Quat::from_rotation_x(std::f32::consts::FRAC_PI_2), false);
        }
        _ => {
            // Autres structures (Batterie, Pylône, Collecteur, Absorbeur, Ombrière, Cuisine, Infirmerie, Atelier)
            add_part(meshes.add(Cuboid::new(2.2, 0.3, 2.2)), shared.basalt.clone(), Vec3::new(0.0, 0.15, 0.0), Quat::IDENTITY, true);
            let top_mat = match kind {
                BuildingType::Battery | BuildingType::Pylon | BuildingType::Absorber | BuildingType::Collector => shared.crystal.clone(),
                BuildingType::Farm => shared.cactus.clone(),
                BuildingType::Kitchen | BuildingType::Workshop => shared.amber.clone(),
                _ => shared.scrap.clone(),
            };
            let h = if kind == BuildingType::Pylon { 3.4 } else { 1.4 };
            add_part(meshes.add(Cylinder::new(0.55, h)), shared.scrap.clone(), Vec3::new(0.0, 0.3 + h * 0.5, 0.0), Quat::IDENTITY, false);
            add_part(meshes.add(Sphere::new(0.45)), top_mat, Vec3::new(0.0, 0.5 + h, 0.0), Quat::IDENTITY, false);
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
    for (_, b, _) in &buildings {
        if b.status != BuildStatus::Built || b.hp_ratio() < 0.2 { continue; }
        let r = b.hp_ratio().powf(0.8);
        if b.kind == BuildingType::Solar { total_gen += b.kind.power_gen() * r * solar_mult; }
        else if b.kind == BuildingType::Collector { total_gen += b.kind.power_gen() * r; }
        total_use += b.kind.power_use();
    }
    let grid_ok = total_gen >= total_use;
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
                state.water += hours * 1.8 * e;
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
