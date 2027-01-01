use bevy::app::AppExit;
use bevy::input::keyboard::{Key, KeyboardInput};
use bevy::prelude::*;
use bevy::ui::FocusPolicy;

use crate::camera::RtsCamera;
use crate::map::MapCode;
use crate::save::{PendingLoad, SaveFile};
use crate::session::GameSession;
use crate::state::AppScreen;

pub struct UiPlugin;

impl Plugin for UiPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(OnEnter(AppScreen::MainMenu), spawn_main_menu)
            .add_systems(OnExit(AppScreen::MainMenu), despawn_main_menu)
            .add_systems(OnEnter(AppScreen::Paused), spawn_pause_menu)
            .add_systems(OnExit(AppScreen::Paused), despawn_pause_menu)
            .add_systems(Update, (handle_menu_buttons, type_map_code).chain().run_if(in_state(AppScreen::MainMenu)))
            .add_systems(Update, handle_pause_buttons.run_if(in_state(AppScreen::Paused)));
    }
}

// --- Marqueurs UI ---
#[derive(Component)]
struct MainMenuRoot;
#[derive(Component)]
struct PauseMenuRoot;

#[derive(Component)]
enum MenuAction {
    Play,
    /// Second clic : la partie sauvegardée sera remplacée.
    ConfirmPlay,
    Resume,
    MainMenu,
    OtherMap,
    Quit,
}

#[derive(Component)]
struct MapCodeText;
#[derive(Component)]
struct PlayLabel;

// --- Palette ---
const BG_PANEL: Color = Color::srgba(0.08, 0.05, 0.04, 0.88);
pub const BG_BTN: Color = Color::srgb(0.22, 0.13, 0.09);
pub const BG_BTN_HOVER: Color = Color::srgb(0.36, 0.22, 0.14);
pub const BG_ACCENT: Color = Color::srgb(0.84, 0.46, 0.14);
const BG_ACCENT_HOVER: Color = Color::srgb(0.95, 0.58, 0.22);
pub const BORDER_AMBER: Color = Color::srgba(0.86, 0.54, 0.22, 0.65);
pub const TEXT_MAIN: Color = Color::srgb(0.97, 0.91, 0.82);
pub const TEXT_MUTED: Color = Color::srgb(0.78, 0.70, 0.60);
pub const TEXT_GOLD: Color = Color::srgb(0.98, 0.78, 0.38);

// ==================== MENU PRINCIPAL ====================

