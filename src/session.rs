use bevy::prelude::*;

use crate::buildings::{Building, FallingDebris};
use crate::colonists::Colonist;
use crate::fauna::{Carcass, HostileCreature, PeacefulAnimal};
use crate::meteors::{Meteor, ZoneMark};
use crate::monsters::AcidGlob;
use crate::state::{ActiveDilemma, AppScreen, ColonyState, Selection};
use crate::hud::CrewUi;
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
                    NewGameSet::Load.run_if(new_game_requested),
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
    /// Remplace le contenu de départ par celui d'une sauvegarde.
    Load,
}

fn new_game_requested(session: Res<GameSession>) -> bool {
    session.reset_requested
}

/// Tout ce qui appartient à une partie (le terrain et le décor sont refaits par `world`).
type GameEntityFilter = Or<(
    With<Building>,
    With<FallingDebris>,
    With<Colonist>,
    With<HostileCreature>,
    With<PeacefulAnimal>,
    With<Carcass>,
    With<AcidGlob>,
    With<ResourceNode>,
    With<AlienNest>,
    With<Monolith>,
    With<VfxItem>,
    With<Meteor>,
    With<ZoneMark>,
    With<CrewUi>,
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
    use crate::health::Ailment;
    use crate::atmosphere::AtmospherePlugin;
    use crate::buildings::BuildingsPlugin;
    use crate::colonists::ColonistsPlugin;
    use crate::expedition::{launch, Destination, ExpeditionPlugin};
    use crate::fauna::FaunaPlugin;
    use crate::food::{FoodPlugin, Pantry};
    use crate::map::MapCode;
    use crate::outcome::{Outcome, OutcomePlugin};
    use crate::save::{PendingLoad, SaveFile, SavePlugin};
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
            .init_resource::<ClearColor>()
            .init_resource::<ColonyState>()
            .init_resource::<Selection>()
            .init_resource::<ActiveDilemma>()
            .add_event::<DamageBuildingEvent>()
            .add_event::<TriggerRaidEvent>()
            .add_event::<SpawnVfxEvent>()
            .add_plugins((SessionPlugin, OutcomePlugin, AtmospherePlugin, WorldPlugin, BuildingsPlugin, ColonistsPlugin, FaunaPlugin, FoodPlugin, ExpeditionPlugin, SavePlugin))
            .add_plugins((crate::awakening::AwakeningPlugin, crate::attacks::AttacksPlugin, crate::nav::NavPlugin, crate::heatwave::HeatWavePlugin, crate::meteors::MeteorsPlugin));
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
        assert_eq!(initial, (4, 5, 73, 3, 3, 4));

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
    fn a_new_code_changes_the_map_and_the_old_code_brings_it_back() {
        let mut app = headless_game();
        let mut play = |code: &str| {
            go_to(&mut app, AppScreen::MainMenu);
            app.world_mut().resource_mut::<MapCode>().draft = code.into();
            app.world_mut().resource_mut::<GameSession>().reset_requested = true;
            go_to(&mut app, AppScreen::Playing);
            let entities = app.world().entities().len();
            let world = app.world_mut();
            let mut spots: Vec<_> = world
                .query_filtered::<&Transform, Or<(With<ResourceNode>, With<Monolith>)>>()
                .iter(world)
                .map(|t| (t.translation.x.to_bits(), t.translation.z.to_bits()))
                .collect();
            spots.sort();
            (entities, spots)
        };
        let (first, other, again) = (play("KARUMI"), play("ZODENA"), play("KARUMI"));
        assert_ne!(first.1, other.1);
        assert!(first == again, "meme code : meme carte, sans reste de la precedente");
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

    /// Fait avancer la partie de 0,8 s de jeu par image.
    fn run_hours(app: &mut App, hours: f32) {
        app.insert_resource(bevy::time::TimeUpdateStrategy::ManualDuration(std::time::Duration::from_millis(200)));
        app.world_mut().resource_mut::<ColonyState>().speed = 4.0;
        for _ in 0..(hours * crate::state::HOUR / 0.8).round() as usize {
            app.update();
        }
    }

    fn screen(app: &App) -> AppScreen {
        app.world().resource::<State<AppScreen>>().get().clone()
    }

    #[test]
    fn colony_without_supplies_is_lost() {
        let mut app = headless_game();
        go_to(&mut app, AppScreen::Playing);
        let world = app.world_mut();
        for e in world.query_filtered::<Entity, Or<(With<Building>, With<ResourceNode>)>>().iter(world).collect::<Vec<_>>() {
            world.entity_mut(e).despawn_recursive();
        }
        let mut st = world.resource_mut::<ColonyState>();
        (st.water, st.food, st.pantry) = (0.0, 0.0, Pantry::empty());

        run_hours(&mut app, 12.0);
        assert_eq!(screen(&app), AppScreen::Playing, "la mort ne doit pas etre immediate");
        // L'oasis sauve de la soif, pas de la faim
        run_hours(&mut app, 84.0);
        assert_eq!(screen(&app), AppScreen::Ended);
        assert_eq!(*app.world().resource::<Outcome>(), Outcome::Defeat);
        assert!(!app.world().resource::<GameSession>().started);
    }

    #[test]
    fn with_an_empty_tank_the_crew_drinks_from_the_wild() {
        use crate::world::NodeKind;
        let mut app = before_the_heat(500.0);
        let mut said = String::new();
        for h in 0..60 {
            let world = app.world_mut();
            let mut s = world.resource_mut::<ColonyState>();
            (s.water, s.food) = (0.0, 100.0);
            s.meteors = crate::meteors::Meteors::aimed(500.0, Vec2::ZERO);
            // Même en crise, on boit
            if h == 0 { crew_member(world, "Teo Marsh").morale = 1.0; }
            calm_hours(&mut app, 1);
            said += &app.world().resource::<ColonyState>().logs.join("|");
            let world = app.world_mut();
            for c in world.query::<&Colonist>().iter(world) {
                assert!(c.water > 0.0 && c.health > 90.0, "{} eau {} sante {} ({})", c.name, c.water, c.health, c.status);
            }
        }
        assert!(said.contains("a bu a l'oasis"));

        // Un cactus tout proche évite le trajet ; une gourde inconnue ne se boit pas
        let world = app.world_mut();
        for e in world.query_filtered::<Entity, With<ResourceNode>>().iter(world).collect::<Vec<_>>() {
            world.entity_mut(e).despawn_recursive();
        }
        let here = Vec3::new(-20.0, 0.0, -20.0);
        let [gourd, cactus] = [(NodeKind::Gourd, 0.0), (NodeKind::Cactus, 3.0)].map(|(kind, x)| {
            world.spawn((ResourceNode { kind, amount: 20.0, marked: false }, Transform::from_translation(here + Vec3::X * x))).id()
        });
        world.resource_mut::<ColonyState>().water = 0.0;
        let (mut c, mut t) = world.query::<(&mut Colonist, &mut Transform)>().iter_mut(world).next().unwrap();
        c.water = 9.0;
        t.translation = here;
        run_hours(&mut app, 1.5);
        let left = |e: Entity| app.world().get::<ResourceNode>(e).unwrap().amount;
        assert_eq!((left(gourd), left(cactus)), (20.0, 15.0));
    }

    #[test]
    fn holding_the_relay_wins_once() {
        let mut app = headless_game();
        go_to(&mut app, AppScreen::Playing);
        app.world_mut().resource_mut::<ColonyState>().monoliths_active = 3;
        run_hours(&mut app, 6.0);
        assert_eq!(screen(&app), AppScreen::Playing);
        run_hours(&mut app, 7.0);
        assert_eq!(screen(&app), AppScreen::Ended);
        assert_eq!(*app.world().resource::<Outcome>(), Outcome::Victory);

        // On peut continuer sans redéclencher la victoire
        go_to(&mut app, AppScreen::Playing);
        run_hours(&mut app, 2.0);
        assert_eq!(screen(&app), AppScreen::Playing);
    }

    fn crew_member<'a>(world: &'a mut World, name: &str) -> Mut<'a, Colonist> {
        world.query::<&mut Colonist>().iter_mut(world).find(|c| c.name == name).unwrap()
    }

    #[test]
    fn the_doctor_treats_an_injured_crewmate_with_one_medkit() {
        let mut app = headless_game();
        go_to(&mut app, AppScreen::Playing);
        let world = app.world_mut();
        let mut teo = crew_member(world, "Teo Marsh");
        teo.body.catch(Ailment::Wound);
        teo.health = 30.0;
        run_hours(&mut app, 4.0);
        let world = app.world_mut();
        assert_eq!(world.resource::<ColonyState>().meds, 1);
        let teo = crew_member(world, "Teo Marsh");
        assert!(!teo.body.needs_care() && teo.health > 60.0);
        assert!(teo.status.starts_with("Alite"), "{}", teo.status);
        // Deux jours de lit au plus, et le travail reprend
        for _ in 0..30 { run_hours(&mut app, 1.0); }
        assert!(!crew_member(app.world_mut(), "Teo Marsh").body.is_ill());
    }

    #[test]
    fn the_infirmary_has_one_bed_and_saves_the_medkits() {
        let mut app = before_the_heat(500.0);
        app.world_mut().spawn((Building::built(crate::state::BuildingType::Medbay), Transform::from_xyz(6.0, 0.0, 6.0)));
        let world = app.world_mut();
        for name in ["Teo Marsh", "Ayla Varn"] {
            crew_member(world, name).body.catch(Ailment::Wound);
        }
        world.resource_mut::<ColonyState>().meds = 0;
        run_hours(&mut app, 2.0);
        let nursed = |app: &mut App| app.world_mut().query::<&Colonist>().iter(app.world()).filter(|c| c.status == "Alite (soins)").count();
        assert_eq!(nursed(&mut app), 1);
        for _ in 0..24 { run_hours(&mut app, 1.0); }
        let world = app.world_mut();
        assert!(world.query::<&Colonist>().iter(world).all(|c| !c.body.needs_care()), "chacun son tour");
    }

    #[test]
    fn an_ordered_colonist_does_only_that_job_then_waits() {
        use crate::{buildings::BuildStatus, colonists::ColonistOrder, skills::Job};
        let mut app = before_the_heat(500.0);
        let world = app.world_mut();
        for mut n in world.query::<&mut ResourceNode>().iter_mut(world) { n.marked = true; }
        // Les autres sont tenus à l'écart : seul Teo construit
        for mut c in world.query::<&mut Colonist>().iter_mut(world) { c.drafted = true; }
        let [near, far] = [(5.0, 8.0), (11.0, 9.0)].map(|(x, z)| {
            let mut site = Building::built(crate::state::BuildingType::Campfire);
            (site.status, site.progress) = (BuildStatus::Blueprint, 0.0);
            world.spawn((site, Transform::from_translation(crate::state::ground_pos(x, z, 0.0)))).id()
        });
        crew_member(world, "Teo Marsh").obey(ColonistOrder::Work(Job::Build, far));
        run_hours(&mut app, 4.0);
        let world = app.world_mut();
        let done = |e: Entity| world.get::<Building>(e).unwrap().status == BuildStatus::Built;
        assert!(done(far) && !done(near), "il fait ce chantier, pas le plus proche");
        assert_eq!(crew_member(world, "Teo Marsh").status, "A vos ordres");
        // Au lit sur ordre, puis debout une fois repose
        let mut teo = crew_member(world, "Teo Marsh");
        teo.rest = 50.0;
        teo.obey(ColonistOrder::Sleep);
        run_hours(&mut app, 2.0);
        assert!(crew_member(app.world_mut(), "Teo Marsh").resting);
        run_hours(&mut app, 3.0);
        let teo = crew_member(app.world_mut(), "Teo Marsh");
        assert!(!teo.resting && teo.rest > 75.0 && teo.status == "A vos ordres", "{} {}", teo.rest, teo.status);
    }

    #[test]
    fn a_controlled_colonist_waits_for_orders_until_released() {
        use crate::colonists::ColonistOrder;
        let mut app = before_the_heat(500.0);
        let world = app.world_mut();
        for mut n in world.query::<&mut ResourceNode>().iter_mut(world) { n.marked = true; }
        let mut teo = crew_member(world, "Teo Marsh");
        teo.toggle_control();
        let spot = crate::state::ground_pos(6.0, 5.0, 0.0);
        teo.order = ColonistOrder::MoveTo(spot);
        run_hours(&mut app, 2.0);
        // Arrivé, il reste là, même quand l'alerte rappelle les autres à leur poste
        for alert in [false, true] {
            app.world_mut().resource_mut::<ColonyState>().alert = alert;
            run_hours(&mut app, 3.0);
            let world = app.world_mut();
            let (c, t) = world.query::<(&Colonist, &Transform)>().iter(world).find(|(c, _)| c.name == "Teo Marsh").unwrap();
            assert_eq!(c.status, "A vos ordres");
            assert!(t.translation.distance(spot) < 2.0);
        }
        let world = app.world_mut();
        world.resource_mut::<ColonyState>().alert = false;
        crew_member(world, "Teo Marsh").toggle_control();
        run_hours(&mut app, 1.0);
        assert_ne!(crew_member(app.world_mut(), "Teo Marsh").status, "A vos ordres");
    }

    #[test]
    fn a_controlled_colonist_still_eats_and_drinks() {
        let mut app = before_the_heat(500.0);
        let world = app.world_mut();
        world.resource_mut::<ColonyState>().food = 200.0;
        let mut teo = crew_member(world, "Teo Marsh");
        teo.toggle_control();
        (teo.water, teo.food) = (35.0, 35.0);
        run_hours(&mut app, 24.0);
        let teo = crew_member(app.world_mut(), "Teo Marsh");
        assert!(teo.drafted && teo.water > 20.0 && teo.food > 10.0, "eau {} faim {}", teo.water, teo.food);
    }

    #[test]
    fn an_emergency_wakes_the_healer_at_night() {
        let mut app = before_the_heat(500.0);
        let world = app.world_mut();
        world.resource_mut::<ColonyState>().hour = 23.0;
        for mut c in world.query::<&mut Colonist>().iter_mut(world) { c.rest = 40.0; }
        run_hours(&mut app, 2.0);
        let world = app.world_mut();
        assert!(world.query::<&Colonist>().iter(world).all(|c| c.resting));
        crew_member(world, "Teo Marsh").body.catch(Ailment::Wound);
        run_hours(&mut app, 3.0);
        assert!(!crew_member(app.world_mut(), "Teo Marsh").body.needs_care());
    }

    #[test]
    fn the_only_healer_treats_their_own_wound() {
        use crate::skills::{Job, Priority};
        let mut app = before_the_heat(500.0);
        let world = app.world_mut();
        for mut c in world.query::<&mut Colonist>().iter_mut(world) {
            if c.name != "Iris Kalo" { c.priorities.0[Job::Heal as usize] = Priority::Never; }
        }
        crew_member(world, "Iris Kalo").body.catch(Ailment::Burn);
        run_hours(&mut app, 5.0);
        let world = app.world_mut();
        assert!(world.resource::<ColonyState>().meds < 2);
        assert!(crew_member(world, "Iris Kalo").status.starts_with("Alite"));
    }

    #[test]
    fn a_job_set_to_never_is_left_undone() {
        use crate::skills::{Job, Priorities, Priority};
        let mut app = headless_game();
        go_to(&mut app, AppScreen::Playing);
        let world = app.world_mut();
        for mut c in world.query::<&mut Colonist>().iter_mut(world) {
            c.priorities = Priorities([Priority::Never; 9]);
        }
        for mut n in world.query::<&mut ResourceNode>().iter_mut(world) {
            n.marked = true;
        }
        run_hours(&mut app, 4.0);
        let world = app.world_mut();
        assert_eq!(world.resource::<ColonyState>().harvested_count, 0);
        crew_member(world, "Teo Marsh").priorities.0[Job::Mine as usize] = Priority::High;
        run_hours(&mut app, 4.0);
        assert!(app.world().resource::<ColonyState>().harvested_count > 0);
    }

    #[test]
    fn an_incapable_colonist_never_does_the_job_even_at_high_priority() {
        use crate::skills::{Priorities, Priority};
        let mut app = headless_game();
        go_to(&mut app, AppScreen::Playing);
        let world = app.world_mut();
        for mut c in world.query::<&mut Colonist>().iter_mut(world) {
            c.priorities = Priorities([Priority::Never; 9]);
        }
        // Teo est incapable de soigner
        crew_member(world, "Teo Marsh").priorities = Priorities([Priority::High, Priority::Never, Priority::Never, Priority::Never, Priority::Never, Priority::Never, Priority::Never, Priority::Never, Priority::Never]);
        crew_member(world, "Iris Kalo").body.catch(Ailment::Wound);
        run_hours(&mut app, 4.0);
        assert_eq!(app.world().resource::<ColonyState>().meds, 2);
        assert!(crew_member(app.world_mut(), "Iris Kalo").body.needs_care());
    }

    #[test]
    fn the_crew_follows_its_schedule_through_the_day() {
        let mut app = headless_game();
        go_to(&mut app, AppScreen::Playing);
        let statuses = |app: &mut App| {
            let world = app.world_mut();
            let hour = world.resource::<ColonyState>().hour;
            (hour, world.query::<&Colonist>().iter(world).map(|c| c.status).collect::<Vec<_>>())
        };
        run_hours(&mut app, 13.0);
        let (hour, s) = statuses(&mut app);
        assert!(s.iter().all(|s| *s == "Se detend"), "{hour} {s:?}");
        run_hours(&mut app, 4.0);
        let (hour, s) = statuses(&mut app);
        assert!(s.iter().all(|s| s.contains("dormir") || s.contains("Dort")), "{hour} {s:?}");
        run_hours(&mut app, 10.0);
        let (hour, s) = statuses(&mut app);
        assert!(s.iter().all(|s| !s.contains("Dort") && *s != "Se detend"), "{hour} {s:?}");
    }

    #[test]
    fn a_picked_plant_is_studied_at_the_lab() {
        use crate::research::Species;
        use crate::world::NodeKind;
        let mut app = headless_game();
        go_to(&mut app, AppScreen::Playing);
        let world = app.world_mut();
        for mut n in world.query::<&mut ResourceNode>().iter_mut(world) {
            n.marked = n.kind == NodeKind::Aloe;
        }
        run_hours(&mut app, 8.0);
        let world = app.world_mut();
        let st = world.resource::<ColonyState>();
        assert!(st.research.has_sample(Species::Aloe) && !st.research.knows(Species::Aloe));
        assert_eq!(st.meds, 2);
        let left = world.query::<&ResourceNode>().iter(world).filter(|n| n.kind == NodeKind::Aloe).count();
        assert_eq!(left, 5, "un echantillon suffit : les plantes sont gardees");

        world.spawn((Building::built(crate::state::BuildingType::Lab), Transform::from_xyz(-8.0, 0.0, -8.0)));
        run_hours(&mut app, 30.0);
        let st = app.world().resource::<ColonyState>();
        assert!(st.research.knows(Species::Aloe));
        assert!(st.science >= crate::research::SPECIES_SCIENCE);
        assert!(st.meds > 2, "une fois l'usage connu, la cueillette reprend et donne des kits");
    }

    #[test]
    fn a_marked_animal_is_hunted_and_the_herd_comes_back() {
        let mut app = headless_game();
        go_to(&mut app, AppScreen::Playing);
        let world = app.world_mut();
        for mut a in world.query::<&mut PeacefulAnimal>().iter_mut(world) {
            a.toggle_hunt();
        }
        run_hours(&mut app, 24.0);
        assert!(app.world().resource::<ColonyState>().meat > 0.0);
        assert!(count::<PeacefulAnimal>(&mut app) < 4);
        run_hours(&mut app, 140.0);
        assert_eq!(count::<PeacefulAnimal>(&mut app), 4);
    }

    #[test]
    fn a_killed_animal_leaves_the_herd_then_its_body_vanishes() {
        let mut app = headless_game();
        go_to(&mut app, AppScreen::Playing);
        let world = app.world_mut();
        let prey = world.query_filtered::<Entity, With<PeacefulAnimal>>().iter(world).next().unwrap();
        crate::fauna::bring_down(&mut world.commands(), prey);
        world.flush();
        run_hours(&mut app, 0.16);
        assert_eq!((count::<PeacefulAnimal>(&mut app), count::<Carcass>(&mut app)), (3, 1));
        run_hours(&mut app, 1.0);
        assert_eq!(count::<Carcass>(&mut app), 0);
        assert!(app.world().get_entity(prey).is_err(), "le corps a disparu");
    }

    #[test]
    fn a_killed_monster_leaves_a_body_and_stops_attacking() {
        use crate::fauna::{bring_down, spawn_hostile, HostileKind};
        let mut app = headless_game();
        go_to(&mut app, AppScreen::Playing);
        let world = app.world_mut();
        let foe = spawn_hostile(&mut world.commands(), HostileKind::Golem, bevy::math::Vec3::new(60.0, 0.0, 60.0));
        world.flush();
        assert_eq!(count::<HostileCreature>(&mut app), 1);
        let world = app.world_mut();
        bring_down(&mut world.commands(), foe);
        world.flush();
        run_hours(&mut app, 0.3);
        assert_eq!((count::<HostileCreature>(&mut app), count::<Carcass>(&mut app)), (0, 1));
        run_hours(&mut app, 1.0);
        assert_eq!(count::<Carcass>(&mut app), 0);
    }

    fn hostile_at(app: &mut App, kind: crate::fauna::HostileKind, x: f32, z: f32) -> Entity {
        let world = app.world_mut();
        let foe = crate::fauna::spawn_hostile(&mut world.commands(), kind, bevy::math::Vec3::ZERO);
        world.flush();
        world.get_mut::<Transform>(foe).unwrap().translation = crate::state::ground_pos(x, z, 0.0);
        foe
    }

    #[test]
    fn the_crew_drops_its_work_to_defend_the_base() {
        use crate::fauna::HostileKind;
        let mut app = headless_game();
        go_to(&mut app, AppScreen::Playing);
        let world = app.world_mut();
        let weak = world.query::<(Entity, &Colonist)>().iter(world).next().unwrap().0;
        world.get_mut::<Colonist>(weak).unwrap().health = 30.0;
        for x in [18.0, 22.0] {
            hostile_at(&mut app, HostileKind::Burrower, x, 4.0);
        }
        let mut seen = Vec::new();
        for _ in 0..40 {
            run_hours(&mut app, 0.1);
            let world = app.world_mut();
            for (e, c) in world.query::<(Entity, &Colonist)>().iter(world) {
                seen.push((e, c.status));
            }
        }
        assert!(seen.iter().filter(|(_, s)| *s == "Defend la base").map(|(e, _)| e).collect::<std::collections::HashSet<_>>().len() >= 2);
        assert!(!seen.contains(&(weak, "Defend la base")), "un blesse grave ne combat pas");
        assert_eq!(count::<HostileCreature>(&mut app), 0, "les creatures sont abattues");
        assert_eq!(count::<Building>(&mut app), 5);
        run_hours(&mut app, 0.5);
        let world = app.world_mut();
        assert!(world.query::<&Colonist>().iter(world).all(|c| c.status != "Defend la base" && c.is_alive()));
    }

    #[test]
    fn monsters_keep_their_distance_then_go_home_when_nobody_is_left() {
        use crate::fauna::HostileKind;
        let mut app = headless_game();
        go_to(&mut app, AppScreen::Playing);
        let world = app.world_mut();
        for mut c in world.query::<&mut Colonist>().iter_mut(world) {
            c.away = crate::colonists::Away::Gone;
        }
        let (a, b) = (hostile_at(&mut app, HostileKind::Golem, 30.0, 0.0), hostile_at(&mut app, HostileKind::Golem, 30.0, 0.0));
        run_hours(&mut app, 0.6);
        let at = |app: &App, e| app.world().get::<Transform>(e).unwrap().translation;
        assert!(at(&app, a).distance(at(&app, b)) > 2.5);
        let world = app.world_mut();
        let all: Vec<Entity> = world.query_filtered::<Entity, With<Building>>().iter(world).collect();
        for e in all {
            world.entity_mut(e).despawn_recursive();
        }
        run_hours(&mut app, 24.0);
        assert_eq!(count::<HostileCreature>(&mut app), 0, "elles sont rentrees au nid");
    }

    /// Trois champs et une cuisine doivent nourrir l'équipage sans aucune autre aide.
    #[test]
    fn fields_and_a_kitchen_feed_the_crew() {
        use crate::food::Field;
        use crate::state::BuildingType;
        let mut app = headless_game();
        go_to(&mut app, AppScreen::Playing);
        let world = app.world_mut();
        for i in 0..3 {
            world.spawn((Building::built(BuildingType::Field), Field::default(), Transform::from_xyz(-9.0 + i as f32 * 5.0, 0.0, 12.0), Visibility::default()));
        }
        world.spawn((Building::built(BuildingType::Kitchen), Transform::from_xyz(9.0, 0.0, 9.0)));
        world.spawn((Building::built(BuildingType::Battery), Transform::from_xyz(12.0, 0.0, 9.0)));
        // Ni nid ni météorites : on ne juge ici que les vivres
        world.resource_mut::<ColonyState>().meteors = crate::meteors::Meteors::aimed(500.0, Vec2::splat(90.0));
        for mut n in world.query::<&mut AlienNest>().iter_mut(world) {
            n.alive = false;
        }
        for day in 1..=6 {
            run_hours(&mut app, 24.0);
            let world = app.world_mut();
            let morale: Vec<i32> = world.query::<&Colonist>().iter(world).map(|c| c.morale as i32).collect();
            let st = world.resource::<ColonyState>();
            println!("CHAMPS J+{day} rations{:.0} repas{} eau{:.0} moral{morale:?}", st.food, st.pantry.total(), st.water);
        }
        let world = app.world_mut();
        let st = world.resource::<ColonyState>();
        assert!(st.food > 40.0 && st.food < 199.0 && st.pantry.total() > 0 && st.water > 20.0);
        assert!(world.query::<&Colonist>().iter(world).all(|c| c.health > 90.0));
    }

    /// Envoie ces colons en expédition.
    fn send(app: &mut App, dest: Destination, names: &'static [&'static str]) {
        use bevy::ecs::system::RunSystemOnce;
        app.world_mut()
            .run_system_once(move |mut state: ResMut<ColonyState>, mut q: Query<(Entity, &mut Colonist)>| {
                let team: Vec<Entity> = q.iter().filter(|(_, c)| names.contains(&c.name)).map(|(e, _)| e).collect();
                launch(&mut state, &mut q, dest, &team).expect("depart refuse");
            })
            .unwrap();
    }

    #[test]
    fn an_expedition_leaves_the_map_and_brings_loot_home() {
        let mut app = headless_game();
        go_to(&mut app, AppScreen::Playing);
        send(&mut app, Destination::Ruins, &["Dr. Senn", "Teo Marsh"]);
        run_hours(&mut app, 8.0);
        for name in ["Dr. Senn", "Teo Marsh"] {
            let c = crew_member(app.world_mut(), name);
            assert!(c.is_alive() && !c.is_present(), "{name} {}", c.status);
        }
        let world = app.world_mut();
        assert_eq!(world.query::<(&Colonist, &Visibility)>().iter(world).filter(|(_, v)| **v == Visibility::Hidden).count(), 2);
        assert_eq!(world.resource::<ColonyState>().science, 0.0);

        run_hours(&mut app, 13.0);
        let world = app.world_mut();
        let state = world.resource::<ColonyState>();
        println!("EXPEDITION {:?}", state.expeditions.report);
        assert!(state.science >= 40.0 && state.expeditions.trip.is_none());
        assert!(!state.expeditions.is_ready(Destination::Ruins), "le site doit se reposer");
        assert!(crew_member(world, "Dr. Senn").is_present());
        assert!(crew_member(world, "Dr. Senn").causes().iter().any(|(l, _)| *l == "Retour d'expedition"));
    }

    #[test]
    fn answering_a_distress_signal_brings_a_new_colonist() {
        let mut app = headless_game();
        go_to(&mut app, AppScreen::Playing);
        run_hours(&mut app, 31.0);
        assert!(app.world().resource::<ColonyState>().expeditions.is_ready(Destination::Signal));
        send(&mut app, Destination::Signal, &["Teo Marsh"]);
        run_hours(&mut app, 16.0);
        assert_eq!(count::<Colonist>(&mut app), 5);
        let mira = crew_member(app.world_mut(), "Mira Solen");
        assert!(mira.is_present() && mira.away == crate::colonists::Away::Here, "{}", mira.status);

        // Une nouvelle partie repart à quatre
        go_to(&mut app, AppScreen::MainMenu);
        app.world_mut().resource_mut::<GameSession>().reset_requested = true;
        go_to(&mut app, AppScreen::Playing);
        assert_eq!(count::<Colonist>(&mut app), 4);
    }

    /// Contenu d'une sauvegarde, sans l'ordre arbitraire des ensembles.
    fn saved_json(path: &std::path::Path) -> serde_json::Value {
        let mut v: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(path).expect("sauvegarde absente")).unwrap();
        for set in ["samples", "done", "progress"] {
            v["state"]["research"][set].as_array_mut().unwrap().sort_by_key(|x| x.to_string());
        }
        for list in ["nodes", "nests", "monoliths", "animals", "hostiles"] {
            v[list].as_array_mut().unwrap().sort_by_key(|x| x.to_string());
        }
        v
    }

    /// Maintient la Vie à un niveau donné pendant quelques heures de jeu.
    fn live_at(app: &mut App, life: f32, hours: usize) {
        for _ in 0..hours * 4 {
            app.world_mut().resource_mut::<ColonyState>().life = life;
            run_hours(app, 0.25);
        }
    }

    #[test]
    fn an_attack_is_announced_then_comes_and_the_next_one_waits() {
        let mut app = headless_game();
        go_to(&mut app, AppScreen::Playing);
        let wait = |app: &mut App, hours: f32| {
            // L'équipage est à l'abri et le camp silencieux : seul le calendrier compte
            for _ in 0..hours as usize {
                app.world_mut().resource_mut::<ColonyState>().resonance = 0.0;
                app.world_mut().resource_mut::<ActiveDilemma>().current = None;
                app.world_mut().resource_mut::<ColonyState>().paused = false;
                run_hours(app, 1.0);
            }
            let s = app.world().resource::<ColonyState>();
            (s.attack.announced_in().is_some(), s.logs.iter().filter(|l| l.contains("ATTAQUE :")).count())
        };
        assert_eq!(wait(&mut app, 40.0), (false, 0));
        assert_eq!(count::<HostileCreature>(&mut app), 0);
        assert_eq!(wait(&mut app, 9.0), (true, 0));
        assert_eq!(wait(&mut app, 7.0), (false, 1));
    }

    #[test]
    fn without_a_nest_no_attack_comes_and_noise_brings_it_sooner() {
        let left = |nests: bool, resonance: f32| {
            let mut app = headless_game();
            go_to(&mut app, AppScreen::Playing);
            let world = app.world_mut();
            for mut n in world.query::<&mut AlienNest>().iter_mut(world) {
                n.alive = nests;
            }
            world.resource_mut::<ColonyState>().resonance = resonance;
            run_hours(&mut app, 4.0);
            let s = app.world().resource::<ColonyState>();
            serde_json::to_value(s.attack).unwrap()["hours"].as_f64().unwrap()
        };
        let (none, calm, loud) = (left(false, 90.0), left(true, 0.0), left(true, 90.0));
        assert!((none - 52.0).abs() < 0.01 && (calm - 48.0).abs() < 0.2 && (loud - 46.0).abs() < 0.3, "{none} {calm} {loud}");
    }

    #[test]
    fn picked_plants_come_back_where_they_grew() {
        let mut app = headless_game();
        go_to(&mut app, AppScreen::Playing);
        let world = app.world_mut();
        for mut n in world.query::<&mut AlienNest>().iter_mut(world) {
            n.alive = false;
        }
        let spots = |app: &mut App| -> Vec<[i32; 2]> {
            let world = app.world_mut();
            world.query::<(&ResourceNode, &Transform)>().iter(world).filter(|(n, _)| n.kind.is_plant()).map(|(_, t)| [(t.translation.x * 10.0) as i32, (t.translation.z * 10.0) as i32]).collect()
        };
        let all = spots(&mut app);
        let world = app.world_mut();
        for e in world.query::<(Entity, &ResourceNode)>().iter(world).filter(|(_, n)| n.kind.is_plant()).map(|(e, _)| e).collect::<Vec<_>>() {
            world.entity_mut(e).despawn_recursive();
        }
        assert_eq!(spots(&mut app).len(), 0);
        live_at(&mut app, 0.0, 32);
        let back = spots(&mut app);
        assert!((1..=3).contains(&back.len()), "{}", back.len());
        assert!(back.iter().all(|p| all.contains(p)));
        let world = app.world_mut();
        assert!(world.query::<&ResourceNode>().iter(world).all(|n| !n.kind.is_plant() || !n.marked));
    }

    #[test]
    fn the_desert_turns_green_and_a_new_game_brings_the_sand_back() {
        use crate::awakening::{Ground, Sprout};
        use bevy::render::mesh::VertexAttributeValues;
        let mut app = headless_game();
        go_to(&mut app, AppScreen::Playing);
        let look = |app: &mut App| {
            let world = app.world_mut();
            let plants = world.query_filtered::<&Visibility, With<Sprout>>().iter(world).filter(|v| **v != Visibility::Hidden).count();
            let handle = world.query_filtered::<&Mesh3d, With<Ground>>().single(world).0.clone();
            let mesh = world.resource::<Assets<Mesh>>().get(&handle).unwrap();
            let Some(VertexAttributeValues::Float32x4(c)) = mesh.attribute(Mesh::ATTRIBUTE_COLOR) else { panic!() };
            (plants, c.iter().filter(|c| c[1] > c[0]).count() as f32 / c.len() as f32)
        };
        assert_eq!(look(&mut app), (0, 0.0));
        let mut before = (0, 0.0);
        for (life, news) in [(25.0, "herbe"), (50.0, "gagne"), (75.0, "fleurs"), (100.0, "Toute la vallee")] {
            app.world_mut().resource_mut::<ColonyState>().life = life;
            app.update();
            app.update();
            let now = look(&mut app);
            assert!(now.0 > before.0 && now.1 > before.1, "{life} : {before:?} {now:?}");
            assert!(app.world().resource::<ColonyState>().logs.iter().any(|l| l.contains(news)), "{news}");
            before = now;
        }
        assert!(before.0 > 1000 && before.1 > 0.4, "{before:?}");
        go_to(&mut app, AppScreen::MainMenu);
        app.world_mut().resource_mut::<GameSession>().reset_requested = true;
        go_to(&mut app, AppScreen::Playing);
        app.update();
        assert_eq!(look(&mut app), (0, 0.0));
    }

    #[test]
    fn a_crew_turns_scrap_into_processors_on_its_own() {
        use crate::industry::Good;
        use crate::state::BuildingType;
        let mut app = headless_game();
        go_to(&mut app, AppScreen::Playing);
        let world = app.world_mut();
        for mut n in world.query::<&mut AlienNest>().iter_mut(world) {
            n.alive = false;
        }
        for (kind, x) in [(BuildingType::Furnace, -9.0), (BuildingType::Bench, 9.0), (BuildingType::Solar, 13.0), (BuildingType::Battery, 16.0)] {
            world.spawn((Building::built(kind), Transform::from_xyz(x, 0.0, 9.0)));
        }
        let mut state = world.resource_mut::<ColonyState>();
        state.research.learn_every_tech();
        (state.scrap, state.crystal) = (120.0, 80.0);
        for _ in 0..3 {
            let mut s = app.world_mut().resource_mut::<ColonyState>();
            (s.food, s.water) = (60.0, 60.0);
            run_hours(&mut app, 24.0);
            println!("MES {:?}", app.world().resource::<ColonyState>().goods);
        }
        let s = app.world().resource::<ColonyState>();
        assert!(s.goods.get(Good::Component) >= 2 && s.goods.get(Good::Cpu) >= 1 && s.can_build(BuildingType::Turret), "{:?}", s.goods);
    }

    /// Partie calme avec un bâtiment posé, et l'équipage armé de `weapon`.
    fn armed_camp(weapon: crate::state::WeaponKind) -> App {
        let mut app = headless_game();
        go_to(&mut app, AppScreen::Playing);
        let world = app.world_mut();
        for mut c in world.query::<&mut Colonist>().iter_mut(world) {
            c.weapon = weapon;
        }
        app
    }

    #[test]
    fn an_archer_climbs_the_tower_and_stays_out_of_reach() {
        use crate::fauna::{spawn_hostile, HostileCreature, HostileKind};
        use crate::state::{BuildingType, WeaponKind};
        use bevy::ecs::system::RunSystemOnce;
        let mut app = armed_camp(WeaponKind::Bow);
        app.world_mut().spawn((Building::built(BuildingType::Watchtower), Transform::from_xyz(0.0, 0.0, 9.0)));
        app.world_mut().run_system_once(|mut c: Commands| { spawn_hostile(&mut c, HostileKind::Golem, Vec3::new(0.0, 0.0, 30.0)); }).unwrap();
        let mut most = 0;
        for _ in 0..60 {
            run_hours(&mut app, 0.1);
            let world = app.world_mut();
            most = most.max(world.query::<&Colonist>().iter(world).filter(|c| c.on_watch()).count());
        }
        assert_eq!(most, 1, "un seul guetteur par tour");
        let world = app.world_mut();
        assert_eq!(world.query::<&HostileCreature>().iter(world).filter(|h| h.hp > 0.0).count(), 0);
        for (c, t) in world.query::<(&Colonist, &Transform)>().iter(world) {
            assert!(!c.on_watch() && (t.translation.y - crate::state::height_at(t.translation.x, t.translation.z)).abs() < 0.2, "{} est redescendu", c.name);
        }
    }

    #[test]
    fn a_fence_holds_ground_creatures_but_not_wasps() {
        use crate::fauna::{spawn_hostile, HostileCreature, HostileKind};
        use crate::state::{BuildingType, WeaponKind};
        use bevy::ecs::system::RunSystemOnce;
        let past = |kind: HostileKind| {
            let mut app = armed_camp(WeaponKind::Knife);
            let world = app.world_mut();
            let crew: Vec<Entity> = world.query_filtered::<Entity, With<Colonist>>().iter(world).collect();
            for e in crew {
                world.despawn(e);
            }
            for x in -6..=6 {
                world.spawn((Building::built(BuildingType::Fence), Transform::from_xyz(x as f32 * 3.3, 0.0, 14.0)));
            }
            world.run_system_once(move |mut c: Commands| { spawn_hostile(&mut c, kind, Vec3::new(0.0, 0.0, 24.0)); }).unwrap();
            run_hours(&mut app, 1.5);
            let world = app.world_mut();
            let z = world.query::<(&HostileCreature, &Transform)>().iter(world).map(|(_, t)| t.translation.z).fold(f32::MAX, f32::min);
            let hurt = world.query::<&Building>().iter(world).any(|b| b.kind == BuildingType::Fence && b.hp_ratio() < 1.0);
            (z, hurt)
        };
        let (z, hurt) = past(HostileKind::Skitter);
        assert!(z > 14.0 && hurt, "{z}");
        let (z, hurt) = past(HostileKind::Wasp);
        assert!(z < 14.0 && !hurt, "{z}");
    }

    #[test]
    fn a_colonist_makes_the_spears_that_were_ordered() {
        use crate::armory::{order, Gear};
        use crate::state::{BuildingType, WeaponKind};
        let mut app = armed_camp(WeaponKind::Knife);
        let world = app.world_mut();
        world.spawn((Building::built(BuildingType::Workshop), Transform::from_xyz(-8.0, 0.0, -8.0)));
        let mut s = world.resource_mut::<ColonyState>();
        s.scrap = 40.0;
        for _ in 0..2 {
            order(&mut s, Gear::Spear, true);
        }
        run_hours(&mut app, 12.0);
        let world = app.world_mut();
        assert_eq!(world.query::<&Colonist>().iter(world).filter(|c| c.weapon == WeaponKind::Spear).count(), 2);
    }

    /// Vraie souris simulée : la caméra regarde droit vers le bas, le curseur est à `x` pixels du bord gauche.
    #[test]
    fn a_fence_line_is_laid_with_the_mouse_and_turned_with_r() {
        use crate::camera::{BuildGhost, CameraPlugin, RtsCamera};
        use crate::state::BuildingType;
        use bevy::ecs::system::RunSystemOnce;
        use bevy::window::{PrimaryWindow, WindowCreated, WindowResized, WindowScaleFactorChanged};
        let mut app = headless_game();
        go_to(&mut app, AppScreen::Playing);
        app.init_resource::<ButtonInput<MouseButton>>()
            .init_resource::<ButtonInput<KeyCode>>()
            .init_resource::<bevy::input::mouse::AccumulatedMouseMotion>()
            .add_event::<bevy::input::mouse::MouseWheel>()
            .add_event::<bevy::input::mouse::MouseMotion>()
            .add_event::<WindowCreated>()
            .add_event::<WindowResized>()
            .add_event::<WindowScaleFactorChanged>()
            .init_resource::<bevy::render::camera::ManualTextureViews>()
            .init_resource::<crate::pick::Aim>()
            .add_plugins((CameraPlugin, crate::menu::MenuPlugin));
        let world = app.world_mut();
        world.resource_mut::<ColonyState>().scrap = 100.0;
        world.resource_mut::<Selection>().build_mode = Some(BuildingType::Fence);
        let window = world.spawn((Window { resolution: (800.0_f32, 800.0).into(), ..default() }, PrimaryWindow)).id();
        world.spawn((
            Camera::default(),
            PerspectiveProjection::default(),
            Transform::default(),
            RtsCamera { target: Vec3::new(0.0, 0.0, 20.0), dist: 40.0, yaw: 0.0, pitch: std::f32::consts::FRAC_PI_2 - 0.001 },
        ));
        world.run_system_once(bevy::render::camera::camera_system::<PerspectiveProjection>).unwrap();
        world.spawn((BuildGhost, Transform::default(), Visibility::Hidden));
        let mut click = |x: f32, turn: bool| {
            app.world_mut().get_mut::<Window>(window).unwrap().set_cursor_position(Some(Vec2::new(x, 400.0)));
            if turn {
                app.world_mut().resource_mut::<ButtonInput<KeyCode>>().press(KeyCode::KeyR);
            }
            app.update();
            app.world_mut().resource_mut::<ButtonInput<KeyCode>>().reset_all();
            app.update();
            app.world_mut().resource_mut::<ButtonInput<MouseButton>>().press(MouseButton::Left);
            app.update();
            app.world_mut().resource_mut::<ButtonInput<MouseButton>>().reset_all();
            app.update();
            let world = app.world_mut();
            let mut line: Vec<_> = world.query::<(&Building, &Transform)>().iter(world).filter(|(b, _)| b.kind == BuildingType::Fence).map(|(b, t)| (t.translation.x, b.turn)).collect();
            line.sort_by(|a, b| a.0.total_cmp(&b.0));
            (line, world.resource::<ColonyState>().scrap)
        };
        assert_eq!(click(400.0, false).0.len(), 1);
        // 24 pixels par mètre environ : le second se colle au premier, un troisième clic au même endroit ne coûte rien
        let (line, _) = click(490.0, false);
        assert_eq!(line.len(), 2);
        assert!((line[1].0 - line[0].0 - 2.0 * crate::buildings::BARRIER_HALF).abs() < 0.01, "{line:?}");
        assert_eq!(click(490.0, false), (line, 94.0));
        let (line, scrap) = click(650.0, true);
        assert_eq!((line.len(), scrap), (3, 91.0));
        assert!((line[2].1 - std::f32::consts::FRAC_PI_4).abs() < 0.001);
        // Le portail remplace la clôture qu'il survole, avec son orientation
        app.world_mut().resource_mut::<Selection>().build_mode = Some(BuildingType::Gate);
        let mut cursor = app.world_mut().get_mut::<Window>(window).unwrap();
        cursor.set_cursor_position(Some(Vec2::new(400.0, 400.0)));
        app.update();
        app.update();
        app.world_mut().resource_mut::<ButtonInput<MouseButton>>().press(MouseButton::Left);
        app.update();
        let world = app.world_mut();
        let of = |world: &mut World, kind: BuildingType| world.query::<&Building>().iter(world).filter(|b| b.kind == kind).map(|b| b.turn).collect::<Vec<_>>();
        assert_eq!((of(world, BuildingType::Fence).len(), of(world, BuildingType::Gate)), (2, vec![0.0]));
        assert_eq!(world.resource::<ColonyState>().scrap, 83.0);

        // Un clic sur un colon le choisit, un clic droit sur un chantier l'y envoie
        let (worker, site) = (Vec3::new(6.0, 0.0, 26.0), Vec3::new(-6.0, 0.0, 26.0));
        let teo = world.query_filtered::<Entity, With<Colonist>>().iter(world).next().unwrap();
        world.get_mut::<Transform>(teo).unwrap().translation = crate::state::ground_pos(worker.x, worker.z, 0.0);
        let plan = Building { status: crate::buildings::BuildStatus::Blueprint, ..Building::built(BuildingType::Lab) };
        let lab = world.spawn((plan, Transform::from_translation(crate::state::ground_pos(site.x, site.z, 0.0)))).id();
        world.resource_mut::<Selection>().build_mode = None;
        world.resource_mut::<ColonyState>().paused = true;
        world.resource_mut::<ButtonInput<MouseButton>>().reset_all();
        let mut click = |at: Vec3, button: MouseButton| {
            let world = app.world_mut();
            let (cam, tr) = world.query_filtered::<(&Camera, &Transform), With<RtsCamera>>().single(world);
            let pixel = cam.world_to_viewport(&GlobalTransform::from(*tr), crate::state::ground_pos(at.x, at.z, 0.9)).unwrap();
            world.get_mut::<Window>(window).unwrap().set_cursor_position(Some(pixel));
            world.resource_mut::<ButtonInput<MouseButton>>().press(button);
            app.update();
            let mut mouse = app.world_mut().resource_mut::<ButtonInput<MouseButton>>();
            mouse.clear();
            mouse.release(button);
            app.update();
            app.world_mut().resource_mut::<ButtonInput<MouseButton>>().reset_all();
            app.update();
            (app.world().resource::<Selection>().selected, app.world().get::<Colonist>(teo).unwrap().order)
        };
        use crate::state::SelectedKind;
        assert_eq!(click(worker, MouseButton::Left).0, Some(SelectedKind::Colonist(teo)));
        let (selected, order) = click(site, MouseButton::Right);
        assert_eq!(selected, Some(SelectedKind::Colonist(teo)));
        assert_eq!(order, crate::colonists::ColonistOrder::Work(crate::skills::Job::Build, lab));
        assert_eq!(click(site, MouseButton::Left).0, Some(SelectedKind::Building(lab)));
    }

    /// Partie où la vague de chaleur arrive dans `hours` heures, à 8 h du matin, sans attaque.
    fn before_the_heat(hours: f32) -> App {
        let mut app = headless_game();
        go_to(&mut app, AppScreen::Playing);
        let world = app.world_mut();
        for mut n in world.query::<&mut AlienNest>().iter_mut(world) {
            n.alive = false;
        }
        let mut s = world.resource_mut::<ColonyState>();
        s.hour = 8.0;
        s.heat_wave = crate::heatwave::HeatWave::Coming { hours, announced: false };
        app
    }

    fn calm_hours(app: &mut App, hours: usize) {
        for _ in 0..hours {
            app.world_mut().resource_mut::<ActiveDilemma>().current = None;
            app.world_mut().resource_mut::<ColonyState>().paused = false;
            run_hours(app, 1.0);
        }
    }

    #[test]
    fn a_heat_wave_is_announced_then_heats_up_then_passes() {
        let mut app = before_the_heat(14.0);
        let label = |app: &App| app.world().resource::<ColonyState>().heat_wave.label();
        calm_hours(&mut app, 1);
        assert_eq!(label(&app), None);
        calm_hours(&mut app, 3);
        assert!(label(&app).unwrap().starts_with("Canicule dans"));
        calm_hours(&mut app, 24);
        let s = app.world().resource::<ColonyState>();
        assert!(label(&app).unwrap().starts_with("CANICULE encore") && s.temp_c > 50.0, "{}", s.temp_c);
        calm_hours(&mut app, 40);
        assert_eq!(label(&app), None);
    }

    #[test]
    fn free_colonists_take_shade_but_one_kept_in_the_sun_falls_ill() {
        let mut app = before_the_heat(0.0);
        // Un ordre impossible à finir retient Teo en plein soleil, jusqu'au milieu de l'après-midi
        let mut hottest = 0.0f32;
        let mut shaded = false;
        for _ in 0..230 {
            let world = app.world_mut();
            let mut s = world.resource_mut::<ColonyState>();
            (s.water, s.food, s.paused) = (90.0, 90.0, false);
            world.resource_mut::<ActiveDilemma>().current = None;
            let far = Vec3::new(40.0, 0.0, 40.0);
            for (mut c, mut t) in world.query::<(&mut Colonist, &mut Transform)>().iter_mut(world) {
                if c.name == "Teo Marsh" {
                    c.order = crate::colonists::ColonistOrder::MoveTo(far);
                    t.translation = far - Vec3::X * 5.0;
                } else {
                    hottest = hottest.max(c.sun);
                    shaded |= c.status == "A l'ombre";
                }
            }
            run_hours(&mut app, 0.8 / crate::state::HOUR);
        }
        let world = app.world_mut();
        assert!(shaded && hottest < 90.0, "{hottest}");
        let teo = crew_member(world, "Teo Marsh");
        assert!(teo.sun >= 100.0 && teo.health < 100.0);
        assert!(world.resource::<ColonyState>().logs.iter().any(|l| l.contains("Coup de chaleur")));
    }

    #[test]
    fn meteors_hit_what_is_left_in_the_circle_and_leave_chunks() {
        use crate::meteors::{Fallen, Meteors};
        use crate::state::BuildingType;
        let mut app = before_the_heat(500.0);
        app.world_mut().resource_mut::<ColonyState>().meteors = Meteors::aimed(1.0, Vec2::ZERO);
        app.world_mut().resource_mut::<ColonyState>().day = 28;
        for x in [-6.0, -3.0, 3.0, 6.0] {
            for z in [-7.0, 7.0] {
                app.world_mut().spawn((Building::built(BuildingType::Depot), Transform::from_xyz(x, 0.0, z)));
            }
        }
        // Les colons ramassent vite : on retient le plus grand nombre de morceaux vus au sol
        let (mut fled, mut chunks) = (false, 0);
        for _ in 0..80 {
            // Une question à choix mettrait la partie en pause en pleine pluie
            app.world_mut().resource_mut::<ActiveDilemma>().current = None;
            app.world_mut().resource_mut::<ColonyState>().paused = false;
            run_hours(&mut app, 0.08);
            let world = app.world_mut();
            let falling = world.query::<&Meteor>().iter(world).count() > 0;
            chunks = chunks.max(world.query_filtered::<&ResourceNode, With<Fallen>>().iter(world).count());
            for (c, t) in world.query::<(&Colonist, &Transform)>().iter(world) {
                fled |= c.status == "S'abrite";
                assert!(!falling || t.translation.xz().length() > 13.0, "{} est reste dessous", c.name);
            }
            // La zone reste signalée tant qu'une roche est en l'air
            assert!(!falling || world.resource::<ColonyState>().meteors.label().is_some());
        }
        let world = app.world_mut();
        assert!(fled && world.query::<&Colonist>().iter(world).all(|c| c.health > 99.0));
        assert!(world.query::<&Building>().iter(world).any(|b| b.hp < b.max_hp));
        assert!(world.query::<&Meteor>().iter(world).count() == 0 && world.query::<&ZoneMark>().iter(world).count() == 0);
        assert_eq!(world.resource::<ColonyState>().meteors.label(), None);
        assert!(chunks >= 2, "{chunks}");
    }

    #[test]
    fn fallen_chunks_and_the_marked_circle_survive_a_reload() {
        use crate::meteors::{spawn_chunk, Fallen, Meteors};
        use crate::world::{NodeKind, SharedMaterials};
        use bevy::ecs::system::RunSystemOnce;
        let dir = std::env::temp_dir().join(format!("solaris-meteors-test-{}", std::process::id()));
        let _ = std::fs::create_dir_all(&dir);
        let path = dir.join("partie.json");
        let mut app = headless_game();
        app.insert_resource(SaveFile::at(&path));
        go_to(&mut app, AppScreen::Playing);
        app.world_mut().resource_mut::<ColonyState>().meteors = Meteors::aimed(3.0, Vec2::new(60.0, 60.0));
        app.world_mut()
            .run_system_once(|mut c: Commands, shared: Res<SharedMaterials>| {
                spawn_chunk(&mut c, &shared, NodeKind::Crystal, Vec2::new(61.0, 58.0), 5.0, false);
                spawn_chunk(&mut c, &shared, NodeKind::Scrap, Vec2::new(63.0, 58.0), 8.0, true);
            })
            .unwrap();
        app.update();
        go_to(&mut app, AppScreen::Paused);
        drop(app);
        let mut app = headless_game();
        app.insert_resource(SaveFile::at(&path));
        app.world_mut()
            .run_system_once(|file: Res<SaveFile>, mut pending: ResMut<PendingLoad>, mut map: ResMut<MapCode>, mut session: ResMut<GameSession>| {
                pending.request(file.read().unwrap().unwrap(), &mut map, &mut session);
            })
            .unwrap();
        go_to(&mut app, AppScreen::Playing);
        app.update();
        let world = app.world_mut();
        let mut found: Vec<_> = world.query_filtered::<(&ResourceNode, &Transform), With<Fallen>>().iter(world).map(|(n, t)| (t.translation.x, n.kind, n.amount, n.marked)).collect();
        found.sort_by(|a, b| a.0.total_cmp(&b.0));
        assert_eq!(found, [(61.0, NodeKind::Crystal, 5.0, false), (63.0, NodeKind::Scrap, 8.0, true)]);
        assert_eq!(world.query::<&ZoneMark>().iter(world).count(), 1);
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// Entoure le camp d'une clôture carrée, avec un portail au sud.
    fn fence_in(app: &mut App) {
        use crate::buildings::BARRIER_HALF;
        use crate::state::BuildingType;
        let far = 12.0 * BARRIER_HALF;
        for k in 0..12 {
            let s = (k as f32 - 5.5) * 2.0 * BARRIER_HALF;
            for side in [-far, far] {
                let kind = if k == 6 && side > 0.0 { BuildingType::Gate } else { BuildingType::Fence };
                app.world_mut().spawn((Building::built(kind), Transform::from_xyz(s, 0.0, side)));
                let turned = Building { turn: std::f32::consts::FRAC_PI_2, ..Building::built(BuildingType::Fence) };
                app.world_mut().spawn((turned, Transform::from_xyz(side, 0.0, s)));
            }
        }
    }

    #[test]
    fn spearmen_fight_from_behind_the_fence() {
        use crate::fauna::{spawn_hostile, HostileKind};
        use crate::state::WeaponKind;
        use bevy::ecs::system::RunSystemOnce;
        let mut app = armed_camp(WeaponKind::Spear);
        fence_in(&mut app);
        app.update();
        app.world_mut().run_system_once(|mut c: Commands| { spawn_hostile(&mut c, HostileKind::Burrower, Vec3::new(-8.0, 0.0, 34.0)); }).unwrap();
        let mut guarded = false;
        for _ in 0..60 {
            run_hours(&mut app, 0.1);
            let world = app.world_mut();
            let danger = world.query::<&HostileCreature>().iter(world).any(|h| h.hp > 0.0);
            for (c, t) in world.query::<(&Colonist, &Transform)>().iter(world) {
                guarded |= c.status == "Garde la cloture";
                assert!(!danger || c.status != "Garde la cloture" || t.translation.xz().abs().max_element() < 19.9, "{} est sorti", c.name);
            }
        }
        let world = app.world_mut();
        assert!(guarded && !world.query::<&HostileCreature>().iter(world).any(|h| h.hp > 0.0));
        assert!(world.query::<&Colonist>().iter(world).all(|c| c.health > 99.0), "personne n'est touche");
    }

    #[test]
    fn a_fenced_crew_still_goes_out_to_work_through_the_gate() {
        let mut app = headless_game();
        go_to(&mut app, AppScreen::Playing);
        fence_in(&mut app);
        let far = 12.0 * crate::buildings::BARRIER_HALF;
        let (mut last, mut outings): (std::collections::HashMap<Entity, Vec2>, usize) = default();
        for _ in 0..1000 {
            run_hours(&mut app, 0.8 / crate::state::HOUR);
            let world = app.world_mut();
            for (e, t) in world.query_filtered::<(Entity, &Transform), With<Colonist>>().iter(world) {
                let (now, inside) = (t.translation.xz(), |p: Vec2| p.abs().max_element() < far);
                if let Some(before) = last.insert(e, now).filter(|b| inside(*b) != inside(now)) {
                    outings += 1;
                    let mid = (before + now) * 0.5;
                    assert!(mid.distance(Vec2::new(crate::buildings::BARRIER_HALF, far)) < 2.5, "passe a travers la cloture en {mid}");
                }
            }
        }
        assert!(outings >= 4, "{outings}");
        assert!(app.world().resource::<ColonyState>().harvested_count > 3);
    }

    /// La réserve ne bouge pas pendant la récolte : elle augmente quand la caisse arrive au dépôt.
    #[test]
    fn a_harvest_is_carried_to_the_depot_before_it_counts() {
        let mut app = headless_game();
        go_to(&mut app, AppScreen::Playing);
        let world = app.world_mut();
        let (rock, at) = world.query::<(Entity, &ResourceNode, &Transform)>().iter(world).filter(|(_, n, _)| n.kind == crate::world::NodeKind::Stone).map(|(e, _, t)| (e, t.translation)).min_by(|a, b| a.1.length().total_cmp(&b.1.length())).unwrap();
        let depot = world.query::<(&Building, &Transform)>().iter(world).find(|(b, _)| b.kind == crate::state::BuildingType::Depot).unwrap().1.translation;
        for mut c in world.query::<&mut Colonist>().iter_mut(world) {
            c.priorities = crate::skills::Priorities([crate::skills::Priority::Never; 9]);
        }
        let mut teo = crew_member(world, "Teo Marsh");
        teo.order = crate::colonists::ColonistOrder::Harvest(rock);
        teo.drafted = true;
        let start = world.resource::<ColonyState>().stone;
        let (mut carried, mut stored_at) = (false, None);
        for _ in 0..600 {
            run_hours(&mut app, 0.02);
            let world = app.world_mut();
            let stone = world.resource::<ColonyState>().stone;
            let (c, t) = world.query::<(&Colonist, &Transform)>().iter(world).find(|(c, _)| c.name == "Teo Marsh").unwrap();
            carried |= c.status == "Rapporte" && c.load.stone >= 18.0;
            if stone > start {
                stored_at = Some((t.translation, stone - start));
                break;
            }
        }
        let (place, gain) = stored_at.expect("rien n'est arrive au depot");
        assert!(carried && gain >= 18.0, "{carried} {gain}");
        assert!(place.distance(depot) < 4.0 && at.distance(depot) > 4.0, "{place} {depot} {at}");
        // L'ordre tient : il repart vers le même rocher
        assert_eq!(crew_member(app.world_mut(), "Teo Marsh").order, crate::colonists::ColonistOrder::Harvest(rock));
    }

    #[test]
    fn only_one_colonist_works_at_a_desk() {
        use crate::research::{Tech, Topic};
        use crate::skills::{Job, Priority};
        use crate::state::BuildingType;
        let mut app = headless_game();
        go_to(&mut app, AppScreen::Playing);
        let world = app.world_mut();
        world.spawn((Building::built(BuildingType::Lab), Transform::from_xyz(-8.0, 0.0, -8.0)));
        for mut c in world.query::<&mut Colonist>().iter_mut(world) {
            c.priorities.0[Job::Study as usize] = Priority::High;
        }
        assert!(world.resource_mut::<ColonyState>().research.choose(Topic::Tech(Tech::Construction), &mut 0.0));
        let mut studied = false;
        for _ in 0..20 {
            run_hours(&mut app, 0.25);
            let world = app.world_mut();
            let busy = world.query::<&Colonist>().iter(world).filter(|c| c.status == "Etudie").count();
            assert!(busy <= 1, "{busy} colons au meme bureau");
            studied |= busy == 1;
        }
        assert!(studied);
    }

    #[test]
    fn a_crew_studies_its_way_to_the_turret() {
        use crate::research::{Tech, Topic};
        use crate::state::BuildingType;
        let mut app = headless_game();
        go_to(&mut app, AppScreen::Playing);
        let world = app.world_mut();
        for mut n in world.query::<&mut AlienNest>().iter_mut(world) {
            n.alive = false;
        }
        world.spawn((Building::built(BuildingType::Lab), Transform::from_xyz(-8.0, 0.0, -8.0)));
        let mut state = world.resource_mut::<ColonyState>();
        assert!(!state.research.allows(BuildingType::Turret));
        let mut free = 0.0;
        state.research.cpu_found = true;
        for t in [Tech::Weaponsmithing, Tech::MetalRefining, Tech::ElectricGrid, Tech::Turrets] {
            assert!(state.research.choose(Topic::Tech(t), &mut free));
        }
        let mut days = 0;
        while !app.world().resource::<ColonyState>().research.allows(BuildingType::Turret) {
            days += 1;
            assert!(days < 15, "les tourelles ne viennent jamais");
            // On ne juge ici que la recherche, pas les vivres
            let mut s = app.world_mut().resource_mut::<ColonyState>();
            (s.food, s.water) = (60.0, 60.0);
            run_hours(&mut app, 24.0);
            println!("MES jour {days} file {:?}", app.world().resource::<ColonyState>().research.topic());
        }
        assert!(days >= 2, "trop rapide : {days} jours");
    }

    #[test]
    fn a_save_from_before_the_new_models_still_opens() {
        use crate::buildings::{BuildStatus, BuildingPart};
        use crate::state::BuildingType;
        use bevy::ecs::system::RunSystemOnce;
        let dir = std::env::temp_dir().join(format!("solaris-old-save-test-{}", std::process::id()));
        let path = dir.join("partie.json");
        let mut app = headless_game();
        app.insert_resource(SaveFile::at(&path));
        go_to(&mut app, AppScreen::Playing);
        let world = app.world_mut();
        let shelter = world.query::<(Entity, &Building)>().iter(world).find(|(_, b)| b.kind == BuildingType::Shelter).unwrap().0;
        world.send_event(DamageBuildingEvent { target: shelter, amount: 9999.0, from: Vec3::ZERO });
        run_hours(&mut app, 0.5);
        go_to(&mut app, AppScreen::Paused);
        drop(app);
        let mut old: serde_json::Value = serde_json::from_slice(&std::fs::read(&path).unwrap()).unwrap();
        for b in old["buildings"].as_array_mut().unwrap() {
            b["parts"].as_array_mut().unwrap().truncate(3);
        }
        old.as_object_mut().unwrap().remove("fallen").unwrap();
        // Et d'avant le Réveil
        for key in ["life", "life_stage", "attack", "heat_wave", "meteors", "orders", "regrow_timer", "tech_tree", "goods", "wrecks"] {
            assert!(old["state"].as_object_mut().unwrap().remove(key).is_some());
        }
        std::fs::write(&path, old.to_string()).unwrap();

        let mut app = headless_game();
        app.insert_resource(SaveFile::at(&path));
        app.world_mut()
            .run_system_once(|file: Res<SaveFile>, mut pending: ResMut<PendingLoad>, mut map: ResMut<MapCode>, mut session: ResMut<GameSession>| {
                pending.request(file.read().unwrap().unwrap(), &mut map, &mut session);
            })
            .unwrap();
        go_to(&mut app, AppScreen::Playing);
        let world = app.world_mut();
        let ruined: Vec<Entity> = world.query::<(Entity, &Building)>().iter(world).filter(|(_, b)| b.status == BuildStatus::Ruined).map(|(e, _)| e).collect();
        assert_eq!(ruined.len(), 1);
        // Tout ce qui était constructible le reste
        assert!(world.resource::<ColonyState>().research.allows(BuildingType::Turret));
        let mut parts = world.query::<&BuildingPart>();
        assert!(parts.iter(world).count() > 60);
        for p in parts.iter(world) {
            assert_eq!(p.attached, p.core || !ruined.contains(&p.parent_building));
        }
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn a_game_closed_and_reopened_is_exactly_the_same() {
        use crate::buildings::spawn_building;
        use crate::state::{BuildingType, DILEMMAS};
        use crate::world::SharedMaterials;
        use bevy::ecs::system::RunSystemOnce;
        let dir = std::env::temp_dir().join(format!("solaris-session-test-{}", std::process::id()));
        let path = dir.join("partie.json");

        // Une partie bien entamée : voyage, mort, chantier, champ, ruine, assaut, événement en attente
        let mut app = headless_game();
        app.insert_resource(SaveFile::at(&path));
        app.world_mut().resource_mut::<MapCode>().draft = "KARUMI".into();
        app.world_mut().resource_mut::<GameSession>().reset_requested = true;
        go_to(&mut app, AppScreen::Playing);
        app.world_mut()
            .run_system_once(|mut commands: Commands, shared: Res<SharedMaterials>| {
                for (kind, x, built) in [(BuildingType::Room, -9.0, true), (BuildingType::Field, -14.0, true), (BuildingType::Lab, 12.0, true), (BuildingType::Turret, 16.0, false)] {
                    spawn_building(&mut commands, &shared, kind, x, 9.0, built);
                }
            })
            .unwrap();
        run_hours(&mut app, 20.0);
        send(&mut app, Destination::Ruins, &["Teo Marsh"]);
        let world = app.world_mut();
        crew_member(world, "Iris Kalo").health = 0.0;
        let solar = world.query::<(Entity, &Building)>().iter(world).find(|(_, b)| b.kind == BuildingType::Solar).unwrap().0;
        world.send_event(DamageBuildingEvent { target: solar, amount: 500.0, from: Vec3::ZERO });
        world.send_event(TriggerRaidEvent { size: 3, label: "TEST".into() });
        run_hours(&mut app, 0.5);
        app.world_mut().resource_mut::<ActiveDilemma>().current = Some(DILEMMAS[1].clone());
        go_to(&mut app, AppScreen::Paused);
        let before = saved_json(&path);
        assert_eq!(before["crew"].as_array().unwrap().len(), 4);
        assert!(!before["hostiles"].as_array().unwrap().is_empty());
        assert!(before["buildings"].as_array().unwrap().iter().any(|b| b["building"]["status"] == "Ruined"));
        assert!(before["crew"].as_array().unwrap().iter().any(|c| !c["room"].is_null()));
        drop(app);

        // Le jeu est relancé, sur une autre carte ; le temps est figé pour comparer
        let mut app = headless_game();
        app.insert_resource(SaveFile::at(&path));
        app.insert_resource(bevy::time::TimeUpdateStrategy::ManualDuration(std::time::Duration::ZERO));
        app.world_mut()
            .run_system_once(|file: Res<SaveFile>, mut pending: ResMut<PendingLoad>, mut map: ResMut<MapCode>, mut session: ResMut<GameSession>| {
                let save = file.read().expect("sauvegarde absente").expect("sauvegarde illisible");
                assert!(save.summary().contains("KARUMI - 3 colon"), "{}", save.summary());
                pending.request(save, &mut map, &mut session);
            })
            .unwrap();
        go_to(&mut app, AppScreen::Playing);
        let world = app.world_mut();
        assert_eq!(crew_member(world, "Teo Marsh").role, "Eclaireur");
        assert_eq!(world.resource::<ActiveDilemma>().current.as_ref().map(|d| d.id), Some(2));
        go_to(&mut app, AppScreen::Paused);
        let after = saved_json(&path);
        for (key, value) in before.as_object().unwrap() {
            assert_eq!(value, &after[key], "{key} a change");
        }

        // Et elle continue : Teo revient de son voyage, un seul deuil est compté
        go_to(&mut app, AppScreen::Playing);
        app.world_mut().resource_mut::<ColonyState>().paused = false;
        run_hours(&mut app, 20.0);
        let world = app.world_mut();
        assert!(crew_member(world, "Teo Marsh").is_present());
        assert!(world.resource::<ColonyState>().science > 0.0);

        // Une partie perdue ne peut pas être reprise
        for mut c in world.query::<&mut Colonist>().iter_mut(world) {
            c.health = 0.0;
        }
        for _ in 0..3 {
            app.update();
        }
        assert_eq!(screen(&app), AppScreen::Ended);
        assert!(!path.exists());
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn a_comfortable_camp_makes_a_happier_crew() {
        use crate::state::BuildingType::{Leisure, Room, Table};
        let mut app = before_the_heat(500.0);
        app.world_mut().resource_mut::<ColonyState>().meteors = crate::meteors::Meteors::aimed(500.0, Vec2::ZERO);
        for (kind, x, z) in [(Room, -9.0, 8.0), (Room, -5.0, 8.0), (Room, -1.0, 8.0), (Room, 3.0, 8.0), (Table, 7.0, 7.0), (Leisure, 8.0, -2.0)] {
            app.world_mut().spawn((Building::built(kind), Transform::from_xyz(x, 0.0, z)));
        }
        run_hours(&mut app, 72.0);
        // Toute la dernière journée : un seul repas pris debout ne doit pas fausser le constat
        let mut enjoyed = std::collections::HashSet::new();
        for _ in 0..24 {
            run_hours(&mut app, 1.0);
            let world = app.world_mut();
            for c in world.query::<&Colonist>().iter(world) {
                enjoyed.extend(c.causes().iter().map(|(l, _)| (c.name, *l)));
            }
        }
        let world = app.world_mut();
        let mut rooms: Vec<_> = world.query::<&Colonist>().iter(world).filter_map(|c| c.room).collect();
        rooms.sort();
        rooms.dedup();
        assert_eq!(rooms.len(), 4, "une chambre chacun");
        for c in world.query::<&Colonist>().iter(world) {
            println!("CONFORT J+4 {} moral {:.0} {:?}", c.name, c.morale, c.causes());
            assert!(c.morale > 60.0);
            assert!(["Sa propre chambre", "Repas a table", "S'est bien amuse"].iter().all(|l| enjoyed.contains(&(c.name, *l))), "{} {enjoyed:?}", c.name);
        }
    }

    #[test]
    fn everyone_has_their_own_bed_when_there_are_enough() {
        use crate::state::BuildingType::Shelter;
        let mut app = headless_game();
        go_to(&mut app, AppScreen::Playing);
        let beds = |app: &mut App| -> Vec<(&'static str, Option<(Entity, usize)>)> {
            let world = app.world_mut();
            world.query::<&Colonist>().iter(world).map(|c| (c.name, c.bed)).collect()
        };
        run_hours(&mut app, 0.1);
        let first = beds(&mut app);
        assert_eq!(first.iter().filter(|(_, b)| b.is_some()).count(), 2, "un abri a deux lits");

        app.world_mut().spawn((Building::built(Shelter), Transform::from_xyz(-10.0, 0.0, 9.0)));
        run_hours(&mut app, 30.0);
        let then = beds(&mut app);
        let mut all: Vec<_> = then.iter().filter_map(|(_, b)| *b).collect();
        all.sort();
        all.dedup();
        assert_eq!(all.len(), 4, "un lit chacun");
        for (name, bed) in first.iter().filter(|(_, b)| b.is_some()) {
            assert!(then.contains(&(*name, *bed)), "{name} a change de lit");
        }
    }

    #[test]
    fn a_desperate_colonist_breaks_things_then_recovers() {
        let mut app = headless_game();
        go_to(&mut app, AppScreen::Playing);
        let world = app.world_mut();
        crew_member(world, "Teo Marsh").morale = 0.0;
        crew_member(world, "Teo Marsh").mood.remember(crate::mood::Cause::Grief);
        crew_member(world, "Teo Marsh").body.catch(Ailment::Wound);
        world.resource_mut::<ColonyState>().meds = 0;
        run_hours(&mut app, 4.6);
        let world = app.world_mut();
        assert_eq!(crew_member(world, "Teo Marsh").status, "Casse tout");
        run_hours(&mut app, 1.4);
        let world = app.world_mut();
        assert!(world.query::<&Building>().iter(world).any(|b| b.hp < b.max_hp));
        run_hours(&mut app, 3.0);
        let teo = crew_member(app.world_mut(), "Teo Marsh");
        assert!(teo.mood.crisis().is_none() && teo.morale > 30.0);
    }

    /// Sans aucun choix du joueur, aucune carte ne doit provoquer d'assaut les premiers jours.
    #[test]
    fn an_untouched_colony_is_safe_for_three_days_on_every_map() {
        for code in ["KARUMI", "ZODENA", "TIKOVA", "NELUSO", "RAZIKO", "MOLETU"] {
            let mut app = headless_game();
            app.world_mut().resource_mut::<MapCode>().draft = code.into();
            app.world_mut().resource_mut::<GameSession>().reset_requested = true;
            go_to(&mut app, AppScreen::Playing);
            let mut peak: f32 = 0.0;
            for _ in 0..12 {
                run_hours(&mut app, 6.0);
                peak = peak.max(app.world().resource::<ColonyState>().resonance);
            }
            let world = app.world_mut();
            let morale: Vec<i32> = world.query::<&Colonist>().iter(world).map(|c| c.morale as i32).collect();
            let st = world.resource::<ColonyState>();
            println!("CARTE {code} resonance max {peak:.0} moral{morale:?} eau{:.0} rations{:.0}", st.water, st.food);
            assert!(peak < 70.0, "{code}");
            assert!(morale.iter().all(|m| *m > 50), "{code} {morale:?}");
        }
    }

    /// Mesure d'équilibrage : une base de départ laissée seule doit tenir au moins un jour entier.
    #[test]
    fn starting_colony_survives_the_first_day() {
        let mut app = headless_game();
        go_to(&mut app, AppScreen::Playing);
        for day in 1..=5 {
            run_hours(&mut app, 24.0);
            let world = app.world_mut();
            let hp: Vec<i32> = world.query::<&Colonist>().iter(world).map(|c| c.health as i32).collect();
            let morale: Vec<i32> = world.query::<&Colonist>().iter(world).map(|c| c.morale as i32).collect();
            let st = world.resource::<ColonyState>();
            println!(
                "BILAN J+{day} hp{hp:?} moral{morale:?} eau{:.0} rations{:.0} repas{} ferr{:.0} roche{:.0} cristal{:.0} reson{:.0}",
                st.water, st.food, st.pantry.total(), st.scrap, st.stone, st.crystal, st.resonance
            );
            if day == 1 {
                assert!(hp.iter().all(|h| *h > 0));
            }
        }
    }
}
