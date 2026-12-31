use bevy::pbr::NotShadowCaster;
use bevy::prelude::*;
use bevy::render::mesh::{Indices, PrimitiveTopology};
use bevy::render::render_asset::RenderAssetUsages;
use rand::{Rng, SeedableRng};
use rand::rngs::StdRng;

use crate::shaders::{generate_sand_normal_image, OasisWaterMaterial, WaterUniforms};
use crate::buildings::Building;
use crate::map::{set_relief, MapCode, MapLayout};
use crate::props::{crystal_mesh, rock_mesh, tuft_mesh};
use crate::research::{Research, Species};
use crate::session::NewGameSet;
use crate::models::BuildingModels;
use crate::state::{ground_pos, height_at, AppScreen, MAP_HALF};

pub struct WorldPlugin;

impl Plugin for WorldPlugin {
    fn build(&self, app: &mut App) {
        let layout = app.world_mut().get_resource_or_init::<MapCode>().start();
        set_relief(layout.relief);
        app.insert_resource(layout)
            .add_systems(Startup, setup_materials)
            .add_systems(PostStartup, (spawn_scenery, spawn_world_objects))
            .add_systems(OnExit(AppScreen::MainMenu), change_map.in_set(NewGameSet::Clear))
            .add_systems(OnExit(AppScreen::MainMenu), (spawn_scenery, spawn_world_objects).in_set(NewGameSet::Spawn))
            .add_systems(Update, (animate_world, hide_deco_under_buildings));
    }
}

#[derive(Resource)]
pub struct SharedMaterials {
    pub scrap: Handle<StandardMaterial>,
    pub rust: Handle<StandardMaterial>,
    pub basalt: Handle<StandardMaterial>,
    pub sandstone: Handle<StandardMaterial>,
    pub crystal: Handle<StandardMaterial>,
    pub amber: Handle<StandardMaterial>,
    pub cactus: Handle<StandardMaterial>,
    pub nest: Handle<StandardMaterial>,
    pub solar_panel: Handle<StandardMaterial>,
    pub wood: Handle<StandardMaterial>,
    pub fabric: Handle<StandardMaterial>,
    pub red: Handle<StandardMaterial>,
    pub soil: Handle<StandardMaterial>,
    pub plant: Handle<StandardMaterial>,
    pub dry_grass: Handle<StandardMaterial>,
    pub palm_leaf: Handle<StandardMaterial>,
    pub gourd: Handle<StandardMaterial>,
    pub aloe: Handle<StandardMaterial>,
    pub petal: Handle<StandardMaterial>,
    pub berry: Handle<StandardMaterial>,
    pub sand: Handle<StandardMaterial>,
    pub models: BuildingModels,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum NodeKind {
    Scrap,
    Stone,
    Crystal,
    Cactus,
    /// Gourde des sables : réserve d'eau.
    Gourd,
    /// Aloès de verre : un kit médical par plante entière.
    Aloe,
    /// Lys-écho : sa cueillette apaise la Résonance.
    Lily,
    /// Buisson-braise : baies nourrissantes qui remontent le moral.
    Ember,
}

impl NodeKind {
    /// Espèce à étudier ; le cactus est déjà connu de l'équipage.
    pub fn species(self) -> Option<Species> {
        match self {
            Self::Gourd => Some(Species::Gourd),
            Self::Aloe => Some(Species::Aloe),
            Self::Lily => Some(Species::Lily),
            Self::Ember => Some(Species::Ember),
            _ => None,
        }
    }

    pub fn label(self, research: &Research) -> String {
        if let Some(species) = self.species() {
            let usage = if research.knows(species) {
                species.finding()
            } else if research.has_sample(species) {
                "Usage inconnu : echantillon a etudier au Bureau de recherche"
            } else {
                "Usage inconnu : a cueillir pour prelever un echantillon"
            };
            return format!("{}\n{usage}", research.name_of(species));
        }
        match self {
            Self::Scrap => "Epave metallique (Ferraille)",
            Self::Stone => "Rocher basalte (Roche)",
            Self::Crystal => "Gisement de cristal",
            _ => "Cactus d'oasis (Eau + Rations)",
        }
        .into()
    }

