//! Modèles fabriqués dans Blender : une liste de pièces par bâtiment, chacune cassable et réparable, et les décors.
use bevy::image::{ImageAddressMode, ImageFilterMode, ImageLoaderSettings, ImageSampler, ImageSamplerDescriptor};
use bevy::prelude::*;

use crate::buildings::Building;
use crate::colonists::Colonist;
use crate::fauna::{HostileCreature, TURRET_RANGE};
use crate::state::{AppScreen, BuildingType};

pub struct ModelsPlugin;

impl Plugin for ModelsPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(Update, (shrink_textures.run_if(resource_exists::<RawTextures>), (animate, aim, open_gates).run_if(in_state(AppScreen::Playing))));
    }
}

const LISTS: [(BuildingType, &str, &str); 25] = [
    (BuildingType::Depot, "depot", include_str!("../assets/batiments/Depot.json")),
    (BuildingType::Shelter, "shelter", include_str!("../assets/batiments/Shelter.json")),
    (BuildingType::Solar, "solar", include_str!("../assets/batiments/Solar.json")),
    (BuildingType::Condenser, "condenser", include_str!("../assets/batiments/Condenser.json")),
    (BuildingType::Campfire, "campfire", include_str!("../assets/batiments/Campfire.json")),
    (BuildingType::Battery, "battery", include_str!("../assets/batiments/Battery.json")),
    (BuildingType::Pylon, "pylon", include_str!("../assets/batiments/Pylon.json")),
    (BuildingType::Collector, "collector", include_str!("../assets/batiments/Collector.json")),
    (BuildingType::Wall, "wall", include_str!("../assets/batiments/Wall.json")),
    (BuildingType::Turret, "turret", include_str!("../assets/batiments/Turret.json")),
    (BuildingType::Absorber, "absorber", include_str!("../assets/batiments/Absorber.json")),
    (BuildingType::Farm, "farm", include_str!("../assets/batiments/Farm.json")),
    (BuildingType::Field, "field", include_str!("../assets/batiments/Field.json")),
    (BuildingType::Kitchen, "kitchen", include_str!("../assets/batiments/Kitchen.json")),
    (BuildingType::Medbay, "medbay", include_str!("../assets/batiments/Medbay.json")),
    (BuildingType::Workshop, "workshop", include_str!("../assets/batiments/Workshop.json")),
    (BuildingType::Lab, "lab", include_str!("../assets/batiments/Lab.json")),
    (BuildingType::Room, "room", include_str!("../assets/batiments/Room.json")),
    (BuildingType::Table, "table", include_str!("../assets/batiments/Table.json")),
    (BuildingType::Leisure, "leisure", include_str!("../assets/batiments/Leisure.json")),
    (BuildingType::Furnace, "furnace", include_str!("../assets/batiments/Furnace.json")),
    (BuildingType::Bench, "bench", include_str!("../assets/batiments/Bench.json")),
    (BuildingType::Fence, "fence", include_str!("../assets/batiments/Fence.json")),
    (BuildingType::Gate, "gate", include_str!("../assets/batiments/Gate.json")),
    (BuildingType::Watchtower, "watchtower", include_str!("../assets/batiments/Watchtower.json")),
];
const DECOR: [(&str, &str); 43] = [
    ("epave", include_str!("../assets/decor/Epave.json")),
    ("mesa1", include_str!("../assets/decor/Mesa1.json")),
    ("mesa2", include_str!("../assets/decor/Mesa2.json")),
    ("rocher1", include_str!("../assets/decor/Rocher1.json")),
    ("rocher2", include_str!("../assets/decor/Rocher2.json")),
    ("rocher3", include_str!("../assets/decor/Rocher3.json")),
    ("cailloux1", include_str!("../assets/decor/Cailloux1.json")),
    ("cailloux2", include_str!("../assets/decor/Cailloux2.json")),
    ("cactus1", include_str!("../assets/decor/Cactus1.json")),
    ("cactus2", include_str!("../assets/decor/Cactus2.json")),
    ("cactus3", include_str!("../assets/decor/Cactus3.json")),
    ("ferraille1", include_str!("../assets/decor/Ferraille1.json")),
    ("ferraille2", include_str!("../assets/decor/Ferraille2.json")),
    ("ferraille3", include_str!("../assets/decor/Ferraille3.json")),
    ("palmier1", include_str!("../assets/decor/Palmier1.json")),
    ("palmier2", include_str!("../assets/decor/Palmier2.json")),
    ("herbe1", include_str!("../assets/decor/Herbe1.json")),
    ("herbe2", include_str!("../assets/decor/Herbe2.json")),
    ("herbe3", include_str!("../assets/decor/Herbe3.json")),
    ("herbe4", include_str!("../assets/decor/Herbe4.json")),
    ("cristal1", include_str!("../assets/decor/Cristal1.json")),
    ("cristal2", include_str!("../assets/decor/Cristal2.json")),
    ("cristal3", include_str!("../assets/decor/Cristal3.json")),
    ("courge1", include_str!("../assets/decor/Courge1.json")),
    ("courge2", include_str!("../assets/decor/Courge2.json")),
    ("courge3", include_str!("../assets/decor/Courge3.json")),
    ("aloes1", include_str!("../assets/decor/Aloes1.json")),
    ("aloes2", include_str!("../assets/decor/Aloes2.json")),
    ("aloes3", include_str!("../assets/decor/Aloes3.json")),
    ("lys1", include_str!("../assets/decor/Lys1.json")),
    ("lys2", include_str!("../assets/decor/Lys2.json")),
    ("lys3", include_str!("../assets/decor/Lys3.json")),
    ("braise1", include_str!("../assets/decor/Braise1.json")),
    ("braise2", include_str!("../assets/decor/Braise2.json")),
    ("braise3", include_str!("../assets/decor/Braise3.json")),
    ("nid", include_str!("../assets/decor/Nid.json")),
    ("monolithe", include_str!("../assets/decor/Monolithe.json")),
    ("anneau", include_str!("../assets/decor/Anneau.json")),
    ("pousse", include_str!("../assets/decor/Pousse.json")),
    ("prairie1", include_str!("../assets/decor/Prairie1.json")),
    ("fleurs1", include_str!("../assets/decor/Fleurs1.json")),
    ("fleurs2", include_str!("../assets/decor/Fleurs2.json")),
    ("buisson1", include_str!("../assets/decor/Buisson1.json")),
];
/// Matières unies, teintées par les couleurs du modèle : (nom, lueur propre, rugosité, visible des deux côtés).
const PLAIN: [(&str, [f32; 3], f32, bool); 5] = [
    ("feuille", [0.0, 0.0, 0.0], 0.72, true),
    ("petale", [0.10, 0.03, 0.28], 0.55, true),
    ("gemme", [0.0, 0.16, 0.16], 0.10, false),
    ("nid", [0.16, 0.01, 0.06], 0.28, false),
    ("braise", [0.55, 0.10, 0.01], 0.35, false),
];
const TEXTURES: [&str; 6] = ["bois", "tole", "acier", "toile", "pierre", "cellules"];

