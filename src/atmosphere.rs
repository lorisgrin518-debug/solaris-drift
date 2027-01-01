use bevy::pbr::{FogVolume, VolumetricLight};
use bevy::prelude::*;
use rand::Rng;

use crate::awakening::clear_sky;
use crate::heatwave::EXTRA_DEGREES;
use crate::state::{AppScreen, ColonyState, Weather};

pub struct AtmospherePlugin;

impl Plugin for AtmospherePlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(Startup, setup_lighting)
            .add_systems(Update, update_atmosphere);
    }
}

#[derive(Component)]
pub struct SunLight;

fn setup_lighting(mut commands: Commands) {
    commands.insert_resource(AmbientLight {
        color: Color::srgb(0.95, 0.80, 0.65),
        brightness: 320.0,
    });
    commands.spawn((
        SunLight,
        VolumetricLight,
        DirectionalLight {
            illuminance: 24_000.0,
            shadows_enabled: true,
            color: Color::srgb(1.0, 0.92, 0.78),
            ..default()
        },
        Transform::from_xyz(60.0, 80.0, 35.0).looking_at(Vec3::ZERO, Vec3::Y),
    ));
    // Volume de poussière désertique éclairé par les rayons du soleil
    commands.spawn((
        FogVolume {
            density_factor: 0.012,
            fog_color: Color::srgb(0.95, 0.74, 0.52),
            scattering: 0.42,
            ..default()
        },
        Transform::from_xyz(0.0, 14.0, 0.0).with_scale(Vec3::new(220.0, 42.0, 220.0)),
    ));
}

fn update_atmosphere(
    time: Res<Time>,
    screen: Res<State<AppScreen>>,
    mut state: ResMut<ColonyState>,
    mut clear_color: ResMut<ClearColor>,
    mut ambient: ResMut<AmbientLight>,
    mut suns: Query<(&mut DirectionalLight, &mut Transform), With<SunLight>>,
    mut fogs: Query<&mut DistanceFog>,
    mut dust: Query<&mut FogVolume>,
) {
    let dt = if state.paused || *screen.get() != AppScreen::Playing { 0.0 } else { time.delta_secs() * state.speed };
    if dt > 0.0 {
        state.hour += dt / crate::state::HOUR;
        if state.hour >= 24.0 {
            state.hour -= 24.0;
            state.day += 1;
            let d = state.day;
            state.log(format!("Jour {d}"));
        }
        if !state.heat_wave.is_on() {
            state.weather_timer -= dt * 10.0 / crate::state::HOUR;
        }
        if state.weather_timer <= 0.0 {
            let mut rng = rand::thread_rng();
            let r: f32 = rng.gen();
            state.weather = if r < 0.60 {
                Weather::Clear
            } else if r < 0.82 {
                Weather::Storm
            } else {
                Weather::Flare
            };
            state.weather_timer = rng.gen_range(65.0..145.0);
            match state.weather {
                Weather::Storm => state.log("Tempete de sable en approche !"),
                Weather::Flare => state.log("Eruption solaire : surchauffe reseau !"),
                Weather::Clear => state.log("Ciel degage sur Khepri-IV."),
            }
        }
    }

    let ang = ((state.hour - 6.0) / 12.0) * std::f32::consts::PI;
    let day_k = (ang.sin() * 1.4).clamp(0.0, 1.0);
    let dusk = (1.0 - (day_k - 0.35).abs() * 2.8).max(0.0);
    state.temp_c = 8.0
        + day_k * 34.0
        + if state.weather == Weather::Flare { 9.0 } else { 0.0 }
        + if state.heat_wave.is_on() { EXTRA_DEGREES } else { 0.0 }
        - if state.weather == Weather::Storm { 5.0 } else { 0.0 };

    // Couleur du ciel & brouillard atmosphérique
    let night_c = Vec3::new(0.05, 0.07, 0.14);
    // La poussière retombe et le ciel bleuit à mesure que Khepri se réveille
    let awake = clear_sky(state.life);
    let day_c = Vec3::new(0.86, 0.66, 0.48).lerp(Vec3::new(0.56, 0.74, 0.86), awake * 0.85);
    let dusk_c = Vec3::new(0.84, 0.40, 0.24);
    let storm_c = Vec3::new(0.72, 0.46, 0.26);
    let mut sky = night_c.lerp(day_c, day_k).lerp(dusk_c, dusk * 0.7);
    if state.weather == Weather::Storm {
        sky = sky.lerp(storm_c, 0.72);
    }
    // Air blanc et jaune des grandes chaleurs
    if state.heat_wave.is_on() {
        sky = sky.lerp(Vec3::new(0.98, 0.80, 0.46), 0.6 * day_k);
    }
    let col = Color::srgb(sky.x, sky.y, sky.z);
    clear_color.0 = col;
    ambient.brightness = 110.0 + day_k * 260.0;

    if let Ok((mut light, mut tr)) = suns.get_single_mut() {
        let mult = match state.weather {
            Weather::Clear if state.heat_wave.is_on() => 1.3,
            Weather::Clear => 1.0,
            Weather::Storm => 0.45,
            Weather::Flare => 1.45,
        };
        light.illuminance = (1_500.0 + day_k * 17_500.0) * mult;
        *tr = Transform::from_xyz(ang.cos() * 80.0, ang.sin().max(0.15) * 90.0, 35.0)
            .looking_at(Vec3::ZERO, Vec3::Y);
    }

    for mut d in &mut dust {
        d.density_factor = 0.012 * (1.0 - 0.8 * awake);
    }
    for mut fog in &mut fogs {
        fog.color = col;
        fog.falloff = match state.weather {
            Weather::Storm => FogFalloff::Exponential { density: 0.020 },
            _ => FogFalloff::Exponential { density: 0.0042 },
        };
    }
}
