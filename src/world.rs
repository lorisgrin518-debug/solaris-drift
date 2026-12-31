use bevy::pbr::NotShadowCaster;
use bevy::prelude::*;
use bevy::render::mesh::{Indices, PrimitiveTopology};
use bevy::render::render_asset::RenderAssetUsages;
use rand::{Rng, SeedableRng};
use rand::rngs::StdRng;

use crate::shaders::{generate_sand_normal_image, OasisWaterMaterial, WaterUniforms};
use crate::awakening::{oasis_growth, plant_sprouts, DryTuft, Ground};
use crate::buildings::Building;
use crate::map::{set_relief, MapCode, MapLayout};
use crate::research::{Research, Species};
use crate::session::NewGameSet;
use crate::models::BuildingModels;
use crate::state::{ground_pos, height_at, AppScreen, ColonyState, MAP_HALF};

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
    pub basalt: Handle<StandardMaterial>,
    pub crystal: Handle<StandardMaterial>,
    pub wood: Handle<StandardMaterial>,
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

    /// Eau tirée d'une unité de cette plante ; une gourde inconnue ne se boit pas.
    pub fn juice(self, research: &Research) -> f32 {
        match self {
            Self::Cactus => 0.6,
            Self::Gourd if research.knows(Species::Gourd) => 1.4,
            _ => 0.0,
        }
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
pub struct Scenery;

/// Herbe et cailloux, masqués là où un bâtiment est posé.
#[derive(Component)]
pub struct GroundDeco;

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
        sand: materials.add(StandardMaterial {
            base_color: Color::WHITE,
            normal_map_texture: Some(sand_normal),
            perceptual_roughness: 0.90,
            metallic: 0.04,
            ..default()
        }),
        wood,
        scrap: materials.add(StandardMaterial {
            base_color: Color::srgb(0.62, 0.66, 0.70),
            metallic: 0.78,
            perceptual_roughness: 0.38,
            ..default()
        }),
        basalt: materials.add(StandardMaterial {
            base_color: Color::srgb(0.28, 0.22, 0.20),
            perceptual_roughness: 0.90,
            ..default()
        }),
        crystal,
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
    let terrain = build_terrain_mesh(oasis);
    let ground = Ground::new(&terrain, oasis).expect("terrain sans couleurs");
    commands.spawn((
        Scenery,
        ground,
        Mesh3d(meshes.add(terrain)),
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
    for i in 0..6 {
        let a = (i as f32 / 6.0) * std::f32::consts::TAU + 0.3;
        let d = 7.0 + rng.gen_range(0.0..2.2);
        let palm = oasis + Vec2::from_angle(a) * d;
        for (mesh, mat, _) in shared.models.decor(["palmier1", "palmier2"][i % 2]) {
            commands.spawn((
                Scenery,
                mesh,
                mat,
                Transform::from_translation(ground_pos(palm.x, palm.y, 0.0))
                    .with_rotation(Quat::from_rotation_y(i as f32 * 2.3))
                    .with_scale(Vec3::splat(rng.gen_range(0.9..1.2))),
            ));
        }
    }

    // 3. Épave du vaisseau, couchée et à demi enfouie
    let half = 3.6;
    let slope = (height_at(layout.wreck.x - half, layout.wreck.y) - height_at(layout.wreck.x + half, layout.wreck.y)) / (2.0 * half);
    commands
        .spawn((
            Scenery,
            Transform::from_translation(ground_pos(layout.wreck.x, layout.wreck.y, -0.1))
                .with_rotation(Quat::from_rotation_z(-slope.atan())),
            Visibility::default(),
        ))
        .with_children(|p| {
            for (mesh, mat, pos) in shared.models.decor("epave") {
                p.spawn((mesh, mat, Transform::from_translation(pos)));
            }
        });

    // 4. Mesas stratifiées : deux silhouettes, étirées et tournées
    for (i, mesa) in layout.mesas.iter().enumerate() {
        // Le modèle fait 8 m de rayon et 9 m de haut
        let size = Vec3::new(mesa.radius / 8.0, mesa.height / 9.0, mesa.radius / 8.0);
        for (mesh, mat, _) in shared.models.decor(["mesa1", "mesa2"][i % 2]) {
            commands.spawn((
                Scenery,
                mesh,
                mat,
                Transform::from_translation(ground_pos(mesa.pos.x, mesa.pos.y, -0.8))
                    .with_rotation(Quat::from_rotation_y(i as f32 * 2.4))
                    .with_scale(size),
            ));
        }
    }

    // 5. Végétation sèche, verdure de l'oasis et cailloux (décor sans effet sur le jeu)
    let mut deco = StdRng::seed_from_u64(layout.seed ^ 4242);
    let kinds = |names: [&str; 2]| -> Vec<_> { names.iter().flat_map(|n| shared.models.decor(n)).map(|(mesh, mat, _)| (mesh, mat)).collect() };
    let (green, dry, pebbles) = (kinds(["herbe1", "herbe2"]), kinds(["herbe3", "herbe4"]), kinds(["cailloux1", "cailloux2"]));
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
            let set = if !grass { &pebbles } else if near_oasis { &green } else { &dry };
            let pick = deco.gen_range(0..set.len());
            let mut tuft = commands.spawn((
                set[pick].clone(),
                NotShadowCaster,
                Scenery,
                GroundDeco,
                Transform::from_translation(ground_pos(gx, gz, -0.03))
                    .with_rotation(Quat::from_rotation_y(deco.gen_range(0.0..6.28)))
                    .with_scale(Vec3::splat(scale)),
            ));
            if grass && !near_oasis {
                tuft.insert(DryTuft { dry: dry[pick].clone(), green: green[pick].clone() });
            }
        }
    }
    plant_sprouts(&mut commands, &shared.models, &layout);
}

