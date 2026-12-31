//! Maillages procéduraux partagés par le décor, les ressources et les bâtiments.
use bevy::prelude::*;
use bevy::render::mesh::PrimitiveTopology;
use bevy::render::render_asset::RenderAssetUsages;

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
