//! Plan de la carte : un code donne toujours le même relief, les mêmes lieux et les mêmes gisements.
use std::f32::consts::TAU;
use std::sync::{LazyLock, RwLock};

use bevy::prelude::*;
use rand::rngs::StdRng;
use rand::{Rng, SeedableRng};

use crate::world::NodeKind;

const DEFAULT_CODE: &str = "KHEPRI";
const MAX_CODE_LEN: usize = 10;

/// Code de la carte en cours, et code choisi au menu pour la prochaine partie.
#[derive(Resource)]
pub struct MapCode {
    pub current: String,
    pub draft: String,
}

impl Default for MapCode {
    fn default() -> Self {
        Self { current: DEFAULT_CODE.into(), draft: DEFAULT_CODE.into() }
    }
}

impl MapCode {
    pub fn random() -> Self {
        let code = random_code();
        Self { current: code.clone(), draft: code }
    }

    pub fn reroll(&mut self) {
        self.draft = random_code();
    }

    /// Ajoute les lettres et chiffres tapés au clavier ; le reste est ignoré.
    pub fn type_text(&mut self, text: &str) {
        for ch in text.chars().filter(char::is_ascii_alphanumeric) {
            if self.draft.len() < MAX_CODE_LEN {
                self.draft.push(ch.to_ascii_uppercase());
            }
        }
    }

    /// La prochaine partie commence : un code laissé vide est tiré au hasard.
    pub fn start(&mut self) -> MapLayout {
        if self.draft.is_empty() {
            self.reroll();
        }
        self.current = self.draft.clone();
        MapLayout::from_code(&self.current)
    }
}

/// Code prononçable, facile à noter : trois syllabes.
fn random_code() -> String {
    let mut rng = rand::thread_rng();
    (0..6)
        .map(|i| {
            let letters: &[u8] = if i % 2 == 0 { b"DKLMNRSTVZ" } else { b"AEIOU" };
            letters[rng.gen_range(0..letters.len())] as char
        })
        .collect()
}

/// FNV-1a : stable d'une version de Rust à l'autre, contrairement au hachage standard.
fn seed_of(code: &str) -> u64 {
    code.bytes().fold(0xcbf2_9ce4_8422_2325, |h, b| (h ^ b as u64).wrapping_mul(0x0100_0000_01b3))
}

pub struct Mesa {
    pub pos: Vec2,
    pub radius: f32,
    pub height: f32,
}

pub struct Deposit {
    pub kind: NodeKind,
    pub pos: Vec2,
    pub marked: bool,
}

