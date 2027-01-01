mod animals;
mod armory;
mod atmosphere;
mod attacks;
mod awakening;
mod buildings;
mod camera;
mod colonists;
mod crew_panel;
mod expedition;
mod expedition_panel;
mod fauna;
mod figures;
mod food;
mod food_ui;
mod haul;
mod health;
mod heatwave;
mod hud;
mod icons;
mod industry;
mod map;
mod menu;
mod meteors;
mod models;
mod monsters;
mod mood;
mod mood_panel;
mod nav;
mod outcome;
mod pick;
mod props;
mod research;
mod research_panel;
mod save;
mod schedule;
mod session;
mod shaders;
mod skills;
mod state;
mod ui;
mod ui_extras;
mod vfx;
mod world;

use bevy::prelude::*;
use bevy::window::PresentMode;

use animals::AnimalsPlugin;
use atmosphere::AtmospherePlugin;
use buildings::BuildingsPlugin;
use camera::CameraPlugin;
use colonists::ColonistsPlugin;
use crew_panel::CrewPanelPlugin;
use expedition::ExpeditionPlugin;
use expedition_panel::ExpeditionPanelPlugin;
use fauna::FaunaPlugin;
use figures::FiguresPlugin;
use hud::HudPlugin;
use map::MapCode;
use outcome::OutcomePlugin;
use food::FoodPlugin;
use food_ui::FoodUiPlugin;
use models::ModelsPlugin;
use monsters::MonstersPlugin;
use mood_panel::MoodPanelPlugin;
use research_panel::ResearchPanelPlugin;
use save::{SaveFile, SavePlugin};
use schedule::SchedulePlugin;
use session::SessionPlugin;
use shaders::ShadersPlugin;
use state::{ActiveDilemma, AppScreen, ColonyState, DamageBuildingEvent, Selection, SpawnVfxEvent, TriggerRaidEvent};
use ui::UiPlugin;
use ui_extras::UiExtrasPlugin;
use vfx::VfxPlugin;
use world::WorldPlugin;

fn main() {
    App::new()
        .insert_resource(ClearColor(Color::srgb(0.86, 0.66, 0.48)))
        .insert_resource(MapCode::random())
        .insert_resource(SaveFile::standard())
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
                // La synchronisation verticale bloque l'affichage (~200 ms/image) sur certains
                // portables à double carte graphique ; sans elle : ~11 ms/image.
                present_mode: PresentMode::AutoNoVsync,
                ..default()
            }),
            ..default()
        }))
        // Après DefaultPlugins : init_state a besoin de StatesPlugin
        .init_state::<AppScreen>()
        .add_plugins((
            SessionPlugin,
            OutcomePlugin,
            ShadersPlugin,
            WorldPlugin,
            AtmospherePlugin,
            BuildingsPlugin,
            ColonistsPlugin,
            FaunaPlugin,
            VfxPlugin,
            CameraPlugin,
            UiPlugin,
            HudPlugin,
            (CrewPanelPlugin, SchedulePlugin, ResearchPanelPlugin, FoodPlugin, FoodUiPlugin, MoodPanelPlugin),
            UiExtrasPlugin,
            (ExpeditionPlugin, ExpeditionPanelPlugin, SavePlugin, FiguresPlugin, AnimalsPlugin, MonstersPlugin, ModelsPlugin),
        ))
        .add_plugins((awakening::AwakeningPlugin, industry::IndustryPlugin, armory::ArmoryPlugin, attacks::AttacksPlugin, nav::NavPlugin, heatwave::HeatWavePlugin, meteors::MeteorsPlugin, pick::PickPlugin, menu::MenuPlugin))
        .run();
}