fn spawn_main_menu(
    mut commands: Commands,
    session: Res<GameSession>,
    file: Res<SaveFile>,
    mut map: ResMut<MapCode>,
    mut first: Local<Option<()>>,
) {
    // Ce que propose « Continuer » : la partie en mémoire, sinon la sauvegarde
    let (can_continue, detail) = match file.read() {
        Some(Ok(save)) => (true, Some(save.summary())),
        Some(Err(e)) if !session.started => {
            file.set_aside();
            (false, Some(format!("La sauvegarde n'a pas pu etre lue ({e}). Elle a ete mise de cote.")))
        }
        _ => (session.started, None),
    };
    // Au lancement, la carte proposée est celle du décor ; ensuite, on en propose une nouvelle
    let hint = if first.replace(()).is_none() {
        "Tapez un code : le meme code redonne la meme carte.".to_string()
    } else {
        map.reroll();
        format!("Tapez un code. Derniere carte jouee : {}", map.current)
    };
    commands
        .spawn((
            MainMenuRoot,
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
            BackgroundColor(Color::srgba(0.04, 0.02, 0.01, 0.48)),
            GlobalZIndex(20),
        ))
        .with_children(|root| {
            root.spawn((
                Node {
                    width: Val::Px(560.0),
                    padding: UiRect::all(Val::Px(32.0)),
                    flex_direction: FlexDirection::Column,
                    align_items: AlignItems::Center,
                    row_gap: Val::Px(14.0),
                    border: UiRect::all(Val::Px(2.0)),
                    ..default()
                },
                BackgroundColor(Color::srgba(0.08, 0.05, 0.04, 0.92)),
                BorderColor(BORDER_AMBER),
                BorderRadius::all(Val::Px(14.0)),
            ))
            .with_children(|card| {
                card.spawn((
                    Text::new("EXPEDITION KHEPRI-IV"),
                    TextFont { font_size: 13.0, ..default() },
                    TextColor(Color::srgb(0.32, 0.92, 0.90)),
                ));
                card.spawn((
                    Text::new("SOLARIS DRIFT"),
                    TextFont { font_size: 46.0, ..default() },
                    TextColor(TEXT_GOLD),
                ));
                card.spawn((
                    Text::new("Survie & Colonie 3D - Batiments dynamiques, Faune & Attaques"),
                    TextFont { font_size: 14.5, ..default() },
                    TextColor(TEXT_MUTED),
                ));
                card.spawn((
                    Node {
                        width: Val::Percent(100.0),
                        padding: UiRect::all(Val::Px(14.0)),
                        margin: UiRect::vertical(Val::Px(6.0)),
                        ..default()
                    },
                    BackgroundColor(Color::srgba(0.14, 0.09, 0.06, 0.85)),
                    BorderRadius::all(Val::Px(8.0)),
                ))
                .with_children(|box_n| {
                    box_n.spawn((
                        Text::new(
                            "- Gerez vos 4 survivants apres le crash sur un desert hostile.\n\
                             - Clic gauche sur un colon (ou sur son portrait en haut) pour le selectionner.\n\
                             - Clic gauche sur un batiment, un animal ou une plante : un menu montre ce qu'on peut y faire.\n\
                             - Clic droit pour deplacer, recolter, attaquer un nid ou activer un monolithe.\n\
                             - Touche R : prendre le controle du colon choisi, ou lui rendre son autonomie.\n\
                             - Camera : glisser avec le clic gauche, ou souris au bord de l'ecran.\n\
                             - Construisez votre camp en bas de l'ecran et activez les 3 Monolithes anciens.",
                        ),
                        TextFont { font_size: 13.0, ..default() },
                        TextColor(TEXT_MAIN),
                    ));
                });

                // Bouton CONTINUER (seulement si une partie est en cours)
                if can_continue {
                    card.spawn((
                        Button,
                        MenuAction::Resume,
                        Node {
                            width: Val::Px(280.0),
                            height: Val::Px(48.0),
                            justify_content: JustifyContent::Center,
                            align_items: AlignItems::Center,
                            border: UiRect::all(Val::Px(1.0)),
                            ..default()
                        },
                        BackgroundColor(BG_BTN),
                        BorderColor(BORDER_AMBER),
                        BorderRadius::all(Val::Px(8.0)),
                    ))
                    .with_children(|b| {
                        b.spawn((
                            Text::new("CONTINUER LA PARTIE"),
                            TextFont { font_size: 18.0, ..default() },
                            TextColor(TEXT_MAIN),
                        ));
                    });
                }

                if let Some(detail) = detail {
                    card.spawn((Text::new(detail), TextFont { font_size: 12.5, ..default() }, TextColor(TEXT_MUTED)));
                }

                // Code de la prochaine carte
                card.spawn(Node { align_items: AlignItems::Center, column_gap: Val::Px(10.0), ..default() }).with_children(|row| {
                    row.spawn((Text::new("Carte"), TextFont { font_size: 14.0, ..default() }, TextColor(TEXT_MUTED)));
                    row.spawn((
                        Node {
                            width: Val::Px(170.0),
                            height: Val::Px(36.0),
                            justify_content: JustifyContent::Center,
                            align_items: AlignItems::Center,
                            border: UiRect::all(Val::Px(1.0)),
                            ..default()
                        },
                        BackgroundColor(Color::srgb(0.05, 0.03, 0.02)),
                        BorderColor(BORDER_AMBER),
                        BorderRadius::all(Val::Px(6.0)),
                    ))
                    .with_children(|b| {
                        b.spawn((MapCodeText, Text::default(), TextFont { font_size: 18.0, ..default() }, TextColor(TEXT_GOLD)));
                    });
                    row.spawn((
                        Button,
                        MenuAction::OtherMap,
                        Node {
                            height: Val::Px(36.0),
                            padding: UiRect::horizontal(Val::Px(12.0)),
                            justify_content: JustifyContent::Center,
                            align_items: AlignItems::Center,
                            ..default()
                        },
                        BackgroundColor(BG_BTN),
                        BorderRadius::all(Val::Px(6.0)),
                    ))
                    .with_children(|b| {
                        b.spawn((Text::new("Au hasard"), TextFont { font_size: 13.0, ..default() }, TextColor(TEXT_MAIN)));
                    });
                });
                card.spawn((Text::new(hint), TextFont { font_size: 11.5, ..default() }, TextColor(TEXT_MUTED)));

                // Bouton NOUVELLE PARTIE
                card.spawn((
                    Button,
                    MenuAction::Play,
                    Node {
                        width: Val::Px(280.0),
                        height: Val::Px(48.0),
                        justify_content: JustifyContent::Center,
                        align_items: AlignItems::Center,
                        ..default()
                    },
                    BackgroundColor(BG_ACCENT),
                    BorderRadius::all(Val::Px(8.0)),
                ))
                .with_children(|b| {
                    b.spawn((
                        PlayLabel,
                        Text::new("NOUVELLE PARTIE"),
                        TextFont { font_size: 18.0, ..default() },
                        TextColor(Color::WHITE),
                    ));
                });

                // Bouton QUITTER
                card.spawn((
                    Button,
                    MenuAction::Quit,
                    Node {
                        width: Val::Px(280.0),
                        height: Val::Px(40.0),
                        justify_content: JustifyContent::Center,
                        align_items: AlignItems::Center,
                        border: UiRect::all(Val::Px(1.0)),
                        ..default()
                    },
                    BackgroundColor(BG_BTN),
                    BorderColor(BORDER_AMBER),
                    BorderRadius::all(Val::Px(8.0)),
                ))
                .with_children(|b| {
                    b.spawn((
                        Text::new("QUITTER"),
                        TextFont { font_size: 15.0, ..default() },
                        TextColor(TEXT_MAIN),
                    ));
                });
            });
        });
}

