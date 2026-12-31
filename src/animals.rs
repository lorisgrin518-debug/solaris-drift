//! Corps animés des animaux paisibles : volumes arrondis fondus en une peau lisse, posée sur un squelette.

use std::collections::HashMap;
use std::f32::consts::TAU;

use bevy::prelude::*;
use bevy::render::mesh::skinning::{SkinnedMesh, SkinnedMeshInverseBindposes};
use bevy::render::mesh::{Indices, PrimitiveTopology, VertexAttributeValues};
use bevy::render::render_asset::RenderAssetUsages;

use crate::fauna::{Carcass, PeacefulAnimal, CARCASS_SINKS};
use crate::props::crystal_mesh;
use crate::research::Species;
use crate::state::ColonyState;
use crate::world::SharedMaterials;

pub struct AnimalsPlugin;

impl Plugin for AnimalsPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Bodies>().add_systems(Update, (dress, animate, collapse, show_collars).chain());
    }
}

// --- Sculpture ---

/// Tronçon arrondi du corps, rattaché à un os.
#[derive(Clone)]
struct Blob {
    a: Vec3,
    b: Vec3,
    ra: f32,
    rb: f32,
    /// Étirement par axe : 0.3 en Z donne une oreille plate.
    stretch: Vec3,
    bone: usize,
    /// Membre dont il fait partie : ses tronçons s'enchaînent sans faire de bosse aux articulations.
    part: usize,
    color: Vec3,
}

impl Blob {
    fn distance(&self, p: Vec3) -> f32 {
        let q = (p - self.a) / self.stretch;
        let ab = (self.b - self.a) / self.stretch;
        let h = (q.dot(ab) / ab.length_squared().max(1e-6)).clamp(0.0, 1.0);
        ((q - ab * h).length() - self.ra.lerp(self.rb, h)) * self.stretch.min_element()
    }
}

fn smooth_min(a: f32, b: f32, k: f32) -> f32 {
    let h = (k - (a - b).abs()).max(0.0) / k;
    a.min(b) - h * h * k * 0.25
}

struct Skin {
    blobs: Vec<Blob>,
    /// Largeur du fondu entre deux tronçons.
    blend: f32,
    cell: f32,
}

impl Skin {
    fn field(&self, p: Vec3) -> f32 {
        let join = |a: f32, b: f32, k: f32| if a == f32::MAX { b } else { smooth_min(a, b, k) };
        let (mut all, mut limb, mut part) = (f32::MAX, f32::MAX, usize::MAX);
        for b in &self.blobs {
            if b.part != part {
                if limb < f32::MAX {
                    all = join(all, limb, self.blend);
                }
                (limb, part) = (f32::MAX, b.part);
            }
            limb = join(limb, b.distance(p), self.blend * 0.2);
        }
        join(all, limb, self.blend)
    }

