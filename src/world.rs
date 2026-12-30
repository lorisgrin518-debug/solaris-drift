use bevy::prelude::*;
use bevy::render::mesh::{Indices, PrimitiveTopology};
use bevy::render::render_asset::RenderAssetUsages;
use rand::{Rng, SeedableRng};
use rand::rngs::StdRng;

use crate::shaders::{generate_sand_normal_image, OasisWaterMaterial, WaterUniforms};
use crate::session::NewGameSet;
use crate::state::{ground_pos, height_at, AppScreen, MAP_HALF};

pub struct WorldPlugin;

impl Plugin for WorldPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(Startup, setup_world)
            .add_systems(PostStartup, spawn_world_objects)
            .add_systems(OnExit(AppScreen::MainMenu), spawn_world_objects.in_set(NewGameSet::Spawn))
            .add_systems(Update, animate_world);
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
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum NodeKind {
    Scrap,
    Stone,
    Crystal,
    Cactus,
}

#[derive(Component)]
pub struct ResourceNode {
    pub kind: NodeKind,
    pub amount: f32,
    pub marked: bool,
}

#[derive(Component)]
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

/// Générateur pris juste après le décor : chaque nouvelle partie retrouve la même carte.
#[derive(Resource)]
struct WorldRng(StdRng);

#[derive(Component)]
pub struct MonolithRing;

#[derive(Component)]
pub struct OasisWater;