/// Emplacement de tout ce qui se trouve sur la carte (le camp est toujours au centre).
#[derive(Resource)]
pub struct MapLayout {
    pub seed: u64,
    pub relief: Relief,
    pub wreck: Vec2,
    pub monoliths: Vec<(&'static str, Vec2)>,
    pub nests: Vec<Vec2>,
    pub mesas: Vec<Mesa>,
    pub deposits: Vec<Deposit>,
    /// Deux Dromacristaux, un Fennec, une Carapace-prisme.
    pub herds: [Vec2; 4],
}

/// Choisit des emplacements qui ne se chevauchent pas.
struct Placer {
    rng: StdRng,
    taken: Vec<(Vec2, f32)>,
}

impl Placer {
    fn around(&mut self, center: Vec2, min: f32, max: f32, clear: f32) -> Vec2 {
        let mut pos = center;
        for _ in 0..80 {
            pos = center + Vec2::from_angle(self.rng.gen_range(0.0..TAU)) * self.rng.gen_range(min..max);
            if pos.length() < 104.0 && self.taken.iter().all(|(p, r)| p.distance(pos) >= r + clear) {
                break;
            }
        }
        self.taken.push((pos, clear));
        pos
    }
}

impl MapLayout {
    pub fn from_code(code: &str) -> Self {
        let seed = seed_of(code);
        let mut rng = StdRng::seed_from_u64(seed);

        let oasis_angle = rng.gen_range(0.0..TAU);
        let oasis = Vec2::from_angle(oasis_angle) * rng.gen_range(21.0..25.0);
        let relief = Relief::new(
            Vec2::new(rng.gen_range(-400.0..400.0), rng.gen_range(-400.0..400.0)),
            rng.gen_range(4.8..7.2),
            oasis,
        );
        let wreck = Vec2::from_angle(oasis_angle + rng.gen_range(0.30..0.70) * TAU) * rng.gen_range(17.0..22.0);

        // Monolithes et nids alternent autour du camp
        let first = rng.gen_range(0.0..TAU);
        let mut spot = |turn: f32, near: f32, far: f32| {
            Vec2::from_angle(first + (turn + rng.gen_range(-0.04..0.04)) * TAU) * rng.gen_range(near..far)
        };
        let monoliths: Vec<_> = (0..3)
            .map(|i| spot(i as f32 / 3.0, 54.0, 70.0))
            .map(|pos| (monolith_name(pos), pos))
            .collect();
        let nests: Vec<_> = (0..3).map(|i| spot(i as f32 / 3.0 + 1.0 / 6.0, 64.0, 80.0)).collect();

        let mut placer = Placer { rng, taken: vec![(Vec2::ZERO, 9.5), (oasis, 8.0), (wreck, 5.5)] };
        placer.taken.extend(monoliths.iter().map(|(_, p)| (*p, 4.0)));
        placer.taken.extend(nests.iter().map(|p| (*p, 6.0)));

        let mesas: Vec<_> = (0..14)
            .map(|_| {
                let (radius, height) = (placer.rng.gen_range(4.0..7.5), placer.rng.gen_range(4.5..12.0));
                // Un peu d'espace libre autour, sans gêner les plantes qui poussent à son pied
                let pos = placer.around(Vec2::ZERO, 46.0, 102.0, radius + 4.0);
                placer.taken.last_mut().unwrap().1 = radius;
                Mesa { pos, radius, height }
            })
            .collect();

        let mut deposits = Vec::new();
        let mut add = |placer: &mut Placer, kind: NodeKind, center: Vec2, min: f32, max: f32, marked: bool| {
            let pos = placer.around(center, min, max, 1.5);
            deposits.push(Deposit { kind, pos, marked });
        };
        // Peu de gisements sont marqués d'office : tout extraire ferait monter la Résonance
        // jusqu'à l'assaut sans que le joueur ait rien décidé.
        // (gisement, nombre, dont près du camp, dont marqués, distance maximale)
        for (kind, total, near, marked, far) in [
            (NodeKind::Stone, 14, 4, 2, 85.0),
            (NodeKind::Crystal, 12, 3, 1, 90.0),
            (NodeKind::Cactus, 12, 4, 2, 80.0),
            (NodeKind::Gourd, 7, 1, 1, 85.0),
        ] {
            for i in 0..total {
                add(&mut placer, kind, Vec2::ZERO, 11.0, if i < near { 23.0 } else { far }, i < marked);
            }
        }
        for _ in 0..10 {
            add(&mut placer, NodeKind::Scrap, wreck, 7.0, 14.0, true);
        }
        // Chaque plante a son milieu : l'aloès près de l'eau, le buisson au pied des mesas, le lys près des monolithes
        for _ in 0..5 {
            add(&mut placer, NodeKind::Aloe, oasis, 9.5, 17.0, false);
        }
        add(&mut placer, NodeKind::Ember, Vec2::ZERO, 11.0, 23.0, true);
        for mesa in mesas.iter().take(6) {
            add(&mut placer, NodeKind::Ember, mesa.pos, mesa.radius + 1.5, mesa.radius + 4.0, false);
        }
        for (_, pos) in &monoliths {
            for _ in 0..2 {
                add(&mut placer, NodeKind::Lily, *pos, 5.5, 11.0, false);
            }
        }

        let side = |turn: f32, d: f32| Vec2::from_angle(oasis_angle + turn * TAU) * d;
        let herds = [side(0.2, 27.0), side(0.23, 31.0), side(0.55, 28.0), side(0.0, oasis.length() + 10.0)];
        Self { seed, relief, wreck, monoliths, nests, mesas, deposits, herds }
    }
}

/// Nom d'après la direction depuis le camp (le nord est vers -Z).
fn monolith_name(pos: Vec2) -> &'static str {
    const NAMES: [&str; 8] = [
        "Monolithe Est", "Monolithe Sud-Est", "Monolithe Sud", "Monolithe Sud-Ouest",
        "Monolithe Ouest", "Monolithe Nord-Ouest", "Monolithe Nord", "Monolithe Nord-Est",
    ];
    NAMES[(pos.to_angle() / TAU * 8.0).round().rem_euclid(8.0) as usize % 8]
}

// --- Relief procédural des dunes ---

#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Relief {
    offset: Vec2,
    dunes: f32,
    pub oasis: Vec2,
    /// Altitude du terrain aplani autour de l'oasis.
    oasis_level: f32,
}

impl Relief {
    fn new(offset: Vec2, dunes: f32, oasis: Vec2) -> Self {
        let mut relief = Self { offset, dunes, oasis, oasis_level: 0.0 };
        relief.oasis_level = relief.dune_height(oasis);
        relief
    }

    fn dune_height(&self, p: Vec2) -> f32 {
        let q = p + self.offset;
        let h = smooth_noise(q.x * 0.03, q.y * 0.03) * self.dunes
            + smooth_noise(q.x * 0.08, q.y * 0.08) * 2.0
            + smooth_noise(q.x * 0.2, q.y * 0.2) * 0.4
            + (q.x * 0.05 + q.y * 0.02).sin() * 1.5;
        // Terrain plus plat autour du camp
        h * (0.25 + p.length() / 40.0).min(1.0) - 3.0
    }

