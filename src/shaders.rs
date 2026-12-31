use bevy::image::{ImageAddressMode, ImageSampler, ImageSamplerDescriptor};
use bevy::pbr::NotShadowCaster;
use bevy::prelude::*;
use bevy::render::mesh::Indices;
use bevy::render::render_asset::RenderAssetUsages;
use bevy::render::render_resource::{AsBindGroup, Extent3d, ShaderRef, ShaderType, TextureDimension, TextureFormat};

use crate::awakening::{clear_sky, oasis_growth};
use crate::state::{ColonyState, Weather};

pub struct ShadersPlugin;

impl Plugin for ShadersPlugin {
    fn build(&self, app: &mut App) {
        app.add_plugins((
            MaterialPlugin::<OasisWaterMaterial>::default(),
            MaterialPlugin::<DesertSkyMaterial>::default(),
        ))
        .add_systems(Startup, spawn_sky_dome)
        .add_systems(Update, update_shader_uniforms);
    }
}

#[derive(Clone, Copy, ShaderType)]
pub struct WaterUniforms {
    pub time: f32,
    pub _pad0: f32,
    pub _pad1: f32,
    pub _pad2: f32,
    pub sun_dir: Vec4,
    pub sky_color: Vec4,
    pub center: Vec4,
}

#[derive(Asset, TypePath, AsBindGroup, Clone)]
pub struct OasisWaterMaterial {
    #[uniform(0)]
    pub uniforms: WaterUniforms,
}

impl Material for OasisWaterMaterial {
    fn fragment_shader() -> ShaderRef {
        "shaders/oasis_water.wgsl".into()
    }

    fn alpha_mode(&self) -> AlphaMode {
        AlphaMode::Blend
    }
}

#[derive(Clone, Copy, ShaderType)]
pub struct SkyUniforms {
    pub top_color: Vec4,
    pub horizon_color: Vec4,
    pub sun_dir: Vec4,
    pub params: Vec4,
}

#[derive(Asset, TypePath, AsBindGroup, Clone)]
pub struct DesertSkyMaterial {
    #[uniform(0)]
    pub uniforms: SkyUniforms,
}

impl Material for DesertSkyMaterial {
    fn fragment_shader() -> ShaderRef {
        "shaders/desert_sky.wgsl".into()
    }
}

#[derive(Component)]
pub struct SkyDome;

/// Génère une sphère inversée pour le dôme de ciel (visible de l'intérieur).
fn inverted_sky_sphere(radius: f32) -> Mesh {
    let mut mesh = Sphere::new(radius).mesh().ico(3).unwrap();
    if let Some(Indices::U32(idx)) = mesh.indices_mut() {
        for tri in idx.chunks_exact_mut(3) {
            tri.swap(1, 2);
        }
    }
    mesh
}

fn spawn_sky_dome(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut sky_mats: ResMut<Assets<DesertSkyMaterial>>,
) {
    let mat = sky_mats.add(DesertSkyMaterial {
        uniforms: SkyUniforms {
            top_color: Vec4::new(0.16, 0.36, 0.60, 1.0),
            horizon_color: Vec4::new(0.94, 0.72, 0.50, 1.0),
            sun_dir: Vec4::new(0.5, 0.6, 0.3, 0.0),
            params: Vec4::ZERO,
        },
    });
    commands.spawn((
        SkyDome,
        // Sans cela, le dôme masque le soleil et plonge toute la carte dans l'ombre
        NotShadowCaster,
        Mesh3d(meshes.add(inverted_sky_sphere(420.0))),
        MeshMaterial3d(mat),
        Transform::default(),
    ));
}