    /// « Surface nets » : un sommet par cellule traversée par la peau, un quad par arête traversée.
    fn mesh(&self, paint: impl Fn(Vec3, Vec3, Vec3) -> Vec3) -> Mesh {
        let (mut lo, mut hi) = (Vec3::MAX, Vec3::MIN);
        for b in &self.blobs {
            let r = b.ra.max(b.rb) * b.stretch + self.blend * 0.25 + self.cell * 2.0;
            lo = lo.min(b.a.min(b.b) - r);
            hi = hi.max(b.a.max(b.b) + r);
        }
        let n = ((hi - lo) / self.cell).ceil().as_uvec3() + 1;
        let at = |x: u32, y: u32, z: u32| (x + n.x * (y + n.y * z)) as usize;
        let mut grid = Vec::with_capacity((n.x * n.y * n.z) as usize);
        for z in 0..n.z {
            for y in 0..n.y {
                for x in 0..n.x {
                    grid.push(self.field(lo + UVec3::new(x, y, z).as_vec3() * self.cell));
                }
            }
        }
        const NONE: u32 = u32::MAX;
        let mut index = vec![NONE; grid.len()];
        let mut points: Vec<Vec3> = Vec::new();
        for z in 0..n.z - 1 {
            for y in 0..n.y - 1 {
                for x in 0..n.x - 1 {
                    let (mut sum, mut count) = (Vec3::ZERO, 0.0);
                    let corner = |i: u32| (UVec3::new(i & 1, i >> 1 & 1, i >> 2), grid[at(x + (i & 1), y + (i >> 1 & 1), z + (i >> 2))]);
                    for i in 0..8 {
                        for axis in [1, 2, 4] {
                            if i & axis != 0 { continue; }
                            let ((pa, da), (pb, db)) = (corner(i), corner(i | axis));
                            if (da < 0.0) != (db < 0.0) {
                                sum += pa.as_vec3().lerp(pb.as_vec3(), da / (da - db));
                                count += 1.0;
                            }
                        }
                    }
                    if count > 0.0 {
                        index[at(x, y, z)] = points.len() as u32;
                        points.push(lo + (UVec3::new(x, y, z).as_vec3() + sum / count) * self.cell);
                    }
                }
            }
        }
        let mut faces: Vec<u32> = Vec::new();
        for z in 1..n.z - 1 {
            for y in 1..n.y - 1 {
                for x in 1..n.x - 1 {
                    let here = grid[at(x, y, z)] < 0.0;
                    let mut quad = |there: f32, q: [usize; 4]| {
                        let q = q.map(|i| index[i]);
                        if here == (there < 0.0) || q.contains(&NONE) { return; }
                        let order = if here { [0, 1, 2, 0, 2, 3] } else { [0, 2, 1, 0, 3, 2] };
                        faces.extend(order.map(|i| q[i]));
                    };
                    quad(grid[at(x + 1, y, z)], [at(x, y - 1, z - 1), at(x, y, z - 1), at(x, y, z), at(x, y - 1, z)]);
                    quad(grid[at(x, y + 1, z)], [at(x - 1, y, z - 1), at(x - 1, y, z), at(x, y, z), at(x, y, z - 1)]);
                    quad(grid[at(x, y, z + 1)], [at(x - 1, y - 1, z), at(x, y - 1, z), at(x, y, z), at(x - 1, y, z)]);
                }
            }
        }

        let (mut normals, mut colors, mut joints, mut weights) = (Vec::new(), Vec::new(), Vec::new(), Vec::new());
        let e = self.cell * 0.5;
        for &p in &points {
            let slope = |d: Vec3| self.field(p + d * e) - self.field(p - d * e);
            let normal = Vec3::new(slope(Vec3::X), slope(Vec3::Y), slope(Vec3::Z)).normalize_or(Vec3::Y);
            // Chaque tronçon influence la peau selon sa proximité : couleur et mouvement se fondent
            let mut near: Vec<(usize, f32, Vec3)> = self.blobs.iter().map(|b| (b.bone, (-(b.distance(p).max(0.0)) / (self.blend * 0.28)).exp(), b.color)).collect();
            let total: f32 = near.iter().map(|n| n.1).sum::<f32>().max(1e-9);
            let color = near.iter().map(|n| n.2 * n.1).sum::<Vec3>() / total;
            near.sort_by_key(|n| n.0);
            let mut bones: Vec<(usize, f32)> = Vec::new();
            for (bone, w, _) in near {
                match bones.last_mut() {
                    Some(last) if last.0 == bone => last.1 = last.1.max(w),
                    _ => bones.push((bone, w)),
                }
            }
            bones.sort_by(|a, b| b.1.total_cmp(&a.1));
            bones.resize(4, (0, 0.0));
            let sum: f32 = bones.iter().map(|b| b.1).sum::<f32>().max(1e-9);
            joints.push([0, 1, 2, 3].map(|i| bones[i].0 as u16));
            weights.push([0, 1, 2, 3].map(|i| bones[i].1 / sum));
            normals.push(normal.to_array());
            let c = paint(p, normal, color);
            colors.push(Color::srgb(c.x, c.y, c.z).to_linear().to_f32_array());
        }
        let mut mesh = Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::default());
        mesh.insert_attribute(Mesh::ATTRIBUTE_POSITION, points.iter().map(|p| p.to_array()).collect::<Vec<_>>());
        mesh.insert_attribute(Mesh::ATTRIBUTE_NORMAL, normals);
        mesh.insert_attribute(Mesh::ATTRIBUTE_COLOR, colors);
        mesh.insert_attribute(Mesh::ATTRIBUTE_JOINT_INDEX, VertexAttributeValues::Uint16x4(joints));
        mesh.insert_attribute(Mesh::ATTRIBUTE_JOINT_WEIGHT, weights);
        mesh.insert_indices(Indices::U32(faces));
        mesh
    }
}

// --- Anatomie ---

const BODY: usize = 0;
const NECK: usize = 1;
const HEAD: usize = 2;
/// Haut puis bas de patte : avant gauche, avant droite, arrière gauche, arrière droite.
const LEGS: usize = 3;
const TAIL: usize = 11;
const TAIL_TIP: usize = 12;
const EARS: usize = 13;
const BONES: usize = 15;

const PARENTS: [usize; BONES] = [BODY, BODY, NECK, BODY, 3, BODY, 5, BODY, 7, BODY, 9, BODY, TAIL, HEAD, HEAD];

enum Extra {
    Eye(f32),
    Nose(f32),
    Crystal { radius: f32, height: f32, tilt: Vec3 },
    Shell(Vec3),
    Collar(f32),
}

struct Anatomy {
    bones: [Vec3; BONES],
    skin: Skin,
    /// Oreilles, sculptées à part car trop fines pour la grille du corps.
    ears: Option<Skin>,
    extras: Vec<(usize, Vec3, Extra)>,
    paint: fn(Vec3, Vec3, Vec3) -> Vec3,
    gait: Gait,
}

#[derive(Clone, Copy)]
struct Gait {
    leg: f32,
    swing: f32,
    /// Décalage de chaque patte dans le cycle, au pas puis en fuite.
    walk: [f32; 4],
    run: [f32; 4],
    /// Allure à partir de laquelle l'animal court.
    run_pace: f32,
    graze: f32,
    /// Abattu : angle de bascule sur le flanc et hauteur du corps une fois au sol.
    lie: (f32, f32),
}

fn v(x: f32, y: f32, z: f32) -> Vec3 {
    Vec3::new(x, y, z)
}

struct Sculptor {
    blobs: Vec<Blob>,
    part: usize,
    stretch: Vec3,
}

impl Sculptor {
    fn new() -> Self {
        Self { blobs: Vec::new(), part: 0, stretch: Vec3::ONE }
    }

    fn add(&mut self, bone: usize, color: Vec3, a: Vec3, ra: f32, b: Vec3, rb: f32) {
        self.blobs.push(Blob { a, b, ra, rb, stretch: self.stretch, bone, part: self.part, color });
    }

    /// Commence un nouveau membre, fondu dans le reste du corps.
    fn limb(&mut self) -> &mut Self {
        self.part += 1;
        self
    }