fn build_terrain_mesh() -> Mesh {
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
            let od = (x + 18.0).hypot(z - 12.0);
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

fn setup_world(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut images: ResMut<Assets<Image>>,
    mut water_mats: ResMut<Assets<OasisWaterMaterial>>,
) {
    let sand_normal = images.add(generate_sand_normal_image());
    let shared = SharedMaterials {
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
        crystal: materials.add(StandardMaterial {
            base_color: Color::srgba(0.24, 0.96, 0.90, 0.92),
            emissive: LinearRgba::rgb(0.4, 3.2, 3.0),
            perceptual_roughness: 0.12,
            metallic: 0.1,
            alpha_mode: AlphaMode::Blend,
            ..default()
        }),
        amber: materials.add(StandardMaterial {
            base_color: Color::srgb(1.0, 0.72, 0.25),
            emissive: LinearRgba::rgb(3.2, 1.5, 0.2),
            perceptual_roughness: 0.18,
            ..default()
        }),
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
    };

    // 1. Terrain désertique PBR avec Normal Map tangente d'ondulations de dunes
    commands.spawn((
        Mesh3d(meshes.add(build_terrain_mesh())),
        MeshMaterial3d(materials.add(StandardMaterial {
            base_color: Color::WHITE,
            normal_map_texture: Some(sand_normal),
            perceptual_roughness: 0.90,
            metallic: 0.04,
            ..default()
        })),
        Transform::default(),
    ));

    // 2. Oasis cristalline (-18, 12) avec Shader WGSL animé (caustiques, Fresnel, écume)
    let oy = height_at(-18.0, 12.0);
    let oasis_mat = water_mats.add(OasisWaterMaterial {
        uniforms: WaterUniforms {
            time: 0.0,
            _pad0: 0.0,
            _pad1: 0.0,
            _pad2: 0.0,
            sun_dir: Vec4::new(0.5, 0.8, 0.3, 0.0),
            sky_color: Vec4::new(0.55, 0.75, 0.90, 1.0),
            center: Vec4::new(-18.0, oy, 12.0, 0.0),
        },
    });
    commands.spawn((
        OasisWater,
        Mesh3d(meshes.add(Cylinder::new(7.0, 0.16))),
        MeshMaterial3d(oasis_mat),
        Transform::from_xyz(-18.0, oy + 0.36, 12.0),
    ));

    let mut rng = StdRng::seed_from_u64(1337);
    let palm_leaf = materials.add(StandardMaterial {
        base_color: Color::srgb(0.22, 0.60, 0.38),
        perceptual_roughness: 0.68,
        ..default()
    });
    for i in 0..6 {
        let a = (i as f32 / 6.0) * std::f32::consts::TAU + 0.3;
        let d = 7.0 + rng.gen_range(0.0..2.2);
        let px = -18.0 + a.cos() * d;
        let pz = 12.0 + a.sin() * d;
        commands
            .spawn((Transform::from_translation(ground_pos(px, pz, 0.0)), Visibility::default()))
            .with_children(|p| {
                p.spawn((
                    Mesh3d(meshes.add(Cylinder::new(0.18, 3.8))),
                    MeshMaterial3d(shared.sandstone.clone()),
                    Transform::from_xyz(0.0, 1.9, 0.0),
                ));
                p.spawn((
                    Mesh3d(meshes.add(Cone::new(1.5, 1.8))),
                    MeshMaterial3d(palm_leaf.clone()),
                    Transform::from_xyz(0.0, 3.9, 0.0),
                ));
                p.spawn((
                    Mesh3d(meshes.add(Sphere::new(0.22))),
                    MeshMaterial3d(shared.crystal.clone()),
                    Transform::from_xyz(0.0, 4.9, 0.0),
                ));
            });
    }

    // 3. Épave du vaisseau (14, -10)
    commands
        .spawn((
            Transform::from_translation(ground_pos(14.0, -10.0, -0.4))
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
    for _ in 0..14 {
        let a = rng.gen_range(0.0..std::f32::consts::TAU);
        let d = rng.gen_range(46.0..102.0);
        let x = a.cos() * d;
        let z = a.sin() * d;
        let h = rng.gen_range(4.5..12.0);
        let r = rng.gen_range(4.0..7.5);
        commands
            .spawn((Transform::from_translation(ground_pos(x, z, -0.8)), Visibility::default()))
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

    commands.insert_resource(WorldRng(rng));
    commands.insert_resource(shared);
}

/// Contenu interactif de la carte, recréé à chaque nouvelle partie.
fn spawn_world_objects(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    shared: Res<SharedMaterials>,
    world_rng: Res<WorldRng>,
) {
    let mut rng = world_rng.0.clone();

    // 5. Ressources dispersées (ferraille, roche, cristaux, cactus)
    let mut spawn_node = |kind: NodeKind, x: f32, z: f32, marked: bool| {
        let (mesh, mat, y) = match kind {
            NodeKind::Crystal => (meshes.add(Cone::new(0.65, 2.2)), shared.crystal.clone(), 1.0),
            NodeKind::Stone => (meshes.add(Sphere::new(0.95)), shared.basalt.clone(), 0.5),
            NodeKind::Scrap => (meshes.add(Cuboid::new(1.2, 0.6, 1.0)), shared.scrap.clone(), 0.3),
            NodeKind::Cactus => (meshes.add(Cylinder::new(0.32, 2.1)), shared.cactus.clone(), 1.0),
        };
        commands.spawn((
            ResourceNode { kind, amount: 35.0, marked },
            Mesh3d(mesh),
            MeshMaterial3d(mat),
            Transform::from_translation(ground_pos(x, z, y)),
        ));
    };

    for _ in 0..14 {
        let a = rng.gen_range(0.0..std::f32::consts::TAU);
        let d = rng.gen_range(10.0..85.0);
        let x = a.cos() * d;
        let z = a.sin() * d;
        spawn_node(NodeKind::Stone, x, z, d < 24.0);
    }
    for _ in 0..12 {
        let a = rng.gen_range(0.0..std::f32::consts::TAU);
        let d = rng.gen_range(14.0..90.0);
        let x = a.cos() * d;
        let z = a.sin() * d;
        spawn_node(NodeKind::Crystal, x, z, d < 24.0);
    }
    for _ in 0..12 {
        let a = rng.gen_range(0.0..std::f32::consts::TAU);
        let d = rng.gen_range(9.0..80.0);
        let x = a.cos() * d;
        let z = a.sin() * d;
        spawn_node(NodeKind::Cactus, x, z, d < 24.0);
    }
    for _ in 0..10 {
        let x = 14.0 + rng.gen_range(-12.0..12.0);
        let z = -10.0 + rng.gen_range(-12.0..12.0);
        spawn_node(NodeKind::Scrap, x, z, true);
    }

    // 6. 3 Nids cristallins réels
    for i in 0..3 {
        let a = (i as f32 / 3.0) * std::f32::consts::TAU + 0.6;
        let d = 64.0 + rng.gen_range(0.0..16.0);
        let x = a.cos() * d;
        let z = a.sin() * d;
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
    let monos = [
        ("Monolithe Nord", -12.0, -58.0),
        ("Monolithe Est", 58.0, 12.0),
        ("Monolithe Sud-Ouest", -52.0, 46.0),
    ];
    for (name, x, z) in monos {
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

fn animate_world(
    time: Res<Time>,
    mut rings: Query<&mut Transform, With<MonolithRing>>,
    mut water: Query<&mut Transform, (With<OasisWater>, Without<MonolithRing>)>,
) {
    let t = time.elapsed_secs();
    for mut tr in &mut rings {
        tr.rotate_y(time.delta_secs() * 0.9);
    }
    for mut w in &mut water {
        w.translation.y = height_at(-18.0, 12.0) + 0.35 + (t * 2.0).sin() * 0.04;
    }
}