#[derive(serde::Deserialize)]
struct Entry {
    pos: [f32; 3],
    core: bool,
    #[serde(rename = "move")]
    motion: String,
    mats: Vec<String>,
}

#[derive(Clone)]
pub struct Piece {
    pub pos: Vec3,
    pub core: bool,
    pub motion: Option<Motion>,
    pub looks: Vec<(Handle<Mesh>, Handle<StandardMaterial>)>,
}

/// Pièce qui bouge toute seule.
#[derive(Component, Clone, Copy)]
pub enum Motion {
    /// Éolienne.
    Spin,
    /// Meule de l'atelier.
    Grind,
    /// Anneaux de l'absorbeur.
    Orbit,
    /// Antenne qui balaie le ciel.
    Sweep,
    /// Canon de tourelle, tourné vers sa cible.
    Aim,
    /// Battant de portail.
    Door,
    Flame,
}

pub struct BuildingModels {
    buildings: Vec<(BuildingType, Vec<Piece>)>,
    decor: Vec<(&'static str, Vec<Piece>)>,
}

/// Textures dont les versions réduites restent à calculer.
#[derive(Resource)]
pub struct RawTextures(Vec<Handle<Image>>);

impl BuildingModels {
    pub fn pieces(&self, kind: BuildingType) -> &[Piece] {
        self.buildings.iter().find(|(k, _)| *k == kind).map_or(&[], |(_, p)| p.as_slice())
    }

    /// Maillages d'un décor, tous posés à la même origine que leur pièce.
    pub fn decor(&self, name: &str) -> impl Iterator<Item = (Mesh3d, MeshMaterial3d<StandardMaterial>, Vec3)> + '_ {
        let pieces = &self.decor.iter().find(|(n, _)| *n == name).expect("decor inconnu").1;
        pieces.iter().flat_map(|p| p.looks.iter().map(|(mesh, mat)| (Mesh3d(mesh.clone()), MeshMaterial3d(mat.clone()), p.pos)))
    }