    /// Enchaîne des points (position, rayon) sur un même os.
    fn chain(&mut self, bone: usize, color: Vec3, points: &[(Vec3, f32)]) {
        for w in points.windows(2) {
            self.add(bone, color, w[0].0, w[0].1, w[1].0, w[1].1);
        }
    }

    /// Une paire de pattes symétriques ; `first` est l'os du haut de la patte gauche.
    fn legs(&mut self, first: usize, color: Vec3, foot: Vec3, upper: &[(Vec3, f32)], lower: &[(Vec3, f32)], paw: &[(Vec3, f32)]) {
        for (i, side) in [-1.0, 1.0].into_iter().enumerate() {
            let flip = |pts: &[(Vec3, f32)]| pts.iter().map(|(p, r)| (p.with_x(p.x * side), *r)).collect::<Vec<_>>();
            self.limb().chain(first + i * 2, color, &flip(upper));
            self.chain(first + i * 2 + 1, color, &flip(lower));
            self.chain(first + i * 2 + 1, foot, &flip(paw));
        }
        self.limb();
    }
}

fn fennec() -> Anatomy {
    let (sand, cream, dark) = (v(0.88, 0.66, 0.40), v(0.96, 0.89, 0.76), v(0.26, 0.17, 0.13));
    let mut s = Sculptor::new();
    s.stretch = v(0.86, 1.0, 1.0);
    s.chain(BODY, sand, &[(v(0.0, 0.36, -0.17), 0.105), (v(0.0, 0.375, 0.0), 0.088), (v(0.0, 0.365, 0.16), 0.092)]);
    s.stretch = Vec3::ONE;
    s.add(BODY, cream, v(0.0, 0.33, -0.23), 0.065, v(0.0, 0.40, -0.25), 0.055);
    s.limb().add(NECK, sand, v(0.0, 0.41, -0.20), 0.074, v(0.0, 0.49, -0.27), 0.064);
    s.limb().add(HEAD, sand, v(0.0, 0.545, -0.305), 0.088, v(0.0, 0.530, -0.345), 0.074);
    s.add(HEAD, cream, v(0.0, 0.508, -0.370), 0.044, v(0.0, 0.490, -0.462), 0.017);
    for x in [-1.0, 1.0] {
        s.add(HEAD, cream, v(0.050 * x, 0.507, -0.325), 0.042, v(0.036 * x, 0.500, -0.365), 0.030);
    }
    s.legs(LEGS, sand, cream,
        &[(v(0.058, 0.33, -0.17), 0.048), (v(0.058, 0.17, -0.165), 0.025)],
        &[(v(0.058, 0.17, -0.165), 0.024), (v(0.058, 0.03, -0.17), 0.018)],
        &[(v(0.058, 0.026, -0.172), 0.024), (v(0.058, 0.020, -0.205), 0.019)]);
    s.legs(LEGS + 4, sand, cream,
        &[(v(0.055, 0.34, 0.15), 0.070), (v(0.062, 0.21, 0.115), 0.036), (v(0.060, 0.125, 0.205), 0.019)],
        &[(v(0.060, 0.125, 0.205), 0.019), (v(0.060, 0.03, 0.18), 0.017)],
        &[(v(0.060, 0.026, 0.178), 0.024), (v(0.060, 0.020, 0.145), 0.019)]);
    s.chain(TAIL, sand, &[(v(0.0, 0.385, 0.21), 0.032), (v(0.0, 0.36, 0.29), 0.050), (v(0.0, 0.33, 0.37), 0.072)]);
    s.chain(TAIL_TIP, sand, &[(v(0.0, 0.33, 0.37), 0.072), (v(0.0, 0.28, 0.47), 0.066)]);
    s.chain(TAIL_TIP, dark, &[(v(0.0, 0.255, 0.52), 0.054), (v(0.0, 0.215, 0.60), 0.012)]);
    let mut e = Sculptor::new();
    e.stretch = v(1.0, 1.0, 0.30);
    for (i, x) in [-1.0, 1.0].into_iter().enumerate() {
        e.limb().chain(EARS + i, sand, &[(v(0.050 * x, 0.585, -0.300), 0.034), (v(0.118 * x, 0.715, -0.295), 0.070), (v(0.200 * x, 0.900, -0.280), 0.007)]);
    }
    Anatomy {
        bones: [
            v(0.0, 0.36, 0.0), v(0.0, 0.41, -0.20), v(0.0, 0.51, -0.28),
            v(-0.058, 0.33, -0.17), v(-0.058, 0.17, -0.165), v(0.058, 0.33, -0.17), v(0.058, 0.17, -0.165),
            v(-0.055, 0.34, 0.15), v(-0.060, 0.125, 0.205), v(0.055, 0.34, 0.15), v(0.060, 0.125, 0.205),
            v(0.0, 0.385, 0.21), v(0.0, 0.33, 0.37), v(-0.050, 0.585, -0.30), v(0.050, 0.585, -0.30),
        ],
        skin: Skin { blobs: s.blobs, blend: 0.045, cell: 0.0125 },
        ears: Some(Skin { blobs: e.blobs, blend: 0.02, cell: 0.008 }),
        extras: vec![
            (HEAD, v(-0.058, 0.548, -0.375), Extra::Eye(0.0165)),
            (HEAD, v(0.058, 0.548, -0.375), Extra::Eye(0.0165)),
            (HEAD, v(0.0, 0.497, -0.477), Extra::Nose(0.013)),
            (NECK, v(0.0, 0.455, -0.24), Extra::Collar(0.080)),
        ],
        paint: |p, n, c| {
            let cream = v(0.96, 0.89, 0.76);
            // Ventre clair, dos plus roux, intérieur des oreilles rosé
            if p.y > 0.63 && n.z < -0.55 {
                return v(0.90, 0.66, 0.56);
            }
            let belly = ((-n.y - 0.25) * 2.0).clamp(0.0, 1.0) * if p.y > 0.2 { 1.0 } else { 0.0 };
            let back = (n.y - 0.4).max(0.0) * 0.45;
            c.lerp(v(0.74, 0.46, 0.24), back).lerp(cream, belly)
        },
        gait: Gait { leg: 0.33, swing: 0.55, walk: [0.25, 0.75, 0.0, 0.5], run: [0.5, 0.6, 0.0, 0.1], run_pace: 2.6, graze: -1.15, lie: (1.45, 0.10) },
    }
}