    pub fn is_plant(self) -> bool {
        !matches!(self, Self::Scrap | Self::Stone | Self::Crystal)
    }

    fn amount(self) -> f32 {
        match self {
            Self::Scrap | Self::Stone | Self::Crystal | Self::Cactus => 35.0,
            Self::Gourd | Self::Ember => 20.0,
            Self::Aloe => 12.0,
            Self::Lily => 10.0,
        }
    }
}

#[derive(Component)]
pub struct ResourceNode {
    pub kind: NodeKind,
    pub amount: f32,
    pub marked: bool,
}

#[derive(Component, Clone, serde::Serialize, serde::Deserialize)]
pub struct AlienNest {
    pub hp: f32,
    pub max_hp: f32,
    pub spawn_cd: f32,
    pub alive: bool,
}

#[derive(Component)]
pub struct Monolith {
    pub name: &'static str,
    pub progress: f32,
    pub active: bool,
    pub marked: bool,
}

/// Relief, eau, épave, mesas et végétation : reconstruits quand la carte change.
#[derive(Component)]
struct Scenery;

/// Herbe et cailloux, masqués là où un bâtiment est posé.
#[derive(Component)]
struct GroundDeco;

#[derive(Component)]
pub struct MonolithRing;

#[derive(Component)]
pub struct OasisWater;

fn build_terrain_mesh(oasis: Vec2) -> Mesh {
    let segs: usize = 160;
    let size = MAP_HALF * 2.0;
    let step = size / segs as f32;

    let count = (segs + 1) * (segs + 1);
    let mut positions = Vec::with_capacity(count);
    let mut normals = Vec::with_capacity(count);
    let mut uvs = Vec::with_capacity(count);
    let mut colors = Vec::with_capacity(count);

    for iz in 0..=segs {
        for ix in 0..=segs {
            let x = -MAP_HALF + ix as f32 * step;
            let z = -MAP_HALF + iz as f32 * step;
            let y = height_at(x, z);
            positions.push([x, y, z]);
            uvs.push([ix as f32 / segs as f32 * 24.0, iz as f32 / segs as f32 * 24.0]);

            // Normale lissée par différences finies
            let eps = 0.6;
            let hx = height_at(x + eps, z) - height_at(x - eps, z);
            let hz = height_at(x, z + eps) - height_at(x, z - eps);
            let n = Vec3::new(-hx, 2.0 * eps, -hz).normalize();
            normals.push([n.x, n.y, n.z]);

            // Mélange couleur par altitude + affleurements rocheux sur pentes raides + sable humide oasis
            let t = ((y + 3.0) / 9.0).clamp(0.0, 1.0);
            let low = Vec3::new(0.62, 0.31, 0.16);
            let mid = Vec3::new(0.86, 0.58, 0.35);
            let high = Vec3::new(0.95, 0.77, 0.54);
            let rock = Vec3::new(0.36, 0.23, 0.18);
            let wet = Vec3::new(0.43, 0.38, 0.28);

            let mut c = low.lerp(mid, t).lerp(high, (t - 0.62).max(0.0) * 2.0);
            let slope = 1.0 - n.y.min(1.0);
            if slope > 0.04 {
                c = c.lerp(rock, ((slope - 0.04) * 5.2).min(0.85));
            }
            let od = Vec2::new(x, z).distance(oasis);
            if od < 12.5 {
                c = c.lerp(wet, (1.0 - od / 12.5) * 0.72);
            }
            colors.push([c.x, c.y, c.z, 1.0]);
        }
    }

    let mut indices = Vec::with_capacity(segs * segs * 6);
    let stride = (segs + 1) as u32;
    for iz in 0..segs as u32 {
        for ix in 0..segs as u32 {
            let a = iz * stride + ix;
            let b = a + 1;
            let c = a + stride;
            let d = c + 1;
            indices.extend_from_slice(&[a, c, b, b, c, d]);
        }
    }

    let mut mesh = Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::default());
    mesh.insert_attribute(Mesh::ATTRIBUTE_POSITION, positions);
    mesh.insert_attribute(Mesh::ATTRIBUTE_NORMAL, normals);
    mesh.insert_attribute(Mesh::ATTRIBUTE_UV_0, uvs);
    mesh.insert_attribute(Mesh::ATTRIBUTE_COLOR, colors);
    mesh.insert_indices(Indices::U32(indices));
    let _ = mesh.generate_tangents();
    mesh
}

