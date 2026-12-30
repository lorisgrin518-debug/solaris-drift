mod atmosphere;
mod buildings;
mod camera;
mod colonists;
mod fauna;
mod shaders;
mod state;
mod ui;
mod world;

use bevy::prelude::*;

use atmosphere::AtmospherePlugin;
use buildings::BuildingsPlugin;
use camera::CameraPlugin;
use colonists::ColonistsPlugin;
use fauna::FaunaPlugin;
use shaders::ShadersPlugin;
use state::{AppScreen, ColonyState, DamageBuildingEvent, Selection, TriggerRaidEvent};
use ui::UiPlugin;
use world::WorldPlugin;

fn main() {
    App::new()
        .insert_resource(ClearColor(Color::srgb(0.86, 0.66, 0.48)))
        .init_state::<AppScreen>()
        .init_resource::<ColonyState>()
        .init_resource::<Selection>()
        .add_event::<DamageBuildingEvent>()
        .add_event::<TriggerRaidEvent>()
        .add_plugins(DefaultPlugins.set(WindowPlugin {
            primary_window: Some(Window {
                title: "Solaris Drift — Khepri-IV (Rust + Bevy)".into(),
                resolution: (1440.0_f32, 840.0_f32).into(),
                ..default()
            }),
            ..default()
        }))
        .add_plugins((
            ShadersPlugin,
            WorldPlugin,
            AtmospherePlugin,
            BuildingsPlugin,
            ColonistsPlugin,
            FaunaPlugin,
            CameraPlugin,
            UiPlugin,
        ))
        .run();
}