fn dromacristal() -> Anatomy {
    let (tan, wool, dark) = (v(0.66, 0.50, 0.38), v(0.36, 0.25, 0.20), v(0.20, 0.16, 0.16));
    let mut s = Sculptor::new();
    s.stretch = v(0.84, 1.0, 1.0);
    s.chain(BODY, tan, &[(v(0.0, 1.27, -0.42), 0.31), (v(0.0, 1.22, 0.02), 0.33), (v(0.0, 1.30, 0.44), 0.26)]);
    s.stretch = v(0.8, 1.0, 1.15);
    s.limb().add(BODY, wool, v(0.0, 1.50, 0.04), 0.27, v(0.0, 1.78, 0.09), 0.13);
    s.stretch = Vec3::ONE;
    s.limb().chain(NECK, tan, &[(v(0.0, 1.27, -0.62), 0.20), (v(0.0, 1.40, -0.92), 0.135), (v(0.0, 1.66, -1.06), 0.105), (v(0.0, 1.95, -1.08), 0.095)]);
    s.limb().chain(NECK, wool, &[(v(0.0, 1.10, -0.72), 0.13), (v(0.0, 1.25, -1.00), 0.105), (v(0.0, 1.56, -1.15), 0.060)]);
    s.limb().add(HEAD, tan, v(0.0, 2.04, -1.09), 0.125, v(0.0, 2.02, -1.24), 0.100);
    s.add(HEAD, tan, v(0.0, 1.985, -1.28), 0.098, v(0.0, 1.955, -1.44), 0.092);
    s.add(HEAD, tan, v(0.0, 1.905, -1.24), 0.070, v(0.0, 1.875, -1.41), 0.062);
    s.add(HEAD, wool, v(0.0, 2.13, -1.04), 0.07, v(0.0, 2.15, -1.12), 0.05);
    s.legs(LEGS, tan, dark,
        &[(v(0.17, 1.20, -0.42), 0.15), (v(0.17, 0.68, -0.42), 0.068)],
        &[(v(0.17, 0.68, -0.42), 0.076), (v(0.17, 0.52, -0.42), 0.050), (v(0.17, 0.12, -0.42), 0.046)],
        &[(v(0.17, 0.075, -0.42), 0.072), (v(0.17, 0.055, -0.49), 0.060)]);
    s.legs(LEGS + 4, tan, dark,
        &[(v(0.16, 1.25, 0.44), 0.21), (v(0.18, 0.88, 0.36), 0.105), (v(0.17, 0.64, 0.55), 0.060)],
        &[(v(0.17, 0.64, 0.55), 0.064), (v(0.17, 0.48, 0.53), 0.048), (v(0.17, 0.12, 0.49), 0.046)],
        &[(v(0.17, 0.075, 0.49), 0.072), (v(0.17, 0.055, 0.42), 0.060)]);
    s.add(TAIL, tan, v(0.0, 1.38, 0.68), 0.05, v(0.0, 1.08, 0.79), 0.030);
    s.add(TAIL_TIP, wool, v(0.0, 1.06, 0.79), 0.035, v(0.0, 0.84, 0.80), 0.055);
    let mut e = Sculptor::new();
    e.stretch = v(1.0, 1.0, 0.5);
    for (i, x) in [-1.0, 1.0].into_iter().enumerate() {
        e.limb().chain(EARS + i, tan, &[(v(0.085 * x, 2.12, -1.05), 0.028), (v(0.135 * x, 2.20, -1.04), 0.042), (v(0.19 * x, 2.29, -1.02), 0.010)]);
    }
    let mut extras = vec![
        (HEAD, v(-0.098, 2.075, -1.20), Extra::Eye(0.026)),
        (HEAD, v(0.098, 2.075, -1.20), Extra::Eye(0.026)),
        (HEAD, v(-0.034, 1.985, -1.520), Extra::Nose(0.016)),
        (HEAD, v(0.034, 1.985, -1.520), Extra::Nose(0.016)),
        (NECK, v(0.0, 1.62, -1.045), Extra::Collar(0.125)),
    ];
    for (x, y, z, radius, height, lean) in [
        (0.0, 1.80, 0.09, 0.090, 0.50, 0.10), (-0.13, 1.72, 0.02, 0.065, 0.34, -0.10), (0.14, 1.70, 0.10, 0.070, 0.36, 0.25),
        (0.02, 1.70, -0.14, 0.060, 0.32, -0.45), (-0.05, 1.68, 0.30, 0.065, 0.32, 0.55), (0.05, 1.50, 0.42, 0.042, 0.20, 0.60),
        (0.0, 1.50, -0.33, 0.042, 0.20, -0.35),
    ] {
        extras.push((BODY, v(x, y, z), Extra::Crystal { radius, height, tilt: v(lean, 0.0, -x * 4.0) }));
    }
    Anatomy {
        bones: [
            v(0.0, 1.25, 0.0), v(0.0, 1.30, -0.62), v(0.0, 1.98, -1.09),
            v(-0.17, 1.20, -0.42), v(-0.17, 0.68, -0.42), v(0.17, 1.20, -0.42), v(0.17, 0.68, -0.42),
            v(-0.16, 1.25, 0.44), v(-0.17, 0.64, 0.55), v(0.16, 1.25, 0.44), v(0.17, 0.64, 0.55),
            v(0.0, 1.38, 0.67), v(0.0, 1.07, 0.79), v(-0.085, 2.12, -1.05), v(0.085, 2.12, -1.05),
        ],
        skin: Skin { blobs: s.blobs, blend: 0.13, cell: 0.032 },
        ears: Some(Skin { blobs: e.blobs, blend: 0.02, cell: 0.012 }),
        extras,
        paint: |p, n, c| {
            let belly = ((-n.y - 0.2) * 1.6).clamp(0.0, 1.0) * if p.y > 0.8 { 0.75 } else { 0.0 };
            let speck = ((p.x * 23.0).sin() * (p.y * 19.0).sin() * (p.z * 21.0).sin()).max(0.0) * 0.35;
            // Bas des pattes plus sombre, comme des chaussettes
            let sock = ((0.75 - p.y) * 2.2).clamp(0.0, 0.7);
            c.lerp(v(0.84, 0.74, 0.60), belly).lerp(v(0.42, 0.30, 0.24), speck).lerp(v(0.24, 0.18, 0.17), sock)
        },
        // Comme le chameau, il va l'amble : les deux pattes d'un même côté ensemble
        gait: Gait { leg: 1.2, swing: 0.34, walk: [0.12, 0.62, 0.0, 0.5], run: [0.08, 0.58, 0.0, 0.5], run_pace: 1.5, graze: -1.55, lie: (1.45, 0.26) },
    }
}