fn setup_materials(
    mut commands: Commands,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut images: ResMut<Assets<Image>>,
    assets: Res<AssetServer>,
) {
    let sand_normal = images.add(generate_sand_normal_image());
    let mut matte = |r: f32, g: f32, b: f32, double_sided: bool| {
        materials.add(StandardMaterial {
            base_color: Color::srgb(r, g, b),
            perceptual_roughness: 0.92,
            double_sided,
            cull_mode: if double_sided { None } else { Some(bevy::render::render_resource::Face::Back) },
            ..default()
        })
    };
    let wood = matte(0.36, 0.26, 0.18, false);
    let fabric = matte(0.86, 0.80, 0.68, false);
    let red = matte(0.76, 0.16, 0.13, false);
    let soil = matte(0.34, 0.20, 0.13, false);
    let plant = matte(0.42, 0.66, 0.24, true);
    let dry_grass = matte(0.72, 0.58, 0.27, true);
    let gourd = matte(0.90, 0.62, 0.30, false);
    let crystal = materials.add(StandardMaterial {
        base_color: Color::srgba(0.24, 0.96, 0.90, 0.92),
        emissive: LinearRgba::rgb(0.4, 3.2, 3.0),
        perceptual_roughness: 0.12,
        metallic: 0.1,
        alpha_mode: AlphaMode::Blend,
        ..default()
    });
    let amber = materials.add(StandardMaterial {
        base_color: Color::srgb(1.0, 0.72, 0.25),
        emissive: LinearRgba::rgb(3.2, 1.5, 0.2),
        perceptual_roughness: 0.18,
        ..default()
    });
    let (models, raw_textures) = BuildingModels::load(&assets, &mut materials, &crystal, &amber);
    commands.insert_resource(raw_textures);
    commands.insert_resource(SharedMaterials {
        models,
        gourd,
        aloe: materials.add(StandardMaterial {
            base_color: Color::srgb(0.38, 0.78, 0.66),
            emissive: LinearRgba::rgb(0.02, 0.16, 0.12),
            perceptual_roughness: 0.22,
            ..default()
        }),
        petal: materials.add(StandardMaterial {
            base_color: Color::srgb(0.66, 0.46, 0.96),
            emissive: LinearRgba::rgb(0.9, 0.35, 2.2),
            perceptual_roughness: 0.5,
            ..default()
        }),
        berry: materials.add(StandardMaterial {
            base_color: Color::srgb(1.0, 0.36, 0.12),
            emissive: LinearRgba::rgb(2.4, 0.5, 0.08),
            perceptual_roughness: 0.4,
            ..default()
        }),
        palm_leaf: materials.add(StandardMaterial {
            base_color: Color::srgb(0.24, 0.56, 0.26),
            perceptual_roughness: 0.7,
            double_sided: true,
            cull_mode: None,
            ..default()
        }),
        sand: materials.add(StandardMaterial {
            base_color: Color::WHITE,
            normal_map_texture: Some(sand_normal),
            perceptual_roughness: 0.90,
            metallic: 0.04,
            ..default()
        }),
        wood,
        fabric,
        red,
        soil,
        plant,
        dry_grass,
        scrap: materials.add(StandardMaterial {
            base_color: Color::srgb(0.62, 0.66, 0.70),
            metallic: 0.78,
            perceptual_roughness: 0.38,
            ..default()
        }),
        rust: materials.add(StandardMaterial {
            base_color: Color::srgb(0.56, 0.32, 0.18),
            metallic: 0.35,
            perceptual_roughness: 0.68,
            ..default()
        }),
        basalt: materials.add(StandardMaterial {
            base_color: Color::srgb(0.28, 0.22, 0.20),
            perceptual_roughness: 0.90,
            ..default()
        }),
        sandstone: materials.add(StandardMaterial {
            base_color: Color::srgb(0.76, 0.50, 0.30),
            perceptual_roughness: 0.88,
            ..default()
        }),
        crystal,
        amber,
        cactus: materials.add(StandardMaterial {
            base_color: Color::srgb(0.36, 0.56, 0.28),
            perceptual_roughness: 0.8,
            ..default()
        }),
        nest: materials.add(StandardMaterial {
            base_color: Color::srgb(0.38, 0.12, 0.26),
            emissive: LinearRgba::rgb(2.0, 0.25, 0.9),
            perceptual_roughness: 0.55,
            ..default()
        }),
        solar_panel: materials.add(StandardMaterial {
            base_color: Color::srgb(0.10, 0.26, 0.48),
            metallic: 0.72,
            perceptual_roughness: 0.18,
            ..default()
        }),
    });
}

