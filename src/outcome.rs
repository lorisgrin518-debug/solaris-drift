use bevy::prelude::*;
use bevy::ui::FocusPolicy;

use crate::colonists::Colonist;
use crate::map::MapCode;
use crate::session::GameSession;
use crate::state::{AppScreen, ColonyState};

/// Fin de partie : défaite si tout l'équipage meurt, victoire si la colonie tient jusqu'aux secours.
pub struct OutcomePlugin;

impl Plugin for OutcomePlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Outcome>()
            .add_systems(Update, check_outcome.run_if(in_state(AppScreen::Playing)))
            .add_systems(OnEnter(AppScreen::Ended), spawn_end_screen)
            .add_systems(OnExit(AppScreen::Ended), despawn_end_screen)
            .add_systems(Update, handle_end_buttons.run_if(in_state(AppScreen::Ended)));
    }
}

#[derive(Resource, Default, Clone, Copy, PartialEq, Eq, Debug)]
pub enum Outcome {
    #[default]
    Defeat,
    Victory,
}

#[derive(Component)]
struct EndScreenRoot;

#[derive(Component)]
enum EndAction {
    KeepPlaying,
    MainMenu,
}

fn check_outcome(
    time: Res<Time>,
    mut state: ResMut<ColonyState>,
    mut session: ResMut<GameSession>,
    mut outcome: ResMut<Outcome>,
    mut next: ResMut<NextState<AppScreen>>,
    colonists: Query<&Colonist>,
) {
    if !colonists.is_empty() && colonists.iter().all(|c| !c.is_alive()) {
        *outcome = Outcome::Defeat;
        session.started = false; // une partie perdue ne peut pas être continuée
        next.set(AppScreen::Ended);
        return;
    }
    if state.paused || state.won || state.monoliths_active < 3 {
        return;
    }
    state.relay_hours -= time.delta_secs() * state.speed / crate::state::HOUR;
    if state.relay_hours <= 0.0 {
        state.relay_hours = 0.0;
        state.won = true;
        *outcome = Outcome::Victory;
        next.set(AppScreen::Ended);
    }
}

fn spawn_end_screen(
    mut commands: Commands,
    outcome: Res<Outcome>,
    state: Res<ColonyState>,
    map: Res<MapCode>,
    colonists: Query<&Colonist>,
) {
    let victory = *outcome == Outcome::Victory;
    let alive = colonists.iter().filter(|c| c.is_alive()).count();
    let kills: u32 = state.kills.values().sum();
    let (title, color, text) = if victory {
        (
            "SECOURS ARRIVES",
            Color::srgb(0.32, 0.92, 0.90),
            "Le relais orbital a guide les secours jusqu'a Khepri-IV. Votre equipage est sauve !",
        )
    } else {
        (
            "COLONIE PERDUE",
            Color::srgb(0.95, 0.32, 0.22),
            "Plus aucun survivant. Le desert de Khepri-IV reprend ses droits.",
        )
    };
    let stats = format!(
        "Jour atteint : {}\nSurvivants : {} / {}\nBatiments construits : {}\nRecoltes : {}\nCreatures eliminees : {}\nMonolithes actives : {} / 3\nCode de la carte : {}",
        state.day, alive, colonists.iter().count(), state.built_count, state.harvested_count, kills, state.monoliths_active, map.current
    );

    commands
        .spawn((
            EndScreenRoot,
            Interaction::default(),
            FocusPolicy::Block,
            Node {
                position_type: PositionType::Absolute,
                width: Val::Percent(100.0),
                height: Val::Percent(100.0),
                justify_content: JustifyContent::Center,
                align_items: AlignItems::Center,
                ..default()
            },
            BackgroundColor(Color::srgba(0.03, 0.02, 0.01, 0.72)),
            GlobalZIndex(30),
        ))
        .with_children(|root| {
            root.spawn((
                Node {
                    width: Val::Px(500.0),
                    padding: UiRect::all(Val::Px(28.0)),
                    flex_direction: FlexDirection::Column,
                    align_items: AlignItems::Center,
                    row_gap: Val::Px(14.0),
                    border: UiRect::all(Val::Px(2.0)),
                    ..default()
                },
                BackgroundColor(Color::srgba(0.08, 0.05, 0.04, 0.95)),
                BorderColor(color),
                BorderRadius::all(Val::Px(12.0)),
            ))
            .with_children(|card| {
                for (txt, size, col) in [
                    (title.to_string(), 36.0, color),
                    (text.to_string(), 14.0, Color::srgb(0.97, 0.91, 0.82)),
                    (stats, 14.0, Color::srgb(0.98, 0.78, 0.38)),
                ] {
                    card.spawn((
                        Text::new(txt),
                        TextFont { font_size: size, ..default() },
                        TextColor(col),
                    ));
                }
                let mut buttons = Vec::new();
                if victory {
                    buttons.push(("CONTINUER A JOUER", EndAction::KeepPlaying));
                }
                buttons.push(("MENU PRINCIPAL", EndAction::MainMenu));
                for (label, action) in buttons {
                    card.spawn((
                        Button,
                        action,
                        Node {
                            width: Val::Px(260.0),
                            height: Val::Px(44.0),
                            justify_content: JustifyContent::Center,
                            align_items: AlignItems::Center,
                            ..default()
                        },
                        BackgroundColor(BTN),
                        BorderRadius::all(Val::Px(8.0)),
                    ))
                    .with_children(|b| {
                        b.spawn((
                            Text::new(label),
                            TextFont { font_size: 16.0, ..default() },
                            TextColor(Color::WHITE),
                        ));
                    });
                }
            });
        });
}

const BTN: Color = Color::srgb(0.84, 0.46, 0.14);
const BTN_HOVER: Color = Color::srgb(0.95, 0.58, 0.22);

fn despawn_end_screen(mut commands: Commands, q: Query<Entity, With<EndScreenRoot>>) {
    for e in &q {
        commands.entity(e).despawn_recursive();
    }
}

fn handle_end_buttons(
    mut next: ResMut<NextState<AppScreen>>,
    mut btns: Query<(&Interaction, &EndAction, &mut BackgroundColor), Changed<Interaction>>,
) {
    for (inter, action, mut bg) in &mut btns {
        match *inter {
            Interaction::Pressed => next.set(match action {
                EndAction::KeepPlaying => AppScreen::Playing,
                EndAction::MainMenu => AppScreen::MainMenu,
            }),
            Interaction::Hovered => *bg = BackgroundColor(BTN_HOVER),
            Interaction::None => *bg = BackgroundColor(BTN),
        }
    }
}