    pub fn load(
        assets: &AssetServer,
        materials: &mut Assets<StandardMaterial>,
        crystal: &Handle<StandardMaterial>,
        amber: &Handle<StandardMaterial>,
    ) -> (Self, RawTextures) {
        let mut raw = Vec::new();
        let mut texture = |file: String, srgb: bool| {
            let h = assets.load_with_settings(format!("batiments/textures/{file}.png"), move |s: &mut ImageLoaderSettings| {
                s.is_srgb = srgb;
                s.sampler = ImageSampler::Descriptor(ImageSamplerDescriptor {
                    address_mode_u: ImageAddressMode::Repeat,
                    address_mode_v: ImageAddressMode::Repeat,
                    mag_filter: ImageFilterMode::Linear,
                    min_filter: ImageFilterMode::Linear,
                    mipmap_filter: ImageFilterMode::Linear,
                    anisotropy_clamp: 8,
                    ..default()
                });
            });
            raw.push(h.clone());
            h
        };
        let mut looks: Vec<_> = TEXTURES
            .iter()
            .map(|name| {
                let (metallic, perceptual_roughness) = match *name {
                    "tole" => (0.15, 0.55),
                    "acier" => (0.75, 0.42),
                    "cellules" => (0.35, 0.16),
                    _ => (0.0, 0.92),
                };
                let look = StandardMaterial {
                    base_color_texture: Some(texture(name.to_string(), true)),
                    normal_map_texture: Some(texture(format!("{name}_relief"), false)),
                    metallic,
                    perceptual_roughness,
                    ..default()
                };
                (*name, materials.add(look))
            })
            .collect();
        looks.extend(PLAIN.map(|(name, [r, g, b], perceptual_roughness, both_sides)| {
            let look = StandardMaterial {
                emissive: LinearRgba::rgb(r, g, b),
                perceptual_roughness,
                cull_mode: (!both_sides).then_some(bevy::render::render_resource::Face::Back),
                ..default()
            };
            (name, materials.add(look))
        }));
        let flame = materials.add(StandardMaterial {
            base_color: LinearRgba::new(2.6, 1.9, 1.2, 0.92).into(),
            unlit: true,
            alpha_mode: AlphaMode::Blend,
            double_sided: true,
            cull_mode: None,
            ..default()
        });
        let material = |name: &str| match name {
            "cristal" => crystal.clone(),
            "lueur" => amber.clone(),
            "feu" => flame.clone(),
            _ => looks.iter().find(|(n, _)| *n == name).expect("matiere inconnue").1.clone(),
        };
        let read = |folder: &str, file: &str, list: &str| -> Vec<Piece> {
            let entries: Vec<Entry> = serde_json::from_str(list).expect("liste de pieces illisible");
            entries
                .iter()
                .enumerate()
                .map(|(i, e)| Piece {
                    pos: Vec3::from_array(e.pos),
                    core: e.core,
                    motion: match e.motion.as_str() {
                        "tourne" => Some(Motion::Spin),
                        "meule" => Some(Motion::Grind),
                        "anneau" => Some(Motion::Orbit),
                        "balaie" => Some(Motion::Sweep),
                        "vise" => Some(Motion::Aim),
                        "battant" => Some(Motion::Door),
                        "flamme" => Some(Motion::Flame),
                        "" => None,
                        other => panic!("mouvement inconnu : {other}"),
                    },
                    looks: e.mats.iter().enumerate().map(|(j, m)| (assets.load(format!("{folder}/{file}.glb#Mesh{i}/Primitive{j}")), material(m))).collect(),
                })
                .collect()
        };
        let buildings = LISTS.iter().map(|(kind, file, list)| (*kind, read("batiments", file, list))).collect();
        let decor = DECOR.iter().map(|(file, list)| (*file, read("decor", file, list))).collect();
        (Self { buildings, decor }, RawTextures(raw))
    }
}

/// Ajoute à chaque texture ses versions réduites, sinon elle scintille vue de loin.
fn shrink_textures(mut commands: Commands, mut raw: ResMut<RawTextures>, mut images: ResMut<Assets<Image>>) {
    if raw.0.is_empty() {
        commands.remove_resource::<RawTextures>();
        return;
    }
    raw.0.retain(|h| {
        if !images.contains(h) {
            return true;
        }
        let Some(image) = images.get_mut(h) else { return true };
        let mut side = image.width() as usize;
        if side != image.height() as usize || !side.is_power_of_two() || image.data.len() != side * side * 4 {
            return false;
        }
        let mut level = image.data.clone();
        let mut count = 1;
        while side > 1 {
            let half = side / 2;
            let mut next = vec![0u8; half * half * 4];
            for y in 0..half {
                for x in 0..half {
                    for c in 0..4 {
                        let at = |dx: usize, dy: usize| level[((y * 2 + dy) * side + x * 2 + dx) * 4 + c] as u32;
                        next[(y * half + x) * 4 + c] = ((at(0, 0) + at(1, 0) + at(0, 1) + at(1, 1) + 2) / 4) as u8;
                    }
                }
            }
            image.data.extend_from_slice(&next);
            level = next;
            side = half;
            count += 1;
        }
        image.texture_descriptor.mip_level_count = count;
        false
    });
}