    fn height(&self, p: Vec2) -> f32 {
        let h = self.dune_height(p);
        let d = p.distance(self.oasis);
        if d >= 14.0 {
            return h;
        }
        let bowl = 1.1 * (1.0 - smoothstep(6.0, 8.5, d));
        self.oasis_level.lerp(h, smoothstep(7.5, 14.0, d)) - bowl
    }
}

fn smoothstep(a: f32, b: f32, x: f32) -> f32 {
    let t = ((x - a) / (b - a)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

fn hash2(x: f32, z: f32) -> f32 {
    let s = (x * 127.1 + z * 311.7).sin() * 43758.5453;
    s - s.floor()
}

fn smooth_noise(x: f32, z: f32) -> f32 {
    let (xi, zi) = (x.floor(), z.floor());
    let (xf, zf) = (x - xi, z - zi);
    let u = xf * xf * (3.0 - 2.0 * xf);
    let v = zf * zf * (3.0 - 2.0 * zf);
    let a = hash2(xi, zi);
    let b = hash2(xi + 1.0, zi);
    let c = hash2(xi, zi + 1.0);
    let d = hash2(xi + 1.0, zi + 1.0);
    a + (b - a) * u + (c - a) * v + (a - b - c + d) * u * v
}

/// Relief de la carte en cours, consulté par tout ce qui se pose au sol.
static RELIEF: LazyLock<RwLock<Relief>> = LazyLock::new(|| RwLock::new(MapLayout::from_code(DEFAULT_CODE).relief));

pub fn set_relief(relief: Relief) {
    // Les tests tournent en parallèle dans le même processus : ils gardent tous le relief par défaut
    if !cfg!(test) {
        *RELIEF.write().unwrap() = relief;
    }
}

/// Centre de l'oasis de la carte en cours.
pub fn oasis() -> Vec2 {
    RELIEF.read().unwrap().oasis
}

pub fn height_at(x: f32, z: f32) -> f32 {
    RELIEF.read().unwrap().height(Vec2::new(x, z))
}

pub fn ground_pos(x: f32, z: f32, y_offset: f32) -> Vec3 {
    Vec3::new(x, height_at(x, z) + y_offset, z)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn spots(l: &MapLayout) -> Vec<Vec2> {
        l.deposits.iter().map(|d| d.pos).chain(l.nests.iter().copied()).chain([l.relief.oasis, l.wreck]).collect()
    }

    #[test]
    fn the_same_code_always_gives_the_same_map() {
        let (a, b, c) = (MapLayout::from_code("KARUMI"), MapLayout::from_code("KARUMI"), MapLayout::from_code("KARUMA"));
        assert_eq!(spots(&a), spots(&b));
        assert_eq!(a.relief, b.relief);
        assert_ne!(spots(&a), spots(&c));
        assert_ne!(a.relief.height(Vec2::new(40.0, 30.0)), c.relief.height(Vec2::new(40.0, 30.0)));
    }

    #[test]
    fn every_map_is_playable() {
        for i in 0..400 {
            let l = MapLayout::from_code(&format!("CARTE{i}"));
            let near = |kind| l.deposits.iter().filter(|d| d.kind == kind && d.pos.length() < 24.0).count();
            assert!(near(NodeKind::Stone) >= 4 && near(NodeKind::Crystal) >= 3 && near(NodeKind::Cactus) >= 4, "carte {i}");
            for d in &l.deposits {
                assert!(d.pos.length() > 9.5, "carte {i} : {:?} dans le camp", d.kind);
                assert!(d.pos.distance(l.relief.oasis) > 8.0, "carte {i} : {:?} dans l'eau", d.kind);
                assert!(l.mesas.iter().all(|m| m.pos.distance(d.pos) > m.radius), "carte {i} : {:?} dans une mesa", d.kind);
            }
            assert!(l.wreck.distance(l.relief.oasis) > 14.0, "carte {i}");
            let names: std::collections::HashSet<_> = l.monoliths.iter().map(|m| m.0).collect();
            assert_eq!(names.len(), 3, "carte {i}");
            for (_, m) in &l.monoliths {
                assert!(l.nests.iter().all(|n| n.distance(*m) > 20.0), "carte {i}");
                assert!(l.mesas.iter().all(|s| s.pos.distance(*m) > s.radius), "carte {i}");
            }
            // L'eau (0,36 au-dessus du fond, 0,82 au bout du Réveil) reste dans sa cuvette
            for a in 0..12 {
                let shore = l.relief.oasis + Vec2::from_angle(a as f32 / 12.0 * TAU) * 7.98;
                assert!(l.relief.height(shore) > l.relief.height(l.relief.oasis) + 0.82, "carte {i}");
            }
        }
    }

    #[test]
    fn typing_a_code_keeps_only_letters_and_digits() {
        let mut code = MapCode::default();
        code.draft.clear();
        code.type_text("ka-r u7é");
        assert_eq!(code.draft, "KARU7");
        code.type_text("ABCDEFGHIJKL");
        assert_eq!(code.draft.len(), MAX_CODE_LEN);
        code.draft.clear();
        code.start();
        assert_eq!(code.current.len(), 6);
    }
}