fn despawn_main_menu(mut commands: Commands, q: Query<Entity, With<MainMenuRoot>>) {
    for e in &q {
        commands.entity(e).despawn_recursive();
    }
}

/// Le code se tape directement au clavier ; le trait bas montre où l'on écrit.
fn type_map_code(mut keys: EventReader<KeyboardInput>, mut map: ResMut<MapCode>, mut texts: Query<&mut Text, With<MapCodeText>>) {
    for ev in keys.read().filter(|ev| ev.state.is_pressed()) {
        match &ev.logical_key {
            Key::Character(typed) => map.type_text(typed),
            Key::Backspace => {
                map.draft.pop();
            }
            _ => {}
        }
    }
    for mut text in &mut texts {
        let wanted = format!("{}_", map.draft);
        if text.0 != wanted {
            text.0 = wanted;
        }
    }
}

fn handle_menu_buttons(
    mut next_state: ResMut<NextState<AppScreen>>,
    mut exit: EventWriter<AppExit>,
    mut session: ResMut<GameSession>,
    mut map: ResMut<MapCode>,
    file: Res<SaveFile>,
    mut pending: ResMut<PendingLoad>,
    mut cam_q: Query<&mut RtsCamera>,
    mut labels: Query<&mut Text, With<PlayLabel>>,
    mut btns: Query<(&Interaction, &mut MenuAction, &mut BackgroundColor), Changed<Interaction>>,
) {
    for (inter, mut action, mut bg) in &mut btns {
        let is_primary = matches!(*action, MenuAction::Play | MenuAction::ConfirmPlay);
        match *inter {
            Interaction::Pressed => match *action {
                MenuAction::Play if session.started || file.read().is_some() => {
                    *action = MenuAction::ConfirmPlay;
                    for mut label in &mut labels {
                        label.0 = "EFFACER L'ANCIENNE ?".into();
                    }
                }
                MenuAction::Play | MenuAction::ConfirmPlay => {
                    if let Ok(mut cam) = cam_q.get_single_mut() {
                        cam.target = Vec3::ZERO;
                        cam.dist = 36.0;
                        cam.pitch = 0.68;
                    }
                    session.reset_requested = true;
                    next_state.set(AppScreen::Playing);
                }
                MenuAction::Resume => {
                    if !session.started {
                        let Some(Ok(save)) = file.read() else { continue };
                        pending.request(save, &mut map, &mut session);
                    }
                    next_state.set(AppScreen::Playing);
                }
                MenuAction::OtherMap => map.reroll(),
                MenuAction::Quit => {
                    exit.send(AppExit::Success);
                }
                _ => {}
            },
            Interaction::Hovered => {
                *bg = BackgroundColor(if is_primary { BG_ACCENT_HOVER } else { BG_BTN_HOVER });
            }
            Interaction::None => {
                *bg = BackgroundColor(if is_primary { BG_ACCENT } else { BG_BTN });
            }
        }
    }
}