fn animate(time: Res<Time>, mut parts: Query<(&Motion, &mut Transform)>) {
    let t = time.elapsed_secs();
    for (motion, mut tr) in &mut parts {
        match motion {
            Motion::Spin => tr.rotation = Quat::from_rotation_z(-t * 1.6),
            Motion::Grind => tr.rotation = Quat::from_rotation_x(t * 2.2),
            Motion::Orbit => tr.rotation = Quat::from_rotation_y(t * 0.7 * if tr.translation.y > 1.3 { -1.0 } else { 1.0 }),
            Motion::Sweep => tr.rotation = Quat::from_rotation_y((t * 0.25).sin() * 1.1),
            Motion::Aim | Motion::Door => {}
            Motion::Flame => {
                let p = tr.translation.x * 37.0 + tr.translation.z * 53.0;
                let beat = (t * 9.0 + p).sin() * 0.5 + (t * 14.3 + p * 1.7).sin() * 0.3;
                tr.scale = Vec3::new(1.0 - beat * 0.10, 1.0 + beat * 0.20, 1.0 - beat * 0.10);
                tr.rotation = Quat::from_rotation_y(t * 1.1 + p);
            }
        }
    }
}

/// Les portails s'ouvrent quand un colon arrive, et se referment derrière lui.
fn open_gates(
    time: Res<Time>,
    crew: Query<(&Colonist, &Transform), Without<Motion>>,
    sites: Query<&Transform, (With<Building>, Without<Motion>)>,
    mut doors: Query<(&Motion, &Parent, &mut Transform)>,
) {
    for (motion, parent, mut door) in &mut doors {
        let (Motion::Door, Ok(site)) = (motion, sites.get(parent.get())) else { continue };
        let near = crew.iter().any(|(c, t)| c.is_present() && t.translation.distance(site.translation) < 2.6);
        let open = if near { 1.7 * door.translation.x.signum() } else { 0.0 };
        door.rotation = door.rotation.slerp(Quat::from_rotation_y(open), (time.delta_secs() * 7.0).min(1.0));
    }
}

/// Les tourelles alimentées suivent du canon la créature la plus proche.
fn aim(
    time: Res<Time>,
    foes: Query<&Transform, (With<HostileCreature>, Without<Motion>)>,
    sites: Query<(&Building, &Transform), Without<Motion>>,
    mut guns: Query<(&Motion, &Parent, &mut Transform)>,
) {
    for (motion, parent, mut gun) in &mut guns {
        let (Motion::Aim, Ok((b, site))) = (motion, sites.get(parent.get())) else { continue };
        if b.efficiency() <= 0.0 {
            continue;
        }
        let near = foes
            .iter()
            .map(|f| f.translation - site.translation)
            .filter(|d| d.length() < TURRET_RANGE)
            .min_by(|a, b| a.length().total_cmp(&b.length()));
        if let Some(d) = near {
            let goal = Quat::from_rotation_y(d.x.atan2(d.z));
            gun.rotation = gun.rotation.slerp(goal, (time.delta_secs() * 7.0).min(1.0));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_building_piece_exists_in_its_model() {
        let root = format!("{}/assets", env!("CARGO_MANIFEST_DIR"));
        let decor = DECOR.iter().map(|(file, list)| (format!("decor/{file}"), *list));
        for (kind, list) in LISTS.iter().map(|(_, file, list)| (format!("batiments/{file}"), *list)).chain(decor) {
            let entries: Vec<Entry> = serde_json::from_str(list).unwrap();
            let bytes = std::fs::read(format!("{root}/{kind}.glb")).unwrap();
            let len = u32::from_le_bytes(bytes[12..16].try_into().unwrap()) as usize;
            let doc: serde_json::Value = serde_json::from_slice(&bytes[20..20 + len]).unwrap();
            let meshes = doc["meshes"].as_array().unwrap();
            assert_eq!(meshes.len(), entries.len(), "{kind:?}");
            for (mesh, e) in meshes.iter().zip(&entries) {
                assert_eq!(mesh["primitives"].as_array().unwrap().len(), e.mats.len(), "{kind:?}");
                assert!(e.mats.iter().all(|m| TEXTURES.contains(&m.as_str()) || ["cristal", "lueur", "feu"].contains(&m.as_str()) || PLAIN.iter().any(|p| p.0 == m)));
            }
            // Le socle, en premier, ne tombe jamais
            assert!(entries[0].core && entries[1..].iter().all(|e| !e.core), "{kind:?}");
        }
        for name in TEXTURES {
            assert!(std::path::Path::new(&format!("{root}/batiments/textures/{name}.png")).exists());
            assert!(std::path::Path::new(&format!("{root}/batiments/textures/{name}_relief.png")).exists());
        }
    }
}
