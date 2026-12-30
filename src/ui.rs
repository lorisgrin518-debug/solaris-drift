use bevy::app::AppExit;
use bevy::prelude::*;
use bevy::ui::FocusPolicy;

use crate::buildings::Building;
use crate::camera::RtsCamera;
use crate::colonists::{Colonist, ColonistOrder};
use crate::fauna::PeacefulAnimal;
use crate::session::GameSession;
use crate::state::{
    AppScreen, BuildingType, ColonyState, DamageBuildingEvent, SelectedKind, Selection, Weather,
};
use crate::world::{AlienNest, Monolith, NodeKind, ResourceNode};

pub struct UiPlugin;

impl Plugin for UiPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(Startup, setup_hud)
            .add_systems(OnEnter(AppScreen::MainMenu), (spawn_main_menu, hide_hud))
            .add_systems(OnExit(AppScreen::MainMenu), despawn_main_menu)
            .add_systems(OnEnter(AppScreen::Playing), (show_hud, populate_crew_cards))
            .add_systems(OnEnter(AppScreen::Paused), spawn_pause_menu)
            .add_systems(OnExit(AppScreen::Paused), despawn_pause_menu)
            .add_systems(Update, handle_menu_buttons.run_if(in_state(AppScreen::MainMenu)))
            .add_systems(Update, handle_pause_buttons.run_if(in_state(AppScreen::Paused)))
            .add_systems(
                Update,
                (
                    update_hud_text,
                    update_crew_cards,
                    handle_hud_buttons,
                    handle_crew_card_clicks,
                    handle_context_actions,
                )
                    .run_if(in_state(AppScreen::Playing)),
            );
    }
}

// --- Marqueurs UI ---
#[derive(Component)]
struct MainMenuRoot;
#[derive(Component)]
struct PauseMenuRoot;
#[derive(Component)]
struct HudRoot;

#[derive(Component)]
enum MenuAction {
    Play,
    Resume,
    MainMenu,
    Quit,
}

#[derive(Component)]
struct TopBarText;
#[derive(Component)]
struct ResonanceText;
#[derive(Component)]
struct ObjectiveText;
#[derive(Component)]
struct LogText;
#[derive(Component)]
struct InfoText;
#[derive(Component)]
struct BuildHintText;

#[derive(Component)]
struct CrewListContainer;
#[derive(Component)]
pub struct CrewCardBtn(Entity);
#[derive(Component)]
struct CrewCardText(Entity);

#[derive(Component)]
struct BuildBtn(BuildingType);
#[derive(Component)]
struct AlertBtn;
#[derive(Component)]
enum SpeedAction {
    Pause,
    X1,
    X2,
    X4,
    ToggleCraft,
    OpenMenu,
}

#[derive(Component)]
struct ContextActionBtn;
#[derive(Component)]
struct ContextActionText;
#[derive(Component)]
struct SetPostBtn;
#[derive(Component)]
struct HealBtn;

// --- Palette ---
const BG_PANEL: Color = Color::srgba(0.08, 0.05, 0.04, 0.88);
const BG_CARD: Color = Color::srgba(0.14, 0.09, 0.07, 0.92);
const BG_CARD_SEL: Color = Color::srgba(0.10, 0.28, 0.32, 0.95);
const BG_BTN: Color = Color::srgb(0.22, 0.13, 0.09);
const BG_BTN_HOVER: Color = Color::srgb(0.36, 0.22, 0.14);
const BG_ACCENT: Color = Color::srgb(0.84, 0.46, 0.14);
const BG_ACCENT_HOVER: Color = Color::srgb(0.95, 0.58, 0.22);
const BORDER_AMBER: Color = Color::srgba(0.86, 0.54, 0.22, 0.65);
const BORDER_CYAN: Color = Color::srgb(0.22, 0.92, 0.96);
const TEXT_MAIN: Color = Color::srgb(0.97, 0.91, 0.82);
const TEXT_MUTED: Color = Color::srgb(0.78, 0.70, 0.60);
const TEXT_GOLD: Color = Color::srgb(0.98, 0.78, 0.38);

// ==================== MENU PRINCIPAL ====================