/// Contenu interactif de la carte, recréé à chaque nouvelle partie.
/// Pose le gisement ou la plante numéro `index` de la carte, toujours sous la même forme.
pub fn spawn_node(commands: &mut Commands, models: &BuildingModels, layout: &MapLayout, index: usize, marked: bool) {
    let deposit = &layout.deposits[index];
    let kind = deposit.kind;
    let turn = Quat::from_rotation_y((index + 1) as f32 * 1.9);
    // Trois formes par ressource
    let name = match kind {
        NodeKind::Scrap => "ferraille",
        NodeKind::Stone => "rocher",
        NodeKind::Crystal => "cristal",
        NodeKind::Cactus => "cactus",
        NodeKind::Gourd => "courge",
        NodeKind::Aloe => "aloes",
        NodeKind::Lily => "lys",
        NodeKind::Ember => "braise",
    };
    commands
        .spawn((
            ResourceNode { kind, amount: kind.amount(), marked },
            Transform::from_translation(ground_pos(deposit.pos.x, deposit.pos.y, 0.0)),
            Visibility::default(),
        ))
        .with_children(|p| {
            for (mesh, mat, pos) in models.decor(&format!("{name}{}", (index + 1) % 3 + 1)) {
                p.spawn((mesh, mat, Transform::from_translation(turn * pos).with_rotation(turn)));
            }
        });
}

fn spawn_world_objects(
    mut commands: Commands,
    shared: Res<SharedMaterials>,
    layout: Res<MapLayout>,
) {
    // 5. Ressources dispersées et plantes
    for i in 0..layout.deposits.len() {
        spawn_node(&mut commands, &shared.models, &layout, i, layout.deposits[i].marked);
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
                for (mesh, mat, _) in shared.models.decor("nid") {
                    p.spawn((mesh, mat, Transform::from_rotation(Quat::from_rotation_y(i as f32 * 2.1))));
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
                for (mesh, mat, _) in shared.models.decor("monolithe") {
                    p.spawn((mesh, mat, Transform::default()));
                }
                for (mesh, mat, _) in shared.models.decor("anneau") {
                    p.spawn((MonolithRing, mesh, mat, Transform::from_xyz(0.0, 6.5, 0.0)));
                }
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
    state: Res<ColonyState>,
    mut rings: Query<&mut Transform, With<MonolithRing>>,
    mut water: Query<&mut Transform, (With<OasisWater>, Without<MonolithRing>)>,
) {
    let t = time.elapsed_secs();
    for mut tr in &mut rings {
        tr.rotate_y(time.delta_secs() * 0.9);
    }
    let grown = oasis_growth(state.life);
    for mut w in &mut water {
        w.scale = Vec3::new(1.0 + grown * 0.14, 1.0, 1.0 + grown * 0.14);
        w.translation.y = height_at(layout.relief.oasis.x, layout.relief.oasis.y) + 0.35 + grown * 0.42 + (t * 2.0).sin() * 0.04;
    }
}