fn carapace() -> Anatomy {
    let (hide, pale, claw) = (v(0.47, 0.50, 0.36), v(0.66, 0.64, 0.46), v(0.27, 0.25, 0.20));
    let mut s = Sculptor::new();
    s.stretch = v(1.55, 0.8, 1.0);
    s.add(BODY, pale, v(0.0, 0.34, -0.30), 0.24, v(0.0, 0.34, 0.34), 0.24);
    s.stretch = Vec3::ONE;
    s.limb().add(NECK, hide, v(0.0, 0.35, -0.50), 0.13, v(0.0, 0.43, -0.78), 0.10);
    s.add(HEAD, hide, v(0.0, 0.48, -0.84), 0.135, v(0.0, 0.46, -0.95), 0.110);
    s.add(HEAD, pale, v(0.0, 0.435, -0.97), 0.085, v(0.0, 0.405, -1.06), 0.040);
    for x in [-1.0, 1.0] {
        s.add(HEAD, hide, v(0.075 * x, 0.565, -0.90), 0.040, v(0.070 * x, 0.555, -0.95), 0.032);
    }
    s.legs(LEGS, hide, claw,
        &[(v(0.34, 0.36, -0.36), 0.13), (v(0.43, 0.22, -0.42), 0.115)],
        &[(v(0.43, 0.22, -0.42), 0.112), (v(0.44, 0.10, -0.43), 0.105)],
        &[(v(0.44, 0.045, -0.47), 0.055), (v(0.44, 0.040, -0.54), 0.045)]);
    s.legs(LEGS + 4, hide, claw,
        &[(v(0.33, 0.36, 0.38), 0.13), (v(0.41, 0.22, 0.45), 0.110)],
        &[(v(0.41, 0.22, 0.45), 0.108), (v(0.42, 0.10, 0.46), 0.100)],
        &[(v(0.42, 0.045, 0.41), 0.055), (v(0.42, 0.040, 0.35), 0.045)]);
    s.add(TAIL, hide, v(0.0, 0.32, 0.60), 0.075, v(0.0, 0.24, 0.78), 0.040);
    s.add(TAIL_TIP, hide, v(0.0, 0.24, 0.78), 0.040, v(0.0, 0.18, 0.92), 0.012);
    let mut extras = vec![
        (BODY, v(0.0, 0.36, 0.0), Extra::Shell(v(0.60, 0.50, 0.74))),
        (HEAD, v(-0.105, 0.555, -0.955), Extra::Eye(0.024)),
        (HEAD, v(0.105, 0.555, -0.955), Extra::Eye(0.024)),
        (NECK, v(0.0, 0.40, -0.70), Extra::Collar(0.135)),
    ];
    for (x, z, radius, height) in [
        (0.0, 0.0, 0.11, 0.42), (-0.17, -0.12, 0.075, 0.27), (0.18, -0.08, 0.080, 0.30), (0.04, 0.24, 0.085, 0.31),
        (-0.20, 0.17, 0.065, 0.22), (0.20, 0.22, 0.055, 0.19), (0.02, -0.28, 0.065, 0.23),
    ] {
        let (u, w) = (x / 0.60, z / 0.74);
        let y = 0.36 + 0.50 * f32::sqrt(1.0 - u * u - w * w) - 0.05;
        extras.push((BODY, v(x, y, z), Extra::Crystal { radius, height, tilt: v(z * 1.7, 0.0, -x * 2.0) }));
    }
    Anatomy {
        bones: [
            v(0.0, 0.36, 0.0), v(0.0, 0.36, -0.50), v(0.0, 0.45, -0.80),
            v(-0.34, 0.36, -0.36), v(-0.43, 0.20, -0.42), v(0.34, 0.36, -0.36), v(0.43, 0.20, -0.42),
            v(-0.33, 0.36, 0.38), v(-0.41, 0.20, 0.45), v(0.33, 0.36, 0.38), v(0.41, 0.20, 0.45),
            v(0.0, 0.32, 0.60), v(0.0, 0.24, 0.78), v(0.0, 0.5, -0.85), v(0.0, 0.5, -0.85),
        ],
        skin: Skin { blobs: s.blobs, blend: 0.07, cell: 0.024 },
        ears: None,
        extras,
        paint: |p, _, c| {
            // Écailles irrégulières
            let scale = ((p.x * 41.0).sin() + (p.y * 47.0).sin() + (p.z * 43.0).sin()) / 3.0;
            c * (1.0 + 0.22 * scale)
        },
        gait: Gait { leg: 0.33, swing: 0.36, walk: [0.25, 0.75, 0.0, 0.5], run: [0.5, 0.0, 0.0, 0.5], run_pace: 5.0, graze: -0.35, lie: (0.12, -0.20) },
    }
}

