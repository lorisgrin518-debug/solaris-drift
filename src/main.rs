mod atmosphere;
mod buildings;
mod camera;
mod colonists;
mod fauna;
mod shaders;
mod state;
mod ui;
mod ui_extras;
mod vfx;
mod world;

use bevy::prelude::*;

use atmosphere::AtmospherePlugin;
use buildings::BuildingsPlugin;
use camera::CameraPlugin;
use colonists::ColonistsPlugin;
use fauna::FaunaPlugin;
use shaders::ShadersPlugin;
use state::{ActiveDilemma, AppScreen, ColonyState, DamageBuildingEvent, Selection, SpawnVfxEvent, TriggerRaidEvent};
use ui::UiPlugin;
use ui_extras::UiExtrasPlugin;
use vfx::VfxPlugin;
use world::WorldPlugin;

fn main() {
    App::new()
        .insert_resource(ClearColor(Color::srgb(0.86, 0.66, 0.48)))
        .init_state::<AppScreen>()
        .init_resource::<ColonyState>()
        .init_resource::<Selection>()
        .init_resource::<ActiveDilemma>()
        .add_event::<DamageBuildingEvent>()
        .add_event::<TriggerRaidEvent>()
        .add_event::<SpawnVfxEvent>()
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
            VfxPlugin,
            CameraPlugin,
            UiPlugin,
            UiExtrasPlugin,
        ))
        .run();
}