/// Nouvelle partie : la carte demandée au menu remplace l'ancienne.
fn change_map(
    mut commands: Commands,
    mut code: ResMut<MapCode>,
    mut layout: ResMut<MapLayout>,
    scenery: Query<Entity, With<Scenery>>,
) {
    *layout = code.start();
    set_relief(layout.relief);
    for e in &scenery {
        commands.entity(e).despawn_recursive();
    }
}

fn spawn_scenery(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut water_mats: ResMut<Assets<OasisWaterMaterial>>,
    shared: Res<SharedMaterials>,
    layout: Res<MapLayout>,
) {
    let oasis = layout.relief.oasis;

    // 1. Terrain désertique PBR avec Normal Map tangente d'ondulations de dunes
    commands.spawn((
        Scenery,
        Mesh3d(meshes.add(build_terrain_mesh(oasis))),
        MeshMaterial3d(shared.sand.clone()),
        Transform::default(),
    ));

    // 2. Oasis cristalline avec Shader WGSL animé (caustiques, Fresnel, écume)
    let oy = height_at(oasis.x, oasis.y);
    let oasis_mat = water_mats.add(OasisWaterMaterial {
        uniforms: WaterUniforms {
            time: 0.0,
            _pad0: 0.0,
            _pad1: 0.0,
            _pad2: 0.0,
            sun_dir: Vec4::new(0.5, 0.8, 0.3, 0.0),
            sky_color: Vec4::new(0.55, 0.75, 0.90, 1.0),
            center: Vec4::new(oasis.x, oy, oasis.y, 0.0),
        },
    });
    commands.spawn((
        Scenery,
        OasisWater,
        Mesh3d(meshes.add(Cylinder::new(7.0, 0.16))),
        MeshMaterial3d(oasis_mat),
        Transform::from_xyz(oasis.x, oy + 0.36, oasis.y),
    ));

    let mut rng = StdRng::seed_from_u64(layout.seed);
    let palm_crown = meshes.add(tuft_mesh(11, 1.7, 1.5, 21));
    let palm_droop = meshes.add(tuft_mesh(12, 2.1, 1.6, 22));
    for i in 0..6 {
        let a = (i as f32 / 6.0) * std::f32::consts::TAU + 0.3;
        let d = 7.0 + rng.gen_range(0.0..2.2);
        let palm = oasis + Vec2::from_angle(a) * d;
        commands
            .spawn((Scenery, Transform::from_translation(ground_pos(palm.x, palm.y, 0.0)), Visibility::default()))
            .with_children(|p| {
                p.spawn((
                    Mesh3d(meshes.add(ConicalFrustum { radius_top: 0.13, radius_bottom: 0.26, height: 3.8 })),
                    MeshMaterial3d(shared.wood.clone()),
                    Transform::from_xyz(0.0, 1.9, 0.0),
                ));
                p.spawn((
                    Mesh3d(palm_crown.clone()),
                    MeshMaterial3d(shared.palm_leaf.clone()),
                    Transform::from_xyz(0.0, 3.6, 0.0),
                ));
                p.spawn((
                    Mesh3d(palm_droop.clone()),
                    MeshMaterial3d(shared.palm_leaf.clone()),
                    // Palmes retombantes : la couronne est aplatie et inversée
                    Transform::from_xyz(0.0, 3.85, 0.0).with_scale(Vec3::new(1.0, -0.55, 1.0)),
                ));
                p.spawn((
                    Mesh3d(meshes.add(Sphere::new(0.2))),
                    MeshMaterial3d(shared.amber.clone()),
                    Transform::from_xyz(0.18, 3.6, 0.1),
                ));
            });
    }

    // 3. Épave du vaisseau
    commands
        .spawn((
            Scenery,
            Transform::from_translation(ground_pos(layout.wreck.x, layout.wreck.y, -0.4))
                .with_rotation(Quat::from_rotation_z(1.25)),
            Visibility::default(),
        ))
        .with_children(|p| {
            p.spawn((
                Mesh3d(meshes.add(Cylinder::new(2.0, 10.0))),
                MeshMaterial3d(shared.scrap.clone()),
                Transform::from_xyz(0.0, 1.0, 0.0),
            ));
            p.spawn((
                Mesh3d(meshes.add(Cuboid::new(0.35, 3.0, 4.0))),
                MeshMaterial3d(shared.rust.clone()),
                Transform::from_xyz(0.0, -2.5, 1.8),
            ));
        });

    // 4. Mesas stratifiées à 2 étages
    for mesa in &layout.mesas {
        let (r, h) = (mesa.radius, mesa.height);
        commands
            .spawn((Scenery, Transform::from_translation(ground_pos(mesa.pos.x, mesa.pos.y, -0.8)), Visibility::default()))
            .with_children(|p| {
                p.spawn((
                    Mesh3d(meshes.add(Cylinder::new(r, h * 0.55))),
                    MeshMaterial3d(shared.sandstone.clone()),
                    Transform::from_xyz(0.0, h * 0.27, 0.0),
                ));
                p.spawn((
                    Mesh3d(meshes.add(Cylinder::new(r * 0.65, h * 0.5))),
                    MeshMaterial3d(shared.basalt.clone()),
                    Transform::from_xyz(0.0, h * 0.72, 0.0),
                ));
            });
    }

    // 5. Végétation sèche, verdure de l'oasis et cailloux (décor sans effet sur le jeu)
    let mut deco = StdRng::seed_from_u64(layout.seed ^ 4242);
    let tufts: Vec<_> = (0..4).map(|i| meshes.add(tuft_mesh(9, 0.42, 0.62, 100 + i))).collect();
    let pebbles: Vec<_> = (0..4).map(|i| meshes.add(rock_mesh(0.28, 200 + i))).collect();
    for i in 0..620 {
        let near_oasis = i < 150;
        let a = deco.gen_range(0.0..std::f32::consts::TAU);
        let (x, z) = if near_oasis {
            let d = deco.gen_range(7.2..12.5);
            (oasis.x + a.cos() * d, oasis.y + a.sin() * d)
        } else {
            // Répartition par bosquets : l'herbe évite les crêtes de dunes
            let d = deco.gen_range(9.0..98.0);
            (a.cos() * d, a.sin() * d)
        };
        let grass = near_oasis || i % 4 != 0;
        let clumps = if grass { deco.gen_range(1..4) } else { 1 };
        for _ in 0..clumps {
            let (gx, gz) = (x + deco.gen_range(-0.9..0.9), z + deco.gen_range(-0.9..0.9));
            let scale = deco.gen_range(0.7..1.5);
            if oasis.distance(Vec2::new(gx, gz)) < 6.8 {
                continue;
            }
            let (mesh, mat) = if grass {
                let mat = if near_oasis { shared.plant.clone() } else { shared.dry_grass.clone() };
                (tufts[deco.gen_range(0..tufts.len())].clone(), mat)
            } else {
                let mat = if i % 8 == 0 { shared.basalt.clone() } else { shared.sandstone.clone() };
                (pebbles[deco.gen_range(0..pebbles.len())].clone(), mat)
            };
            commands.spawn((
                Mesh3d(mesh),
                MeshMaterial3d(mat),
                NotShadowCaster,
                Scenery,
                GroundDeco,
                Transform::from_translation(ground_pos(gx, gz, -0.03))
                    .with_rotation(Quat::from_rotation_y(deco.gen_range(0.0..6.28)))
                    .with_scale(Vec3::splat(scale)),
            ));
        }
    }
}