/// Dôme à facettes, chaque plaque d'une teinte un peu différente.
fn shell_mesh(radii: Vec3) -> Mesh {
    let mut mesh = Sphere::new(1.0).mesh().ico(2).expect("subdivision valide");
    if let Some(VertexAttributeValues::Float32x3(ps)) = mesh.attribute_mut(Mesh::ATTRIBUTE_POSITION) {
        for p in ps {
            // Dessous aplati, bord évasé
            let flare = 1.0 + 0.10 * (1.0 - p[1].abs()).powi(3);
            *p = [p[0] * radii.x * flare, if p[1] < 0.0 { p[1] * 0.10 } else { p[1] * radii.y }, p[2] * radii.z * flare];
        }
    }
    mesh.duplicate_vertices();
    mesh.compute_flat_normals();
    let count = mesh.count_vertices();
    let colors: Vec<[f32; 4]> = (0..count)
        .map(|i| {
            let t = ((i / 3) as f32 * 12.9898).sin().abs();
            let c = v(0.13, 0.36, 0.38).lerp(v(0.34, 0.66, 0.62), t);
            Color::srgb(c.x, c.y, c.z).to_linear().to_f32_array()
        })
        .collect();
    mesh.insert_attribute(Mesh::ATTRIBUTE_COLOR, colors);
    mesh
}

// --- Mise en place ---

/// Corps déjà sculptés, partagés par tous les animaux d'une espèce.
#[derive(Resource, Default)]
struct Bodies(HashMap<Species, Body>);

#[derive(Clone)]
struct Body {
    skins: Vec<Handle<Mesh>>,
    bind: Handle<SkinnedMeshInverseBindposes>,
    fur: Handle<StandardMaterial>,
    shell: Handle<StandardMaterial>,
    dark: Handle<StandardMaterial>,
    collar: Handle<StandardMaterial>,
}

fn anatomy(species: Species) -> (Anatomy, f32) {
    match species {
        // Agrandi pour rester lisible de loin
        Species::Fennec => (fennec(), 1.35),
        Species::Carapace => (carapace(), 1.05),
        _ => (dromacristal(), 1.0),
    }
}

#[derive(Component)]
struct Rig {
    owner: Entity,
    bones: Vec<Entity>,
    gait: Gait,
    scale: f32,
    last: Vec3,
    pace: f32,
    phase: f32,
    /// 0 : tête haute, 1 : en train de brouter.
    graze: f32,
    clock: f32,
}

#[derive(Component)]
struct TameCollar(Entity);

