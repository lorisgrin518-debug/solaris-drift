use bevy::prelude::*;

use crate::buildings::{Building, FallingDebris};
use crate::colonists::Colonist;
use crate::fauna::{HostileCreature, PeacefulAnimal};
use crate::state::{ActiveDilemma, AppScreen, ColonyState, Selection};
use crate::ui::CrewCardBtn;
use crate::vfx::VfxItem;
use crate::world::{AlienNest, Monolith, ResourceNode};

/// Cycle de vie d'une partie : remise à zéro complète quand le joueur choisit « Nouvelle partie ».
pub struct SessionPlugin;

impl Plugin for SessionPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<GameSession>()
            .configure_sets(
                OnExit(AppScreen::MainMenu),
                (
                    NewGameSet::Clear.run_if(new_game_requested),
                    NewGameSet::Spawn.run_if(new_game_requested),
                )
                    .chain(),
            )
            .add_systems(OnExit(AppScreen::MainMenu), clear_game.in_set(NewGameSet::Clear))
            .add_systems(OnEnter(AppScreen::Playing), mark_game_started);
    }
}

#[derive(Resource, Default)]
pub struct GameSession {
    /// Une partie est en cours : le menu principal propose de la continuer.
    pub started: bool,
    /// « Nouvelle partie » a été choisi : tout est recréé en quittant le menu.
    pub reset_requested: bool,
}

/// Les systèmes de création du contenu s'inscrivent dans `Spawn`, exécuté après `Clear`.
#[derive(SystemSet, Debug, Clone, PartialEq, Eq, Hash)]
pub enum NewGameSet {
    Clear,
    Spawn,
}

fn new_game_requested(session: Res<GameSession>) -> bool {
    session.reset_requested
}

/// Tout ce qui appartient à une partie (le terrain et le décor sont conservés).
type GameEntityFilter = Or<(
    With<Building>,
    With<FallingDebris>,
    With<Colonist>,
    With<HostileCreature>,
    With<PeacefulAnimal>,
    With<ResourceNode>,
    With<AlienNest>,
    With<Monolith>,
    With<VfxItem>,
    With<CrewCardBtn>,
)>;

fn clear_game(
    mut commands: Commands,
    entities: Query<Entity, GameEntityFilter>,
    mut state: ResMut<ColonyState>,
    mut selection: ResMut<Selection>,
    mut dilemma: ResMut<ActiveDilemma>,
) {
    for e in &entities {
        commands.entity(e).despawn_recursive();
    }
    *state = ColonyState::default();
    *selection = Selection::default();
    *dilemma = ActiveDilemma::default();
}

fn mark_game_started(mut session: ResMut<GameSession>) {
    session.started = true;
    session.reset_requested = false;
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::buildings::BuildingsPlugin;
    use crate::colonists::ColonistsPlugin;
    use crate::fauna::FaunaPlugin;
    use crate::shaders::OasisWaterMaterial;
    use crate::state::{DamageBuildingEvent, SpawnVfxEvent, TriggerRaidEvent};
    use crate::world::WorldPlugin;
    use bevy::state::app::StatesPlugin;

    fn headless_game() -> App {
        let mut app = App::new();
        app.add_plugins((MinimalPlugins, AssetPlugin::default(), StatesPlugin))
            .init_asset::<Mesh>()
            .init_asset::<Image>()
            .init_asset::<StandardMaterial>()
            .init_asset::<OasisWaterMaterial>()
            .init_state::<AppScreen>()
            .init_resource::<ColonyState>()
            .init_resource::<Selection>()
            .init_resource::<ActiveDilemma>()
            .add_event::<DamageBuildingEvent>()
            .add_event::<TriggerRaidEvent>()
            .add_event::<SpawnVfxEvent>()
            .add_plugins((SessionPlugin, WorldPlugin, BuildingsPlugin, ColonistsPlugin, FaunaPlugin));
        app.update();
        app
    }

    fn go_to(app: &mut App, screen: AppScreen) {
        app.world_mut().resource_mut::<NextState<AppScreen>>().set(screen);
        app.update();
    }

    fn count<C: Component>(app: &mut App) -> usize {
        app.world_mut().query::<&C>().iter(app.world()).count()
    }

    /// Abîme la partie en cours : ressources, colon mort, bâtiment et monolithe modifiés.
    fn play_a_bit(app: &mut App) {
        let world = app.world_mut();
        world.resource_mut::<ColonyState>().day = 9;
        world.resource_mut::<ColonyState>().monoliths_active = 2;
        world.query::<&mut Colonist>().iter_mut(world).next().unwrap().health = 0.0;
        world.query::<&mut Monolith>().iter_mut(world).next().unwrap().active = true;
        let b = world.query_filtered::<Entity, With<Building>>().iter(world).next().unwrap();
        world.entity_mut(b).despawn_recursive();
    }

    #[test]
    fn new_game_resets_everything() {
        let mut app = headless_game();
        let initial = (
            count::<Colonist>(&mut app),
            count::<Building>(&mut app),
            count::<ResourceNode>(&mut app),
            count::<AlienNest>(&mut app),
            count::<Monolith>(&mut app),
            count::<PeacefulAnimal>(&mut app),
        );
        assert_eq!(initial, (4, 5, 48, 3, 3, 4));

        go_to(&mut app, AppScreen::Playing);
        play_a_bit(&mut app);
        go_to(&mut app, AppScreen::MainMenu);
        app.world_mut().resource_mut::<GameSession>().reset_requested = true;
        go_to(&mut app, AppScreen::Playing);

        let after = (
            count::<Colonist>(&mut app),
            count::<Building>(&mut app),
            count::<ResourceNode>(&mut app),
            count::<AlienNest>(&mut app),
            count::<Monolith>(&mut app),
            count::<PeacefulAnimal>(&mut app),
        );
        assert_eq!(after, initial);
        let world = app.world_mut();
        assert_eq!(world.resource::<ColonyState>().day, 1);
        assert_eq!(world.resource::<ColonyState>().monoliths_active, 0);
        assert!(world.query::<&Colonist>().iter(world).all(|c| c.health > 0.0));
        assert!(world.query::<&Monolith>().iter(world).all(|m| !m.active));
        assert!(!world.resource::<GameSession>().reset_requested);
    }

    #[test]
    fn continuing_keeps_the_current_game() {
        let mut app = headless_game();
        go_to(&mut app, AppScreen::Playing);
        play_a_bit(&mut app);
        go_to(&mut app, AppScreen::MainMenu);
        go_to(&mut app, AppScreen::Playing);

        assert_eq!(app.world().resource::<ColonyState>().day, 9);
        assert_eq!(count::<Building>(&mut app), 4);
    }
}