fn update_shader_uniforms(
    time: Res<Time>,
    state: Res<ColonyState>,
    mut water_mats: ResMut<Assets<OasisWaterMaterial>>,
    mut sky_mats: ResMut<Assets<DesertSkyMaterial>>,
) {
    let t = time.elapsed_secs();
    let ang = ((state.hour - 6.0) / 12.0) * std::f32::consts::PI;
    let day_k = (ang.sin() * 1.4).clamp(0.0, 1.0);
    let dusk = (1.0 - (day_k - 0.35).abs() * 2.8).max(0.0);
    let storm_k = if state.weather == Weather::Storm { 0.75 } else { 0.0 };
    let flare_k = if state.weather == Weather::Flare { 1.0 } else { 0.0 };
    let sun_dir = Vec3::new(ang.cos() * 0.85, ang.sin().max(-0.15), 0.35).normalize();

    let awake = clear_sky(state.life);
    let top = Vec3::new(0.02, 0.03, 0.09)
        .lerp(Vec3::new(0.16, 0.38, 0.62).lerp(Vec3::new(0.12, 0.40, 0.78), awake), day_k)
        .lerp(Vec3::new(0.18, 0.12, 0.28), dusk * 0.65)
        .lerp(Vec3::new(0.52, 0.32, 0.18), storm_k);
    let horizon = Vec3::new(0.08, 0.09, 0.18)
        .lerp(Vec3::new(0.95, 0.72, 0.50).lerp(Vec3::new(0.62, 0.80, 0.92), awake), day_k)
        .lerp(Vec3::new(0.92, 0.42, 0.26), dusk * 0.8)
        .lerp(Vec3::new(0.76, 0.50, 0.28), storm_k);

    let hot = if state.heat_wave.is_on() { 0.6 * day_k } else { 0.0 };
    let top = top.lerp(Vec3::new(0.78, 0.62, 0.38), hot);
    let horizon = horizon.lerp(Vec3::new(1.0, 0.82, 0.48), hot);

    for (_, m) in sky_mats.iter_mut() {
        m.uniforms.top_color = top.extend(1.0);
        m.uniforms.horizon_color = horizon.extend(1.0);
        m.uniforms.sun_dir = sun_dir.extend(0.0);
        m.uniforms.params = Vec4::new(t, (1.0 - day_k * 1.4).max(0.0) * (1.0 - storm_k), flare_k, 0.0);
    }
    for (_, m) in water_mats.iter_mut() {
        m.uniforms.time = t;
        m.uniforms.center.w = oasis_growth(state.life);
        m.uniforms.sun_dir = sun_dir.extend(0.0);
        m.uniforms.sky_color = horizon.lerp(top, 0.5).extend(1.0);
    }
}

/// Génère une Normal Map tangente procédurale d'ondulations de sable pour le terrain PBR.
pub fn generate_sand_normal_image() -> Image {
    let size: usize = 256;
    let mut h = vec![0.0_f32; size * size];
    for y in 0..size {
        for x in 0..size {
            let fx = x as f32 / size as f32 * std::f32::consts::TAU;
            let fy = y as f32 / size as f32 * std::f32::consts::TAU;
            let ripple = (fy * 8.0 + (fx * 2.0).sin() * 1.8).sin() * 0.5 + 0.5;
            let micro = (fy * 20.0 + fx * 4.0).sin() * 0.05;
            let hash = ((x as f32 * 127.1 + y as f32 * 311.7).sin() * 43758.5453).fract();
            h[y * size + x] = (ripple * 0.72 + micro + (hash - 0.5) * 0.04).clamp(0.0, 1.0);
        }
    }

    let mut data = Vec::with_capacity(size * size * 4);
    let strength = 1.15_f32;
    for y in 0..size {
        for x in 0..size {
            let xm = (x + size - 1) % size;
            let xp = (x + 1) % size;
            let ym = (y + size - 1) % size;
            let yp = (y + 1) % size;
            let dx = (h[y * size + xp] - h[y * size + xm]) * strength;
            let dy = (h[yp * size + x] - h[ym * size + x]) * strength;
            let n = Vec3::new(-dx, -dy, 1.0).normalize();
            data.push(((n.x * 0.5 + 0.5) * 255.0) as u8);
            data.push(((n.y * 0.5 + 0.5) * 255.0) as u8);
            data.push(((n.z * 0.5 + 0.5) * 255.0) as u8);
            data.push(255);
        }
    }

    let mut img = Image::new(
        Extent3d { width: size as u32, height: size as u32, depth_or_array_layers: 1 },
        TextureDimension::D2,
        data,
        TextureFormat::Rgba8Unorm,
        RenderAssetUsages::default(),
    );
    img.sampler = ImageSampler::Descriptor(ImageSamplerDescriptor {
        address_mode_u: ImageAddressMode::Repeat,
        address_mode_v: ImageAddressMode::Repeat,
        ..default()
    });
    img
}