/// Contenu interactif de la carte, recréé à chaque nouvelle partie.
fn spawn_world_objects(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    shared: Res<SharedMaterials>,
    layout: Res<MapLayout>,
) {
    // 5. Ressources dispersées et plantes
    let mut variant: u64 = 0;
    let mut spawn_node = |kind: NodeKind, x: f32, z: f32, marked: bool| {
        // Chaque gisement est un petit assemblage : (maillage, matériau, position, rotation)
        variant += 1;
        let v = variant as f32;
        let parts: Vec<(Handle<Mesh>, Handle<StandardMaterial>, Vec3, Quat)> = match kind {
            NodeKind::Crystal => [(0.34, 2.3, 0.0, 0.0), (0.24, 1.6, 0.42, 0.38), (0.20, 1.2, -0.38, -0.45), (0.16, 0.9, 0.1, 0.6)]
                .into_iter()
                .enumerate()
                .map(|(i, (r, h, x, tilt))| {
                    let turn = Quat::from_rotation_y(v + i as f32 * 1.9);
                    (meshes.add(crystal_mesh(r, h)), shared.crystal.clone(), turn * Vec3::new(x, -0.1, 0.0), turn * Quat::from_rotation_z(-tilt))
                })
                .collect(),
            NodeKind::Stone => vec![
                (meshes.add(rock_mesh(1.05, variant)), shared.basalt.clone(), Vec3::new(0.0, 0.35, 0.0), Quat::from_rotation_y(v)),
                (meshes.add(rock_mesh(0.55, variant + 50)), shared.basalt.clone(), Vec3::new(0.95, 0.15, 0.35), Quat::from_rotation_y(v * 2.0)),
            ],
            NodeKind::Scrap => vec![
                (meshes.add(Cuboid::new(1.5, 0.08, 1.0)), shared.scrap.clone(), Vec3::new(0.0, 0.22, 0.0), Quat::from_euler(EulerRot::XYZ, 0.2, v, 0.12)),
                (meshes.add(Cuboid::new(0.9, 0.08, 1.2)), shared.rust.clone(), Vec3::new(0.35, 0.42, 0.1), Quat::from_euler(EulerRot::XYZ, -0.3, v * 1.7, 0.35)),
                (meshes.add(Cylinder::new(0.13, 1.5)), shared.scrap.clone(), Vec3::new(-0.3, 0.35, 0.2), Quat::from_euler(EulerRot::XYZ, 1.2, v, 0.4)),
                (meshes.add(Torus::new(0.2, 0.34)), shared.rust.clone(), Vec3::new(-0.6, 0.15, -0.4), Quat::from_rotation_x(0.3)),
            ],
            NodeKind::Cactus => vec![
                (meshes.add(Capsule3d::new(0.27, 1.7)), shared.cactus.clone(), Vec3::new(0.0, 0.95, 0.0), Quat::IDENTITY),
                (meshes.add(Capsule3d::new(0.15, 0.4)), shared.cactus.clone(), Vec3::new(0.38, 0.95, 0.0), Quat::from_rotation_z(1.3)),
                (meshes.add(Capsule3d::new(0.15, 0.6)), shared.cactus.clone(), Vec3::new(0.60, 1.30, 0.0), Quat::IDENTITY),
                (meshes.add(Capsule3d::new(0.13, 0.3)), shared.cactus.clone(), Vec3::new(-0.34, 1.25, 0.0), Quat::from_rotation_z(-1.3)),
                (meshes.add(Capsule3d::new(0.13, 0.45)), shared.cactus.clone(), Vec3::new(-0.52, 1.55, 0.0), Quat::IDENTITY),
                (meshes.add(Sphere::new(0.13)), shared.red.clone(), Vec3::new(0.0, 2.1, 0.0), Quat::IDENTITY),
            ],
            NodeKind::Gourd => [(0.62, 0.0, 0.0), (0.44, 0.85, 0.35), (0.34, -0.55, 0.62)]
                .into_iter()
                .flat_map(|(r, x, z)| {
                    let pos = Quat::from_rotation_y(v) * Vec3::new(x, r * 0.72, z);
                    [
                        (meshes.add(Sphere::new(r)), shared.gourd.clone(), pos, Quat::IDENTITY),
                        (meshes.add(Cylinder::new(r * 0.14, r * 0.5)), shared.wood.clone(), pos + Vec3::Y * r * 1.1, Quat::from_rotation_z(0.25)),
                        (meshes.add(tuft_mesh(7, r * 1.3, r * 0.8, variant)), shared.plant.clone(), pos + Vec3::Y * r * 0.95, Quat::IDENTITY),
                    ]
                })
                .collect(),
            NodeKind::Aloe => (0..14)
                .map(|i| {
                    // Deux couronnes de feuilles épaisses, la seconde plus dressée
                    let (tilt, len) = if i < 9 { (0.95, 1.05) } else { (0.40, 1.25) };
                    let rot = Quat::from_rotation_y(v + i as f32 * 0.72) * Quat::from_rotation_z(-tilt);
                    (meshes.add(Cone::new(0.13, len)), shared.aloe.clone(), rot * Vec3::Y * len * 0.5, rot)
                })
                .collect(),
            NodeKind::Lily => {
                let mut parts = vec![
                    (meshes.add(Cylinder::new(0.05, 1.3)), shared.plant.clone(), Vec3::Y * 0.65, Quat::IDENTITY),
                    (meshes.add(tuft_mesh(8, 0.6, 0.7, variant)), shared.plant.clone(), Vec3::ZERO, Quat::IDENTITY),
                    (meshes.add(Sphere::new(0.13)), shared.amber.clone(), Vec3::Y * 1.42, Quat::IDENTITY),
                ];
                parts.extend((0..6).map(|i| {
                    let rot = Quat::from_rotation_y(v + i as f32 * 1.047) * Quat::from_rotation_z(-0.95);
                    (meshes.add(Cone::new(0.16, 0.75)), shared.petal.clone(), Vec3::Y * 1.3 + rot * Vec3::Y * 0.4, rot)
                }));
                parts
            }
            NodeKind::Ember => {
                let mut parts = vec![
                    (meshes.add(rock_mesh(0.68, variant)), shared.palm_leaf.clone(), Vec3::Y * 0.5, Quat::IDENTITY),
                    (meshes.add(rock_mesh(0.46, variant + 9)), shared.palm_leaf.clone(), Quat::from_rotation_y(v) * Vec3::new(0.62, 0.35, 0.0), Quat::IDENTITY),
                ];
                parts.extend((0..11).map(|i| {
                    let dir = Quat::from_rotation_y(i as f32 * 2.4) * Quat::from_rotation_z(-0.25 - i as f32 * 0.11) * Vec3::Y;
                    (meshes.add(Sphere::new(0.10)), shared.berry.clone(), Vec3::Y * 0.5 + dir * Vec3::new(0.70, 0.54, 0.70), Quat::IDENTITY)
                }));
                parts
            }
        };
        commands
            .spawn((
                ResourceNode { kind, amount: kind.amount(), marked },
                Transform::from_translation(ground_pos(x, z, 0.0)),
                Visibility::default(),
            ))
            .with_children(|p| {
                for (mesh, mat, pos, rot) in parts {
                    p.spawn((Mesh3d(mesh), MeshMaterial3d(mat), Transform::from_translation(pos).with_rotation(rot)));
                }
            });
    };

    for d in &layout.deposits {
        spawn_node(d.kind, d.pos.x, d.pos.y, d.marked);
    }

    // 6. 3 Nids cristallins réels
    for (i, nest) in layout.nests.iter().enumerate() {
        let (x, z) = (nest.x, nest.y);
        commands
            .spawn((
                AlienNest { hp: 400.0, max_hp: 400.0, spawn_cd: 25.0, alive: true },
                Transform::from_translation(ground_pos(x, z, 0.0)),
                Visibility::default(),
            ))
            .with_children(|p| {
                p.spawn((
                    Mesh3d(meshes.add(Sphere::new(3.0))),
                    MeshMaterial3d(shared.nest.clone()),
                    Transform::from_scale(Vec3::new(1.0, 0.55, 1.0)),
                ));
                for k in 0..7 {
                    let turn = Quat::from_rotation_y(k as f32 * 0.9 + i as f32);
                    p.spawn((
                        Mesh3d(meshes.add(crystal_mesh(0.42, 2.4 + (k % 3) as f32 * 0.7))),
                        MeshMaterial3d(shared.nest.clone()),
                        Transform::from_translation(turn * Vec3::new(2.1, 0.3, 0.0)).with_rotation(turn * Quat::from_rotation_z(-0.55)),
                    ));
                }
                p.spawn((
                    PointLight {
                        color: Color::srgb(1.0, 0.2, 0.55),
                        intensity: 280_000.0,
                        range: 22.0,
                        ..default()
                    },
                    Transform::from_xyz(0.0, 3.0, 0.0),
                ));
            });
    }

    // 7. 3 Monolithes anciens
    for &(name, Vec2 { x, y: z }) in &layout.monoliths {
        commands
            .spawn((
                Monolith { name, progress: 0.0, active: false, marked: false },
                Transform::from_translation(ground_pos(x, z, 0.0)),
                Visibility::default(),
            ))
            .with_children(|p| {
                p.spawn((
                    Mesh3d(meshes.add(Cylinder::new(1.2, 9.0))),
                    MeshMaterial3d(shared.basalt.clone()),
                    Transform::from_xyz(0.0, 4.5, 0.0),
                ));
                p.spawn((
                    MonolithRing,
                    Mesh3d(meshes.add(Torus::new(1.5, 2.0))),
                    MeshMaterial3d(shared.crystal.clone()),
                    Transform::from_xyz(0.0, 6.5, 0.0),
                ));
                p.spawn((
                    PointLight {
                        color: Color::srgb(0.25, 0.96, 0.91),
                        intensity: 240_000.0,
                        range: 24.0,
                        ..default()
                    },
                    Transform::from_xyz(0.0, 7.0, 0.0),
                ));
            });
    }
}

fn hide_deco_under_buildings(
    placed: Query<&Transform, Added<Building>>,
    mut deco: Query<(&Transform, &mut Visibility), (With<GroundDeco>, Without<Building>)>,
) {
    for site in &placed {
        for (tr, mut vis) in &mut deco {
            if tr.translation.xz().distance(site.translation.xz()) < 2.9 {
                *vis = Visibility::Hidden;
            }
        }
    }
}

fn animate_world(
    time: Res<Time>,
    layout: Res<MapLayout>,
    mut rings: Query<&mut Transform, With<MonolithRing>>,
    mut water: Query<&mut Transform, (With<OasisWater>, Without<MonolithRing>)>,
) {
    let t = time.elapsed_secs();
    for mut tr in &mut rings {
        tr.rotate_y(time.delta_secs() * 0.9);
    }
    for mut w in &mut water {
        w.translation.y = height_at(layout.relief.oasis.x, layout.relief.oasis.y) + 0.35 + (t * 2.0).sin() * 0.04;
    }
}