fn dress(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut binds: ResMut<Assets<SkinnedMeshInverseBindposes>>,
    mut bodies: ResMut<Bodies>,
    shared: Res<SharedMaterials>,
    fresh: Query<(Entity, &PeacefulAnimal, &Transform), Added<PeacefulAnimal>>,
) {
    for (owner, animal, tr) in &fresh {
        let (a, scale) = anatomy(animal.species);
        let body = bodies.0.entry(animal.species).or_insert_with(|| {
            let mut matte = |color: Color, rough: f32| materials.add(StandardMaterial { base_color: color, perceptual_roughness: rough, ..default() });
            Body {
                skins: std::iter::once(&a.skin).chain(&a.ears).map(|s| meshes.add(s.mesh(a.paint))).collect(),
                bind: binds.add(SkinnedMeshInverseBindposes::from(a.bones.map(|b| Mat4::from_translation(-b)).to_vec())),
                fur: matte(Color::WHITE, 0.92),
                shell: matte(Color::WHITE, 0.35),
                dark: matte(Color::srgb(0.05, 0.04, 0.05), 0.15),
                collar: matte(Color::srgb(0.90, 0.32, 0.20), 0.8),
            }
        });
        let bones: Vec<Entity> = (0..BONES)
            .map(|i| {
                let from = if i == BODY { Vec3::ZERO } else { a.bones[PARENTS[i]] };
                commands.spawn((Transform::from_translation(a.bones[i] - from), Visibility::default())).id()
            })
            .collect();
        for i in 1..BONES {
            commands.entity(bones[PARENTS[i]]).add_child(bones[i]);
        }
        for (bone, at, extra) in &a.extras {
            let local = *at - a.bones[*bone];
            commands.entity(bones[*bone]).with_children(|p| match extra {
                Extra::Eye(r) => {
                    p.spawn((Mesh3d(meshes.add(Sphere::new(*r))), MeshMaterial3d(body.dark.clone()), Transform::from_translation(local)));
                }
                Extra::Nose(r) => {
                    p.spawn((Mesh3d(meshes.add(Sphere::new(*r))), MeshMaterial3d(body.dark.clone()), Transform::from_translation(local).with_scale(v(1.3, 0.8, 0.8))));
                }
                Extra::Crystal { radius, height, tilt } => {
                    p.spawn((
                        Mesh3d(meshes.add(crystal_mesh(*radius, *height))),
                        MeshMaterial3d(shared.crystal.clone()),
                        Transform::from_translation(local).with_rotation(Quat::from_euler(EulerRot::XYZ, tilt.x, tilt.y, tilt.z)),
                    ));
                }
                Extra::Shell(radii) => {
                    p.spawn((Mesh3d(meshes.add(shell_mesh(*radii))), MeshMaterial3d(body.shell.clone()), Transform::from_translation(local)));
                }
                Extra::Collar(r) => {
                    p.spawn((
                        TameCollar(owner),
                        Mesh3d(meshes.add(Torus { minor_radius: r * 0.16, major_radius: *r })),
                        MeshMaterial3d(body.collar.clone()),
                        Transform::from_translation(local).with_rotation(Quat::from_rotation_x(-0.45)),
                        Visibility::Hidden,
                    ));
                }
            });
        }
        let root = bones[BODY];
        let rig = Rig {
            owner,
            bones: bones.clone(),
            gait: a.gait,
            scale,
            last: tr.translation,
            pace: 0.0,
            phase: 0.0,
            graze: 0.0,
            clock: tr.translation.x * 7.0,
        };
        let figure = commands.spawn((rig, Transform::from_scale(Vec3::splat(scale)), Visibility::default())).add_child(root).id();
        for skin in &body.skins {
            let mesh = commands
                .spawn((
                    Mesh3d(skin.clone()),
                    MeshMaterial3d(body.fur.clone()),
                    SkinnedMesh { inverse_bindposes: body.bind.clone(), joints: bones.clone() },
                ))
                .id();
            commands.entity(figure).add_child(mesh);
        }
        commands.entity(owner).add_child(figure);
    }
}

// --- Mouvement ---

/// Angles (haut, bas) d'une patte à l'instant `t` de son cycle : appui en arrière, puis retour plié.
fn leg_angles(t: f32, swing: f32, hind: bool) -> (f32, f32) {
    let t = t.rem_euclid(1.0);
    let (upper, lift) = if t < 0.5 {
        (swing * (1.0 - 4.0 * t), 0.0)
    } else {
        let k = (t - 0.5) * 2.0;
        (-swing * (k * std::f32::consts::PI).cos(), (k * std::f32::consts::PI).sin())
    };
    (upper, lift * swing * if hind { 1.5 } else { -1.9 })
}

fn animate(
    time: Res<Time>,
    state: Res<ColonyState>,
    animals: Query<(&PeacefulAnimal, &Transform), Without<Rig>>,
    mut rigs: Query<&mut Rig>,
    mut bones: Query<&mut Transform, (Without<Rig>, Without<PeacefulAnimal>)>,
) {
    let dt = if state.paused { 0.0 } else { time.delta_secs() * state.speed };
    if dt <= 0.0 {
        return;
    }
    for mut rig in &mut rigs {
        let Ok((animal, tr)) = animals.get(rig.owner) else { continue };
        let g = rig.gait;
        let moved = (tr.translation - rig.last).with_y(0.0).length();
        rig.last = tr.translation;
        let k = (dt * 6.0).min(1.0);
        rig.pace += ((moved / dt).min(12.0) - rig.pace) * k;
        rig.clock += dt;
        // Une foulée couvre deux appuis : les pieds restent plantés au sol
        rig.phase = (rig.phase + moved / (4.0 * g.leg * rig.scale * g.swing.sin())).rem_euclid(1.0);
        let going = (rig.pace / 0.35).min(1.0);
        let running = rig.pace > g.run_pace;
        let want = if going < 0.3 && (rig.clock * 0.17).sin() > -0.3 { 1.0 } else { 0.0 };
        rig.graze += (want - rig.graze) * (dt * 1.8).min(1.0);
        let (t, clock, graze) = (rig.phase, rig.clock, rig.graze);

        let mut turn = |bone: usize, q: Quat| {
            if let Ok(mut b) = bones.get_mut(rig.bones[bone]) {
                b.rotation = b.rotation.slerp(q, (dt * 18.0).min(1.0));
            }
        };
        let offsets = if running { g.run } else { g.walk };
        for (i, offset) in offsets.iter().enumerate() {
            let (up, low) = leg_angles(t + offset, g.swing, i >= 2);
            turn(LEGS + i * 2, Quat::from_rotation_x(up * going));
            turn(LEGS + i * 2 + 1, Quat::from_rotation_x(low * going));
        }
        let step = (t * TAU * 2.0).sin() * going;
        let chew = if graze > 0.8 { (clock * 7.0).sin() * 0.05 } else { 0.0 };
        turn(NECK, Quat::from_rotation_x(g.graze * graze + step * 0.05) * Quat::from_rotation_y((clock * 0.6).sin() * 0.18 * (1.0 - going)));
        turn(HEAD, Quat::from_rotation_x(-g.graze * graze * 0.45 - step * 0.05 + chew) * Quat::from_rotation_y((clock * 0.43).sin() * 0.25 * (1.0 - graze)));
        let wag = (clock * if animal.tamed { 7.0 } else { 1.7 }).sin() * if animal.tamed { 0.45 } else { 0.18 };
        let stream = if running { -0.35 } else { 0.0 };
        turn(TAIL, Quat::from_rotation_x(stream) * Quat::from_rotation_y(wag));
        turn(TAIL_TIP, Quat::from_rotation_x(stream * 0.4) * Quat::from_rotation_y(wag * 0.8));
        // Les oreilles se dressent, frémissent, et se couchent pendant la fuite
        let twitch = (clock * 1.3).sin().powi(12) * 0.25;
        let back = if running { 0.55 } else { 0.0 };
        turn(EARS, Quat::from_rotation_x(back) * Quat::from_rotation_z(twitch));
        turn(EARS + 1, Quat::from_rotation_x(back) * Quat::from_rotation_z(-twitch));
        if let Ok(mut b) = bones.get_mut(rig.bones[BODY]) {
            let rest = body_height(animal.species);
            let gallop = if running { (t * TAU).sin() * 0.10 } else { 0.0 };
            b.translation.y = rest * (1.0 + 0.018 * step);
            b.rotation = Quat::from_rotation_x(gallop) * Quat::from_rotation_z((t * TAU).sin() * 0.03 * going);
        }
    }
}

