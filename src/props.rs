//! Maillages procéduraux partagés par le décor, les ressources et les bâtiments.
use bevy::prelude::*;
use bevy::render::mesh::{Indices, PrimitiveTopology};
use bevy::render::render_asset::RenderAssetUsages;
use rand::rngs::StdRng;
use rand::{Rng, SeedableRng};

/// Touffe de végétation : brins triangulaires courbés vers l'extérieur.
pub fn tuft_mesh(blades: usize, radius: f32, height: f32, seed: u64) -> Mesh {
    let mut rng = StdRng::seed_from_u64(seed);
    let (mut positions, mut normals, mut uvs) = (Vec::new(), Vec::new(), Vec::new());
    for i in 0..blades {
        let a = (i as f32 + rng.gen_range(0.0..0.8)) / blades as f32 * std::f32::consts::TAU;
        let out = Vec3::new(a.cos(), 0.0, a.sin());
        let side = Vec3::new(-a.sin(), 0.0, a.cos()) * rng.gen_range(0.035..0.06) * (height / 0.6);
        let base = out * rng.gen_range(0.0..radius * 0.45);
        let h = height * rng.gen_range(0.65..1.0);
        let mid = base + out * radius * 0.35 + Vec3::Y * h * 0.62;
        let tip = base + out * radius + Vec3::Y * h;
        for tri in [[base - side, base + side, mid + side * 0.7], [base - side, mid + side * 0.7, mid - side * 0.7], [mid - side * 0.7, mid + side * 0.7, tip]] {
            for v in tri {
                positions.push(v.to_array());
                normals.push((Vec3::Y + out * 0.4).normalize().to_array());
                uvs.push([0.0, 0.0]);
            }
        }
    }
    let count = positions.len() as u32;
    let mut mesh = Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::default());
    mesh.insert_attribute(Mesh::ATTRIBUTE_POSITION, positions);
    mesh.insert_attribute(Mesh::ATTRIBUTE_NORMAL, normals);
    mesh.insert_attribute(Mesh::ATTRIBUTE_UV_0, uvs);
    mesh.insert_indices(Indices::U32((0..count).collect()));
    mesh
}

/// Rocher à facettes : sphère grossière déformée, ombrée à plat.
pub fn rock_mesh(radius: f32, seed: u64) -> Mesh {
    let mut rng = StdRng::seed_from_u64(seed);
    let phase = Vec3::new(rng.gen_range(0.0..6.0), rng.gen_range(0.0..6.0), rng.gen_range(0.0..6.0));
    let mut mesh = Sphere::new(radius).mesh().ico(2).expect("subdivision valide");
    if let Some(bevy::render::mesh::VertexAttributeValues::Float32x3(ps)) = mesh.attribute_mut(Mesh::ATTRIBUTE_POSITION) {
        for p in ps {
            let v = Vec3::from_array(*p);
            let n = v / radius;
            let k = 0.86 + 0.16 * (n.x * 3.1 + phase.x).sin() + 0.13 * (n.z * 3.7 + phase.y).sin() + 0.09 * (n.y * 5.0 + phase.z).cos();
            *p = (v * k * Vec3::new(1.0, 0.72, 1.0)).to_array();
        }
    }
    mesh.duplicate_vertices();
    mesh.compute_flat_normals();
    mesh
}

/// Prisme cristallin à 6 faces terminé en pointe, posé sur y = 0.
pub fn crystal_mesh(radius: f32, height: f32) -> Mesh {
    let mut positions: Vec<[f32; 3]> = Vec::new();
    let ring = |i: usize, r: f32, y: f32| {
        let a = i as f32 / 6.0 * std::f32::consts::TAU;
        [a.cos() * r, y, a.sin() * r]
    };
    for i in 0..6 {
        let (b0, b1) = (ring(i, radius * 0.75, 0.0), ring(i + 1, radius * 0.75, 0.0));
        let (t0, t1) = (ring(i, radius, height * 0.7), ring(i + 1, radius, height * 0.7));
        positions.extend([b0, t0, b1, b1, t0, t1, t0, [0.0, height, 0.0], t1]);
    }
    let count = positions.len();
    let mut mesh = Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::default());
    mesh.insert_attribute(Mesh::ATTRIBUTE_POSITION, positions);
    mesh.insert_attribute(Mesh::ATTRIBUTE_UV_0, vec![[0.0f32, 0.0]; count]);
    mesh.compute_flat_normals();
    mesh
}