// ==================== MENU PAUSE ====================

fn spawn_pause_menu(mut commands: Commands, map: Res<MapCode>, file: Res<SaveFile>) {
    let saved = match &file.error {
        None => "Partie sauvegardee".to_string(),
        Some(e) => format!("Sauvegarde impossible : {e}"),
    };
    commands
        .spawn((
            PauseMenuRoot,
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
            BackgroundColor(Color::srgba(0.03, 0.02, 0.01, 0.62)),
            GlobalZIndex(25),
        ))
        .with_children(|root| {
            root.spawn((
                Node {
                    width: Val::Px(360.0),
                    padding: UiRect::all(Val::Px(26.0)),
                    flex_direction: FlexDirection::Column,
                    align_items: AlignItems::Center,
                    row_gap: Val::Px(12.0),
                    border: UiRect::all(Val::Px(2.0)),
                    ..default()
                },
                BackgroundColor(BG_PANEL),
                BorderColor(BORDER_AMBER),
                BorderRadius::all(Val::Px(12.0)),
            ))
            .with_children(|card| {
                card.spawn((
                    Text::new("PAUSE"),
                    TextFont { font_size: 32.0, ..default() },
                    TextColor(TEXT_GOLD),
                ));
                card.spawn((
                    Text::new(format!("Code de la carte : {}", map.current)),
                    TextFont { font_size: 14.0, ..default() },
                    TextColor(TEXT_MUTED),
                ));
                card.spawn((Text::new(saved), TextFont { font_size: 12.5, ..default() }, TextColor(TEXT_MUTED)));
                for (label, act, primary) in [
                    ("REPRENDRE", MenuAction::Resume, true),
                    ("MENU PRINCIPAL", MenuAction::MainMenu, false),
                    ("QUITTER", MenuAction::Quit, false),
                ] {
                    card.spawn((
                        Button,
                        act,
                        Node {
                            width: Val::Px(240.0),
                            height: Val::Px(42.0),
                            justify_content: JustifyContent::Center,
                            align_items: AlignItems::Center,
                            border: UiRect::all(Val::Px(1.0)),
                            ..default()
                        },
                        BackgroundColor(if primary { BG_ACCENT } else { BG_BTN }),
                        BorderColor(BORDER_AMBER),
                        BorderRadius::all(Val::Px(8.0)),
                    ))
                    .with_children(|b| {
                        b.spawn((
                            Text::new(label),
                            TextFont { font_size: 15.0, ..default() },
                            TextColor(Color::WHITE),
                        ));
                    });
                }
            });
        });
}

fn despawn_pause_menu(mut commands: Commands, q: Query<Entity, With<PauseMenuRoot>>) {
    for e in &q {
        commands.entity(e).despawn_recursive();
    }
}

fn handle_pause_buttons(
    mut next_state: ResMut<NextState<AppScreen>>,
    mut exit: EventWriter<AppExit>,
    mut btns: Query<(&Interaction, &MenuAction, &mut BackgroundColor), Changed<Interaction>>,
) {
    for (inter, action, mut bg) in &mut btns {
        let is_primary = matches!(action, MenuAction::Resume);
        match *inter {
            Interaction::Pressed => match action {
                MenuAction::Resume => next_state.set(AppScreen::Playing),
                MenuAction::MainMenu => next_state.set(AppScreen::MainMenu),
                MenuAction::Quit => {
                    exit.send(AppExit::Success);
                }
                _ => {}
            },
            Interaction::Hovered => {
                *bg = BackgroundColor(if is_primary { BG_ACCENT_HOVER } else { BG_BTN_HOVER });
            }
            Interaction::None => {
                *bg = BackgroundColor(if is_primary { BG_ACCENT } else { BG_BTN });
            }
        }
    }
}