/// Abattu, l'animal bascule sur le flanc, pattes molles, puis s'enfonce dans le sable.
fn collapse(
    time: Res<Time>,
    state: Res<ColonyState>,
    dead: Query<&Carcass>,
    mut rigs: Query<(&Rig, &mut Transform)>,
    mut bones: Query<&mut Transform, Without<Rig>>,
) {
    if state.paused {
        return;
    }
    let k = (time.delta_secs() * state.speed * 6.0).min(1.0);
    for (rig, mut figure) in &mut rigs {
        let Ok(body) = dead.get(rig.owner) else { continue };
        let down = (body.age / 0.7).min(1.0).powi(2);
        let (angle, height) = rig.gait.lie;
        figure.rotation = Quat::from_rotation_z(angle * down);
        figure.translation.y = height * down - (body.age - CARCASS_SINKS).max(0.0) * 0.35;
        for (bone, x) in [(NECK, -0.25), (HEAD, -0.2), (LEGS, 0.25), (LEGS + 1, -0.35), (LEGS + 2, 0.05), (LEGS + 3, -0.2), (LEGS + 4, -0.2), (LEGS + 5, 0.3), (LEGS + 6, 0.05), (LEGS + 7, 0.2), (TAIL, 0.1)] {
            if let Ok(mut b) = bones.get_mut(rig.bones[bone]) {
                b.rotation = b.rotation.slerp(Quat::from_rotation_x(x), k);
            }
        }
    }
}

fn body_height(species: Species) -> f32 {
    match species {
        Species::Fennec | Species::Carapace => 0.36,
        _ => 1.25,
    }
}

fn show_collars(animals: Query<&PeacefulAnimal>, mut collars: Query<(&TameCollar, &mut Visibility)>) {
    for (collar, mut vis) in &mut collars {
        let tamed = animals.get(collar.0).is_ok_and(|a| a.tamed);
        vis.set_if_neq(if tamed { Visibility::Inherited } else { Visibility::Hidden });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_animal_has_a_closed_and_fully_rigged_skin() {
        for species in [Species::Dromacristal, Species::Fennec, Species::Carapace] {
            let (a, _) = anatomy(species);
            assert_eq!(a.bones[BODY].y, body_height(species));
            for skin in std::iter::once(&a.skin).chain(&a.ears) {
                let mesh = skin.mesh(a.paint);
                let Some(Indices::U32(ix)) = mesh.indices() else { panic!("indices") };
                assert!(ix.len() > 600 && ix.len() < 120_000, "{species:?} {} triangles", ix.len() / 3);
                // Peau fermée et orientée : chaque arête est parcourue une fois dans chaque sens
                let mut edges: HashMap<(u32, u32), i32> = HashMap::new();
                for t in ix.chunks(3) {
                    for (p, q) in [(t[0], t[1]), (t[1], t[2]), (t[2], t[0])] {
                        *edges.entry((p.min(q), p.max(q))).or_default() += if p < q { 1 } else { -1 };
                    }
                }
                assert!(edges.values().all(|n| *n == 0), "{species:?} : peau trouee");
                let Some(VertexAttributeValues::Float32x4(w)) = mesh.attribute(Mesh::ATTRIBUTE_JOINT_WEIGHT) else { panic!("poids") };
                assert!(w.iter().all(|w| (w.iter().sum::<f32>() - 1.0).abs() < 0.01));
                println!("{species:?} {} triangles", ix.len() / 3);
            }
        }
    }

    #[test]
    fn a_leg_pushes_back_on_the_ground_and_lifts_when_returning() {
        let (start, low) = leg_angles(0.0, 0.5, false);
        assert!(start > 0.0 && low == 0.0);
        assert!(leg_angles(0.49, 0.5, false).0 < -0.4);
        assert!(leg_angles(0.75, 0.5, false).1 < -0.5 && leg_angles(0.75, 0.5, true).1 > 0.5);
    }
}