fn spawn_main_menu(mut commands: Commands, session: Res<GameSession>) {
    let game_started = session.started;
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
                    Text::new("Survie & Colonie 3D - Batiments dynamiques, Faune & Resonance"),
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
                             - Clic gauche sur un colon (ou sur sa fiche a gauche) pour le selectionner.\n\
                             - Clic droit pour deplacer, recolter, attaquer un nid ou activer un monolithe.\n\
                             - Construisez votre camp en bas de l'ecran et activez les 3 Monolithes anciens.",
                        ),
                        TextFont { font_size: 13.0, ..default() },
                        TextColor(TEXT_MAIN),
                    ));
                });

                // Bouton CONTINUER (seulement si une partie est en cours)
                if game_started {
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

fn handle_menu_buttons(
    mut next_state: ResMut<NextState<AppScreen>>,
    mut exit: EventWriter<AppExit>,
    mut session: ResMut<GameSession>,
    mut cam_q: Query<&mut RtsCamera>,
    mut btns: Query<(&Interaction, &MenuAction, &mut BackgroundColor), Changed<Interaction>>,
) {
    for (inter, action, mut bg) in &mut btns {
        let is_primary = matches!(action, MenuAction::Play);
        match *inter {
            Interaction::Pressed => match action {
                MenuAction::Play => {
                    if let Ok(mut cam) = cam_q.get_single_mut() {
                        cam.target = Vec3::ZERO;
                        cam.dist = 36.0;
                        cam.pitch = 0.68;
                    }
                    session.reset_requested = true;
                    next_state.set(AppScreen::Playing);
                }
                MenuAction::Resume => next_state.set(AppScreen::Playing),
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

fn spawn_pause_menu(mut commands: Commands) {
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

// ==================== HUD EN JEU ====================

fn setup_hud(mut commands: Commands) {
    commands
        .spawn((
            HudRoot,
            Node {
                position_type: PositionType::Absolute,
                width: Val::Percent(100.0),
                height: Val::Percent(100.0),
                ..default()
            },
            Visibility::Hidden,
        ))
        .with_children(|root| {
            // 1. BARRE SUPÉRIEURE
            root.spawn((
                Interaction::default(), // capte la souris : pas de clic sur le terrain derrière
                Node {
                    position_type: PositionType::Absolute,
                    top: Val::Px(8.0),
                    left: Val::Px(10.0),
                    right: Val::Px(10.0),
                    padding: UiRect::axes(Val::Px(12.0), Val::Px(7.0)),
                    justify_content: JustifyContent::SpaceBetween,
                    align_items: AlignItems::Center,
                    column_gap: Val::Px(10.0),
                    border: UiRect::all(Val::Px(1.0)),
                    ..default()
                },
                BackgroundColor(BG_PANEL),
                BorderColor(BORDER_AMBER),
                BorderRadius::all(Val::Px(8.0)),
            ))
            .with_children(|bar| {
                bar.spawn((
                    TopBarText,
                    Text::new("Solaris Drift"),
                    TextFont { font_size: 13.5, ..default() },
                    TextColor(TEXT_MAIN),
                ));
                bar.spawn(Node {
                    align_items: AlignItems::Center,
                    column_gap: Val::Px(6.0),
                    ..default()
                })
                .with_children(|right| {
                    right.spawn((
                        ResonanceText,
                        Text::new("Resonance: 10%"),
                        TextFont { font_size: 13.5, ..default() },
                        TextColor(Color::srgb(0.28, 0.94, 0.90)),
                    ));
                    for (lbl, act) in [
                        ("||", SpeedAction::Pause),
                        ("x1", SpeedAction::X1),
                        ("x2", SpeedAction::X2),
                        ("x4", SpeedAction::X4),
                        ("Atelier", SpeedAction::ToggleCraft),
                        ("Menu", SpeedAction::OpenMenu),
                    ] {
                        right
                            .spawn((
                                Button,
                                act,
                                Node {
                                    padding: UiRect::axes(Val::Px(7.0), Val::Px(3.0)),
                                    ..default()
                                },
                                BackgroundColor(BG_BTN),
                                BorderRadius::all(Val::Px(5.0)),
                            ))
                            .with_children(|b| {
                                b.spawn((
                                    Text::new(lbl),
                                    TextFont { font_size: 12.0, ..default() },
                                    TextColor(Color::WHITE),
                                ));
                            });
                    }
                });
            });

            // 2. BANDEAU OBJECTIF ACTUEL (centré sous la barre)
            root.spawn((
                Interaction::default(), // capte la souris : pas de clic sur le terrain derrière
                Node {
                    position_type: PositionType::Absolute,
                    top: Val::Px(50.0),
                    left: Val::Px(310.0),
                    right: Val::Px(320.0),
                    padding: UiRect::axes(Val::Px(12.0), Val::Px(5.0)),
                    justify_content: JustifyContent::Center,
                    border: UiRect::all(Val::Px(1.0)),
                    ..default()
                },
                BackgroundColor(Color::srgba(0.14, 0.08, 0.04, 0.88)),
                BorderColor(BORDER_AMBER),
                BorderRadius::all(Val::Px(6.0)),
            ))
            .with_children(|obj| {
                obj.spawn((
                    ObjectiveText,
                    Text::new("OBJECTIF : ..."),
                    TextFont { font_size: 12.5, ..default() },
                    TextColor(TEXT_GOLD),
                ));
            });

            // 3. PANNEAU GAUCHE — ÉQUIPAGE (cartes cliquables)
            root.spawn((
                Interaction::default(), // capte la souris : pas de clic sur le terrain derrière
                Node {
                    position_type: PositionType::Absolute,
                    top: Val::Px(50.0),
                    left: Val::Px(10.0),
                    width: Val::Px(286.0),
                    padding: UiRect::all(Val::Px(8.0)),
                    flex_direction: FlexDirection::Column,
                    row_gap: Val::Px(6.0),
                    border: UiRect::all(Val::Px(1.0)),
                    ..default()
                },
                BackgroundColor(BG_PANEL),
                BorderColor(BORDER_AMBER),
                BorderRadius::all(Val::Px(8.0)),
            ))
            .with_children(|panel| {
                panel.spawn((
                    Text::new("EQUIPAGE (clic = selectionner & centrer)"),
                    TextFont { font_size: 11.5, ..default() },
                    TextColor(TEXT_GOLD),
                ));
                panel.spawn((
                    CrewListContainer,
                    Node {
                        flex_direction: FlexDirection::Column,
                        row_gap: Val::Px(5.0),
                        width: Val::Percent(100.0),
                        ..default()
                    },
                ));
            });

            // 4. JOURNAL D'ÉVÉNEMENTS (en bas à gauche au-dessus de la barre de construction)
            root.spawn((
                Interaction::default(), // capte la souris : pas de clic sur le terrain derrière
                Node {
                    position_type: PositionType::Absolute,
                    bottom: Val::Px(84.0),
                    left: Val::Px(10.0),
                    width: Val::Px(330.0),
                    padding: UiRect::all(Val::Px(8.0)),
                    border: UiRect::all(Val::Px(1.0)),
                    ..default()
                },
                BackgroundColor(BG_PANEL),
                BorderColor(Color::srgba(0.65, 0.42, 0.22, 0.4)),
                BorderRadius::all(Val::Px(8.0)),
            ))
            .with_children(|p| {
                p.spawn((
                    LogText,
                    Text::new(""),
                    TextFont { font_size: 11.5, ..default() },
                    TextColor(TEXT_MUTED),
                ));
            });

            // 5. PANNEAU DROIT — FICHE DE SÉLECTION & ACTIONS
            root.spawn((
                Interaction::default(), // capte la souris : pas de clic sur le terrain derrière
                Node {
                    position_type: PositionType::Absolute,
                    top: Val::Px(50.0),
                    right: Val::Px(10.0),
                    width: Val::Px(300.0),
                    padding: UiRect::all(Val::Px(10.0)),
                    flex_direction: FlexDirection::Column,
                    row_gap: Val::Px(8.0),
                    border: UiRect::all(Val::Px(1.0)),
                    ..default()
                },
                BackgroundColor(BG_PANEL),
                BorderColor(BORDER_AMBER),
                BorderRadius::all(Val::Px(8.0)),
            ))
            .with_children(|panel| {
                panel.spawn((
                    InfoText,
                    Text::new(""),
                    TextFont { font_size: 12.5, ..default() },
                    TextColor(TEXT_MAIN),
                ));
                panel
                    .spawn(Node {
                        column_gap: Val::Px(6.0),
                        row_gap: Val::Px(6.0),
                        flex_wrap: FlexWrap::Wrap,
                        ..default()
                    })
                    .with_children(|row| {
                        row.spawn((
                            Button,
                            ContextActionBtn,
                            Node {
                                display: Display::None,
                                padding: UiRect::axes(Val::Px(10.0), Val::Px(6.0)),
                                ..default()
                            },
                            BackgroundColor(BG_ACCENT),
                            BorderRadius::all(Val::Px(6.0)),
                        ))
                        .with_children(|b| {
                            b.spawn((
                                ContextActionText,
                                Text::new("Action"),
                                TextFont { font_size: 12.0, ..default() },
                                TextColor(Color::WHITE),
                            ));
                        });

                        row.spawn((
                            Button,
                            SetPostBtn,
                            Node {
                                display: Display::None,
                                padding: UiRect::axes(Val::Px(10.0), Val::Px(6.0)),
                                ..default()
                            },
                            BackgroundColor(BG_BTN),
                            BorderRadius::all(Val::Px(6.0)),
                        ))
                        .with_children(|b| {
                            b.spawn((
                                Text::new("Poste defensif ici"),
                                TextFont { font_size: 12.0, ..default() },
                                TextColor(TEXT_MAIN),
                            ));
                        });

                        row.spawn((
                            Button,
                            HealBtn,
                            Node {
                                display: Display::None,
                                padding: UiRect::axes(Val::Px(10.0), Val::Px(6.0)),
                                ..default()
                            },
                            BackgroundColor(Color::srgb(0.16, 0.56, 0.34)),
                            BorderRadius::all(Val::Px(6.0)),
                        ))
                        .with_children(|b| {
                            b.spawn((
                                Text::new("Soigner (1 Kit)"),
                                TextFont { font_size: 12.0, ..default() },
                                TextColor(Color::WHITE),
                            ));
                        });
                    });
            });

            // 6. BARRE DE CONSTRUCTION EN BAS + ALERTE
            root.spawn((
                Interaction::default(), // capte la souris : pas de clic sur le terrain derrière
                Node {
                    position_type: PositionType::Absolute,
                    bottom: Val::Px(8.0),
                    left: Val::Px(10.0),
                    right: Val::Px(10.0),
                    padding: UiRect::axes(Val::Px(10.0), Val::Px(6.0)),
                    flex_direction: FlexDirection::Column,
                    align_items: AlignItems::Center,
                    row_gap: Val::Px(5.0),
                    border: UiRect::all(Val::Px(1.0)),
                    ..default()
                },
                BackgroundColor(BG_PANEL),
                BorderColor(BORDER_AMBER),
                BorderRadius::all(Val::Px(8.0)),
            ))
            .with_children(|bar| {
                bar.spawn((
                    BuildHintText,
                    Text::new("CONSTRUCTION : Choisissez un batiment ci-dessous, puis clic gauche au sol (clic droit pour annuler)"),
                    TextFont { font_size: 11.5, ..default() },
                    TextColor(TEXT_MUTED),
                ));
                bar.spawn(Node {
                    flex_wrap: FlexWrap::Wrap,
                    column_gap: Val::Px(5.0),
                    row_gap: Val::Px(5.0),
                    justify_content: JustifyContent::Center,
                    ..default()
                })
                .with_children(|row| {
                    for kind in BuildingType::ALL {
                        let c = kind.cost();
                        let cost_lbl = format_cost_short(c);
                        row.spawn((
                            Button,
                            BuildBtn(kind),
                            Node {
                                padding: UiRect::axes(Val::Px(8.0), Val::Px(5.0)),
                                border: UiRect::all(Val::Px(1.0)),
                                ..default()
                            },
                            BackgroundColor(BG_BTN),
                            BorderColor(Color::srgba(0.7, 0.45, 0.2, 0.35)),
                            BorderRadius::all(Val::Px(6.0)),
                        ))
                        .with_children(|b| {
                            b.spawn((
                                Text::new(format!("{}\n{}", kind.name(), cost_lbl)),
                                TextFont { font_size: 11.0, ..default() },
                                TextColor(Color::WHITE),
                            ));
                        });
                    }
                    row.spawn((
                        Button,
                        AlertBtn,
                        Node {
                            padding: UiRect::axes(Val::Px(12.0), Val::Px(8.0)),
                            ..default()
                        },
                        BackgroundColor(Color::srgb(0.58, 0.12, 0.08)),
                        BorderRadius::all(Val::Px(6.0)),
                    ))
                    .with_children(|b| {
                        b.spawn((
                            Text::new("ALERTE"),
                            TextFont { font_size: 12.5, ..default() },
                            TextColor(Color::WHITE),
                        ));
                    });
                });
            });
        });
}

fn format_cost_short(c: (f32, f32, f32, f32)) -> String {
    let mut parts = Vec::new();
    if c.0 > 0.0 { parts.push(format!("{}F", c.0 as u32)); }
    if c.1 > 0.0 { parts.push(format!("{}R", c.1 as u32)); }
    if c.2 > 0.0 { parts.push(format!("{}C", c.2 as u32)); }
    if c.3 > 0.0 { parts.push(format!("{}E", c.3 as u32)); }
    parts.join(" ")
}

fn hide_hud(mut q: Query<&mut Visibility, With<HudRoot>>) {
    for mut v in &mut q {
        *v = Visibility::Hidden;
    }
}

fn show_hud(mut q: Query<&mut Visibility, With<HudRoot>>) {
    for mut v in &mut q {
        *v = Visibility::Visible;
    }
}

fn populate_crew_cards(
    mut commands: Commands,
    container_q: Query<Entity, With<CrewListContainer>>,
    existing_cards: Query<&CrewCardBtn>,
    colonists: Query<(Entity, &Colonist)>,
    mut sel: ResMut<Selection>,
) {
    if !existing_cards.is_empty() {
        return;
    }
    let Ok(container) = container_q.get_single() else { return };

    let mut first_entity = None;
    for (ent, col) in &colonists {
        if first_entity.is_none() {
            first_entity = Some(ent);
        }
        let card = commands
            .spawn((
                Button,
                CrewCardBtn(ent),
                Node {
                    width: Val::Percent(100.0),
                    padding: UiRect::axes(Val::Px(8.0), Val::Px(6.0)),
                    border: UiRect::all(Val::Px(1.5)),
                    ..default()
                },
                BackgroundColor(BG_CARD),
                BorderColor(Color::srgba(0.6, 0.4, 0.25, 0.4)),
                BorderRadius::all(Val::Px(6.0)),
            ))
            .with_children(|b| {
                b.spawn((
                    CrewCardText(ent),
                    Text::new(format!("{} ({})\n[{}]", col.name, col.role, col.status)),
                    TextFont { font_size: 12.0, ..default() },
                    TextColor(TEXT_MAIN),
                ));
            })
            .id();
        commands.entity(container).add_child(card);
    }

    if sel.selected.is_none() {
        if let Some(ent) = first_entity {
            sel.selected = Some(SelectedKind::Colonist(ent));
        }
    }
}

fn update_crew_cards(
    sel: Res<Selection>,
    colonists: Query<&Colonist>,
    mut cards: Query<(&CrewCardBtn, &Interaction, &mut BackgroundColor, &mut BorderColor)>,
    mut texts: Query<(&CrewCardText, &mut Text)>,
) {
    for (card, inter, mut bg, mut border) in &mut cards {
        let is_selected = sel.selected == Some(SelectedKind::Colonist(card.0));
        if is_selected {
            *bg = BackgroundColor(BG_CARD_SEL);
            *border = BorderColor(BORDER_CYAN);
        } else if *inter == Interaction::Hovered {
            *bg = BackgroundColor(BG_BTN_HOVER);
            *border = BorderColor(BORDER_AMBER);
        } else {
            *bg = BackgroundColor(BG_CARD);
            *border = BorderColor(Color::srgba(0.6, 0.4, 0.25, 0.35));
        }
    }
    for (ct, mut text) in &mut texts {
        if let Ok(c) = colonists.get(ct.0) {
            text.0 = format!(
                "{} - {}\n[{}] PV:{:.0}% Eau:{:.0}% Faim:{:.0}%",
                c.name, c.role, c.status, c.health, c.water, c.food
            );
        }
    }
}

fn handle_crew_card_clicks(
    mut sel: ResMut<Selection>,
    mut cam_q: Query<&mut RtsCamera>,
    colonists: Query<&Transform, With<Colonist>>,
    cards: Query<(&Interaction, &CrewCardBtn), Changed<Interaction>>,
) {
    for (inter, card) in &cards {
        if *inter == Interaction::Pressed {
            sel.build_mode = None;
            sel.selected = Some(SelectedKind::Colonist(card.0));
            if let (Ok(tr), Ok(mut cam)) = (colonists.get(card.0), cam_q.get_single_mut()) {
                cam.target = Vec3::new(tr.translation.x, 0.0, tr.translation.z);
            }
        }
    }
}

fn update_hud_text(
    state: Res<ColonyState>,
    sel: Res<Selection>,
    world_q: (
        Query<&Colonist>,
        Query<&Building>,
        Query<&ResourceNode>,
        Query<&AlienNest>,
        Query<&Monolith>,
        Query<&PeacefulAnimal>,
    ),
    mut top_q: Query<&mut Text, (With<TopBarText>, Without<ResonanceText>, Without<ObjectiveText>, Without<LogText>, Without<InfoText>, Without<BuildHintText>, Without<ContextActionText>)>,
    mut res_q: Query<&mut Text, (With<ResonanceText>, Without<TopBarText>, Without<ObjectiveText>, Without<LogText>, Without<InfoText>, Without<BuildHintText>, Without<ContextActionText>)>,
    mut obj_q: Query<&mut Text, (With<ObjectiveText>, Without<TopBarText>, Without<ResonanceText>, Without<LogText>, Without<InfoText>, Without<BuildHintText>, Without<ContextActionText>)>,
    mut log_q: Query<&mut Text, (With<LogText>, Without<TopBarText>, Without<ResonanceText>, Without<ObjectiveText>, Without<InfoText>, Without<BuildHintText>, Without<ContextActionText>)>,
    mut info_q: Query<&mut Text, (With<InfoText>, Without<TopBarText>, Without<ResonanceText>, Without<ObjectiveText>, Without<LogText>, Without<BuildHintText>, Without<ContextActionText>)>,
    mut hint_q: Query<&mut Text, (With<BuildHintText>, Without<TopBarText>, Without<ResonanceText>, Without<ObjectiveText>, Without<LogText>, Without<InfoText>, Without<ContextActionText>)>,
    mut act_txt_q: Query<&mut Text, (With<ContextActionText>, Without<TopBarText>, Without<ResonanceText>, Without<ObjectiveText>, Without<LogText>, Without<InfoText>, Without<BuildHintText>)>,
    mut btn_nodes: (
        Query<&mut Node, (With<ContextActionBtn>, Without<SetPostBtn>, Without<HealBtn>)>,
        Query<&mut Node, (With<SetPostBtn>, Without<ContextActionBtn>, Without<HealBtn>)>,
        Query<&mut Node, (With<HealBtn>, Without<ContextActionBtn>, Without<SetPostBtn>)>,
    ),
) {
    let (colonists, buildings, nodes, nests, monoliths, animals) = world_q;
    let w_lbl = match state.weather {
        Weather::Clear => "Degage",
        Weather::Storm => "Tempete",
        Weather::Flare => "Eruption",
    };
    if let Ok(mut t) = top_q.get_single_mut() {
        t.0 = format!(
            "Ferr:{:.0} Roche:{:.0} Cristal:{:.0} Eau:{:.0} Rations:{:.0} Repas:{} Kits:{} Sci:{:.0} | +{:.0}/-{:.0}W | J{} {:02}h ({:.0}C {})",
            state.scrap, state.stone, state.crystal, state.water, state.food, state.meals, state.meds, state.science,
            state.power_gen, state.power_use, state.day, state.hour as u32, state.temp_c, w_lbl
        );
    }
    if let Ok(mut t) = res_q.get_single_mut() {
        let mode = if state.alert { " [ALERTE]" } else if state.paused { " [PAUSE]" } else { "" };
        t.0 = format!("Resonance {:.0}% | Monolithes {}/3{}", state.resonance, state.monoliths_active, mode);
    }
    if let Ok(mut t) = obj_q.get_single_mut() {
        t.0 = format!("OBJECTIF : {}", state.current_objective());
    }
    if let Ok(mut t) = log_q.get_single_mut() {
        t.0 = state.logs.join("\n");
    }
    if let Ok(mut t) = hint_q.get_single_mut() {
        if let Some(kind) = sel.build_mode {
            t.0 = format!(
                "MODE CONSTRUCTION : {} ({}) - {} | Clic gauche au sol pour placer, clic droit pour annuler",
                kind.name(), format_cost_short(kind.cost()), kind.desc()
            );
        } else {
            t.0 = "CONSTRUCTION : Choisissez un batiment (F=Ferraille R=Roche C=Cristal E=Eau) | ZQSD: camera | E/C: pivot | Molette: zoom".into();
        }
    }

    let mut show_action: Option<&str> = None;
    let mut show_post = false;
    let mut show_heal = false;

    if let Ok(mut t) = info_q.get_single_mut() {
        match sel.selected {
            Some(SelectedKind::Colonist(e)) => {
                if let Ok(c) = colonists.get(e) {
                    let order_lbl = match c.order {
                        ColonistOrder::Auto => "Automatique",
                        ColonistOrder::MoveTo(_) => "Deplacement ordonne",
                        ColonistOrder::Harvest(_) => "Recolte ciblee",
                        ColonistOrder::AttackNest(_) => "Assaut sur nid",
                        ColonistOrder::ActivateMonolith(_) => "Activation monolithe",
                    };
                    let inj_lbl = if c.injured { " [BLESSE!]" } else { "" };
                    t.0 = format!(
                        "COLON : {} ({}){}\nStatut : {} | Ordre : {}\nSante: {:.0}% | Eau: {:.0}% | Faim: {:.0}%\nRepos: {:.0}% | Moral: {:.0}%\nArme : {} | Armure : {}\n\nClic droit: deplacer / recolter / attaquer nid / activer monolithe",
                        c.name, c.role, inj_lbl, c.status, order_lbl, c.health, c.water, c.food, c.rest, c.morale,
                        c.weapon.name(), c.armor.name()
                    );
                    show_action = Some("Mode Auto");
                    show_post = true;
                    show_heal = c.is_alive() && (c.injured || c.health < 95.0);
                }
            }
            Some(SelectedKind::Building(e)) => {
                if let Ok(b) = buildings.get(e) {
                    t.0 = format!(
                        "BATIMENT : {}\n{}\nEtat : {}\nPV : {:.0} / {:.0} ({:.0}%)\nEfficacite : {:.0}% | Surchauffe : {:.0}%",
                        b.kind.name(), b.kind.desc(), b.state_label(),
                        b.hp, b.max_hp, b.hp_ratio() * 100.0, b.efficiency() * 100.0, b.heat
                    );
                    show_action = Some("Simuler un impact");
                }
            }
            Some(SelectedKind::Resource(e)) => {
                if let Ok(rn) = nodes.get(e) {
                    let kind_lbl = match rn.kind {
                        NodeKind::Scrap => "Epave metallique (Ferraille)",
                        NodeKind::Stone => "Rocher basalte (Roche)",
                        NodeKind::Crystal => "Gisement de cristal",
                        NodeKind::Cactus => "Cactus d'oasis (Eau + Rations)",
                    };
                    t.0 = format!(
                        "RESSOURCE : {}\nQuantite restante : {:.0}\nMarque pour recolte : {}\n\nAstuce : selectionnez un colon et faites clic droit ici pour recolter immediatement.",
                        kind_lbl, rn.amount, if rn.marked { "Oui" } else { "Non" }
                    );
                    show_action = Some(if rn.marked { "Annuler recolte" } else { "Marquer recolte" });
                }
            }
            Some(SelectedKind::Nest(e)) => {
                if let Ok(n) = nests.get(e) {
                    t.0 = format!(
                        "NID CRISTALLIN HOSTILE\nPV : {:.0} / {:.0}\nStatut : {}\n\nSelectionnez un colon et faites clic droit sur ce nid pour l'attaquer et reduire la menace.",
                        n.hp, n.max_hp, if n.alive { "Actif" } else { "Detruit" }
                    );
                }
            }
            Some(SelectedKind::Monolith(e)) => {
                if let Ok(m) = monoliths.get(e) {
                    t.0 = format!(
                        "{}\nProgression : {:.0}%\nStatut : {}\n\nSelectionnez un colon et faites clic droit sur ce monolithe pour l'activer.",
                        m.name, m.progress * 100.0, if m.active { "ACTIF" } else { "En veille" }
                    );
                }
            }
            Some(SelectedKind::Animal(e)) => {
                if let Ok(a) = animals.get(e) {
                    t.0 = format!(
                        "FAUNE PACIFIQUE : {}\nStatut : {}\n\nUn animal apprivoise reste pres de la base et produit des rations en continu.",
                        a.name,
                        if a.tamed { "Apprivoise (camp)" } else { "Sauvage" }
                    );
                    if !a.tamed {
                        show_action = Some("Apprivoiser (6 Rations)");
                    }
                }
            }
            None => {
                t.0 = "AUCUNE SELECTION\n\n- Cliquez sur un colon a gauche ou en 3D\n- Clic droit pour lui donner un ordre\n- Bouton 'Atelier' en haut : cuisine, soins, fusils & armures\n- Barre du bas pour construire\n- Echap : Pause | I : impact | K : assaut".into();
            }
        }
    }

    if let Ok(mut n) = btn_nodes.0.get_single_mut() {
        n.display = if show_action.is_some() { Display::Flex } else { Display::None };
    }
    if let (Some(lbl), Ok(mut t)) = (show_action, act_txt_q.get_single_mut()) {
        t.0 = lbl.into();
    }
    if let Ok(mut n) = btn_nodes.1.get_single_mut() {
        n.display = if show_post { Display::Flex } else { Display::None };
    }
    if let Ok(mut n) = btn_nodes.2.get_single_mut() {
        n.display = if show_heal { Display::Flex } else { Display::None };
    }
}

fn handle_context_actions(
    sel: Res<Selection>,
    mut state: ResMut<ColonyState>,
    mut dmg_ev: EventWriter<DamageBuildingEvent>,
    mut colonists: Query<(&mut Colonist, &Transform)>,
    buildings: Query<&Transform, With<Building>>,
    mut nodes: Query<&mut ResourceNode>,
    mut animals: Query<&mut PeacefulAnimal>,
    act_q: Query<&Interaction, (Changed<Interaction>, With<ContextActionBtn>)>,
    post_q: Query<&Interaction, (Changed<Interaction>, With<SetPostBtn>)>,
    heal_q: Query<&Interaction, (Changed<Interaction>, With<HealBtn>)>,
) {
    for inter in &act_q {
        if *inter != Interaction::Pressed { continue; }
        match sel.selected {
            Some(SelectedKind::Colonist(e)) => {
                if let Ok((mut c, _)) = colonists.get_mut(e) {
                    c.order = ColonistOrder::Auto;
                    state.log(format!("{} repasse en mode automatique.", c.name));
                }
            }
            Some(SelectedKind::Building(e)) => {
                if let Ok(tr) = buildings.get(e) {
                    dmg_ev.send(DamageBuildingEvent {
                        target: e,
                        amount: 30.0,
                        from: tr.translation + Vec3::new(3.0, 0.0, 1.0),
                    });
                }
            }
            Some(SelectedKind::Resource(e)) => {
                if let Ok(mut rn) = nodes.get_mut(e) {
                    rn.marked = !rn.marked;
                    state.log(if rn.marked { "Gisement marque pour recolte." } else { "Recolte annulee." });
                }
            }
            Some(SelectedKind::Animal(e)) => {
                if let Ok(mut a) = animals.get_mut(e) {
                    if !a.tamed && state.food >= 6.0 {
                        state.food -= 6.0;
                        a.tamed = true;
                        state.log(format!("{} apprivoise ! Il rejoint le camp.", a.name));
                    } else if !a.tamed {
                        state.log("Il faut 6 Rations pour apprivoiser cet animal.");
                    }
                }
            }
            _ => {}
        }
    }

    for inter in &post_q {
        if *inter != Interaction::Pressed { continue; }
        if let Some(SelectedKind::Colonist(e)) = sel.selected {
            if let Ok((mut c, tr)) = colonists.get_mut(e) {
                c.post = tr.translation;
                state.log(format!("Poste defensif de {} defini ici.", c.name));
            }
        }
    }

    for inter in &heal_q {
        if *inter != Interaction::Pressed { continue; }
        if let Some(SelectedKind::Colonist(e)) = sel.selected {
            if state.meds > 0 {
                if let Ok((mut c, _)) = colonists.get_mut(e) {
                    if c.apply_medkit() {
                        state.meds -= 1;
                        state.log(format!("{} soigne(e) avec un Kit medical !", c.name));
                    }
                }
            } else {
                state.log("Aucun Kit medical ! Fabriquez-en dans l'Atelier.");
            }
        }
    }
}

fn handle_hud_buttons(
    mut state: ResMut<ColonyState>,
    mut sel: ResMut<Selection>,
    mut next_state: ResMut<NextState<AppScreen>>,
    mut build_btns: Query<(Ref<Interaction>, &BuildBtn, &mut BackgroundColor, &mut BorderColor), (Without<AlertBtn>, Without<SpeedAction>)>,
    mut alert_q: Query<(&Interaction, &mut BackgroundColor), (Changed<Interaction>, With<AlertBtn>, Without<SpeedAction>, Without<BuildBtn>)>,
    mut speed_q: Query<(&Interaction, &SpeedAction, &mut BackgroundColor), (Changed<Interaction>, Without<AlertBtn>, Without<BuildBtn>)>,
) {
    for (inter, btn, mut bg, mut border) in &mut build_btns {
        let affordable = state.can_afford(btn.0.cost());
        if inter.is_changed() && *inter == Interaction::Pressed {
            sel.build_mode = if sel.build_mode == Some(btn.0) { None } else { Some(btn.0) };
        }
        let active = sel.build_mode == Some(btn.0);
        *bg = if active {
            BackgroundColor(BG_ACCENT)
        } else if *inter == Interaction::Hovered {
            BackgroundColor(BG_BTN_HOVER)
        } else if affordable {
            BackgroundColor(BG_BTN)
        } else {
            BackgroundColor(Color::srgba(0.14, 0.09, 0.07, 0.7))
        };
        *border = if active {
            BorderColor(BORDER_CYAN)
        } else {
            BorderColor(Color::srgba(0.7, 0.45, 0.2, 0.35))
        };
    }

    for (inter, mut bg) in &mut alert_q {
        if *inter == Interaction::Pressed {
            state.alert = !state.alert;
            let alert_msg = if state.alert { "ALERTE ACTIVEE : l'equipage rejoint ses postes !" } else { "Fin d'alerte." };
            state.log(alert_msg);
            *bg = if state.alert {
                BackgroundColor(Color::srgb(0.95, 0.18, 0.10))
            } else {
                BackgroundColor(Color::srgb(0.58, 0.12, 0.08))
            };
        }
    }

    for (inter, act, mut bg) in &mut speed_q {
        match *inter {
            Interaction::Pressed => match act {
                SpeedAction::Pause => state.paused = !state.paused,
                SpeedAction::X1 => { state.paused = false; state.speed = 1.0; }
                SpeedAction::X2 => { state.paused = false; state.speed = 2.0; }
                SpeedAction::X4 => { state.paused = false; state.speed = 4.0; }
                SpeedAction::ToggleCraft => sel.crafting_open = !sel.crafting_open,
                SpeedAction::OpenMenu => next_state.set(AppScreen::Paused),
            },
            Interaction::Hovered => *bg = BackgroundColor(BG_BTN_HOVER),
            Interaction::None => *bg = BackgroundColor(BG_BTN),
        }
    }
}
