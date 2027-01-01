//! Interface en jeu : ressources et portraits en haut, catégories de construction en bas,
//! alertes à droite, fiche de sélection à gauche et étiquettes au-dessus des colons.
use bevy::prelude::*;

use crate::industry::Good;
use crate::research::Tech;
use crate::attacks::noise_label;
use crate::buildings::{BuildStatus, Building};
use crate::camera::RtsCamera;
use crate::colonists::{Colonist, ColonistOrder};
use crate::fauna::PeacefulAnimal;
use crate::food::Field;
use crate::food_ui::spawn_choices;
use crate::icons::{Icon, Icons};
use crate::skills::{Interest, Skill};
use crate::state::{
    AppScreen, BuildCategory, BuildingType, ColonyState, DamageBuildingEvent, SelectedKind, Selection, Weather,
};
use crate::ui::{BG_ACCENT, BG_BTN, BG_BTN_HOVER, BORDER_AMBER, TEXT_GOLD, TEXT_MAIN, TEXT_MUTED};
use crate::world::{AlienNest, Monolith, ResourceNode};

pub struct HudPlugin;

impl Plugin for HudPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Icons>()
            .add_systems(Startup, setup_hud)
            .add_systems(OnEnter(AppScreen::MainMenu), hide_hud)
            .add_systems(OnEnter(AppScreen::Playing), show_hud)
            .add_systems(Update, populate_crew.run_if(in_state(AppScreen::Playing)))
            .add_systems(
                Update,
                (
                    update_hud_text,
                    update_selection_panel,
                    update_crew,
                    update_world_labels,
                    update_build_menu,
                    handle_hud_buttons,
                    handle_crew_clicks,
                    handle_context_actions,
                    clear_dangling_selection,
                )
                    .run_if(in_state(AppScreen::Playing)),
            );
    }
}

const PANEL: Color = Color::srgba(0.10, 0.09, 0.08, 0.80);
const DANGER: Color = Color::srgba(0.52, 0.13, 0.11, 0.88);
const CYAN: Color = Color::srgb(0.22, 0.92, 0.96);

#[derive(Component)]
struct HudRoot;
#[derive(Component)]
struct CrewRow;
#[derive(Component)]
struct SelectionPanel;
#[derive(Component)]
struct LogStrip(usize);

/// Chaque texte dynamique de l'interface.
const LIFE: Color = Color::srgb(0.56, 0.86, 0.42);

#[derive(Component, Clone, Copy, PartialEq)]
enum HudText {
    Clock,
    Weather,
    Power,
    Monoliths,
    Noise,
    Attack,
    Objective,
    Hint,
    Resource(Icon),
    Log(usize),
}

#[derive(Component)]
struct InfoText;
#[derive(Component)]
struct ContextActionText;
#[derive(Component)]
struct ContextActionBtn;
#[derive(Component)]
struct SetPostBtn;
#[derive(Component)]
struct HealBtn;

/// Élément d'interface lié à un colon (recréé à chaque nouvelle partie).
#[derive(Component)]
pub struct CrewUi;
#[derive(Component)]
struct CrewPortrait(Entity);
#[derive(Component)]
struct CrewHealthBar(Entity);
#[derive(Component)]
struct CrewStatusText(Entity);
#[derive(Component)]
struct WorldLabel(Entity);
#[derive(Component)]
struct WorldLabelText(Entity);
#[derive(Component)]
struct WorldLabelBar(Entity);

#[derive(Component)]
struct CategoryRow(BuildCategory);
#[derive(Component)]
struct BuildBtn(BuildingType);
/// « A rechercher », sous un bâtiment encore inconnu.
#[derive(Component)]
struct LockLabel(BuildingType);
#[derive(Component, Clone, Copy, PartialEq)]
enum HudBtn {
    Speed(u8),
    Category(BuildCategory),
    Craft,
    Crew,
    Research,
    Expedition,
    Alert,
    Menu,
}

fn text(value: impl Into<String>, size: f32, color: Color) -> impl Bundle {
    (Text::new(value), TextFont { font_size: size, ..default() }, TextColor(color))
}

/// Fond de panneau ; `Interaction` empêche les clics d'atteindre le terrain derrière.
fn panel(node: Node) -> impl Bundle {
    (node, Interaction::default(), BackgroundColor(PANEL), BorderRadius::all(Val::Px(8.0)))
}

fn setup_hud(mut commands: Commands, icons: Res<Icons>) {
    let image = |icon: Icon, size: f32| {
        (
            ImageNode::new(icons.get(icon)),
            Node { width: Val::Px(size), height: Val::Px(size), ..default() },
        )
    };
    let centered = |top: Option<f32>, bottom: Option<f32>| Node {
        position_type: PositionType::Absolute,
        left: Val::Px(0.0),
        right: Val::Px(0.0),
        top: top.map_or(Val::Auto, Val::Px),
        bottom: bottom.map_or(Val::Auto, Val::Px),
        flex_direction: FlexDirection::Column,
        align_items: AlignItems::Center,
        row_gap: Val::Px(6.0),
        ..default()
    };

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
            // 1. Temps, météo, vitesse et objectif (en haut à gauche)
            root.spawn(panel(Node {
                position_type: PositionType::Absolute,
                top: Val::Px(8.0),
                left: Val::Px(8.0),
                width: Val::Px(290.0),
                padding: UiRect::all(Val::Px(9.0)),
                flex_direction: FlexDirection::Column,
                row_gap: Val::Px(6.0),
                ..default()
            }))
            .with_children(|p| {
                p.spawn(Node { justify_content: JustifyContent::SpaceBetween, align_items: AlignItems::Center, ..default() })
                    .with_children(|row| {
                        row.spawn((HudText::Clock, text("", 15.0, TEXT_MAIN)));
                        row.spawn(Node { column_gap: Val::Px(4.0), ..default() }).with_children(|speeds| {
                            for (label, speed) in [("||", 0), ("x1", 1), ("x2", 2), ("x4", 4)] {
                                speeds
                                    .spawn((
                                        Button,
                                        HudBtn::Speed(speed),
                                        Node { padding: UiRect::axes(Val::Px(7.0), Val::Px(3.0)), ..default() },
                                        BackgroundColor(BG_BTN),
                                        BorderRadius::all(Val::Px(5.0)),
                                    ))
                                    .with_children(|b| {
                                        b.spawn(text(label, 12.0, Color::WHITE));
                                    });
                            }
                        });
                    });
                p.spawn((HudText::Weather, text("", 12.5, TEXT_MUTED)));
                p.spawn(Node { align_items: AlignItems::Center, column_gap: Val::Px(5.0), ..default() }).with_children(|row| {
                    row.spawn(image(Icon::Bolt, 15.0));
                    row.spawn((HudText::Power, text("", 12.5, TEXT_MAIN)));
                });
                p.spawn((HudText::Objective, text("", 12.0, TEXT_GOLD)));
            });

            // 2. Ressources puis portraits (en haut au centre)
            root.spawn(centered(Some(0.0), None)).with_children(|col| {
                col.spawn((
                    Node {
                        padding: UiRect::axes(Val::Px(14.0), Val::Px(6.0)),
                        column_gap: Val::Px(10.0),
                        ..default()
                    },
                    Interaction::default(),
                    BackgroundColor(PANEL),
                    BorderRadius::bottom(Val::Px(10.0)),
                ))
                .with_children(|bar| {
                    for icon in [
                        Icon::Scrap, Icon::Stone, Icon::Crystal, Icon::Alloy, Icon::Component, Icon::Cpu, Icon::Water, Icon::Food, Icon::Meat, Icon::Meal,
                        Icon::Medkit, Icon::Science,
                    ] {
                        bar.spawn(Node {
                            width: Val::Px(34.0),
                            flex_direction: FlexDirection::Column,
                            align_items: AlignItems::Center,
                            row_gap: Val::Px(1.0),
                            ..default()
                        })
                        .with_children(|chip| {
                            chip.spawn(image(icon, 26.0));
                            chip.spawn((HudText::Resource(icon), text("", 13.0, TEXT_MAIN)));
                        });
                    }
                });
                col.spawn((CrewRow, Node { column_gap: Val::Px(8.0), ..default() }));
            });

            // 3. Résonance, menu et alertes (à droite)
            root.spawn(Node {
                position_type: PositionType::Absolute,
                top: Val::Px(8.0),
                right: Val::Px(8.0),
                width: Val::Px(300.0),
                flex_direction: FlexDirection::Column,
                row_gap: Val::Px(5.0),
                ..default()
            })
            .with_children(|col| {
                col.spawn(panel(Node {
                    padding: UiRect::all(Val::Px(9.0)),
                    justify_content: JustifyContent::SpaceBetween,
                    align_items: AlignItems::Center,
                    ..default()
                }))
                .with_children(|row| {
                    row.spawn(Node { flex_direction: FlexDirection::Column, row_gap: Val::Px(3.0), ..default() }).with_children(|lines| {
                        lines.spawn((HudText::Monoliths, text("", 12.5, CYAN)));
                        lines.spawn((HudText::Attack, text("", 12.5, LIFE)));
                        lines.spawn((HudText::Noise, text("", 11.0, TEXT_MUTED)));
                    });
                    row.spawn((
                        Button,
                        HudBtn::Menu,
                        Node { padding: UiRect::axes(Val::Px(9.0), Val::Px(4.0)), ..default() },
                        BackgroundColor(BG_BTN),
                        BorderRadius::all(Val::Px(5.0)),
                    ))
                    .with_children(|b| {
                        b.spawn(text("Menu", 12.0, Color::WHITE));
                    });
                });
                for i in 0..6 {
                    col.spawn((
                        LogStrip(i),
                        Node { padding: UiRect::axes(Val::Px(9.0), Val::Px(5.0)), ..default() },
                        Interaction::default(),
                        BackgroundColor(PANEL),
                        BorderRadius::left(Val::Px(6.0)),
                    ))
                    .with_children(|strip| {
                        strip.spawn((HudText::Log(i), text("", 11.5, TEXT_MAIN)));
                    });
                }
            });

            // 4. Fiche de sélection (en bas à gauche)
            root.spawn((
                SelectionPanel,
                panel(Node {
                    position_type: PositionType::Absolute,
                    bottom: Val::Px(8.0),
                    left: Val::Px(8.0),
                    width: Val::Px(320.0),
                    padding: UiRect::all(Val::Px(11.0)),
                    flex_direction: FlexDirection::Column,
                    row_gap: Val::Px(8.0),
                    display: Display::None,
                    ..default()
                }),
            ))
            .with_children(|p| {
                p.spawn((InfoText, text("", 12.0, TEXT_MAIN)));
                p.spawn(Node { column_gap: Val::Px(6.0), row_gap: Val::Px(6.0), flex_wrap: FlexWrap::Wrap, ..default() })
                    .with_children(|row| {
                        let button = |color: Color| {
                            (
                                Button,
                                Node { display: Display::None, padding: UiRect::axes(Val::Px(10.0), Val::Px(6.0)), ..default() },
                                BackgroundColor(color),
                                BorderRadius::all(Val::Px(6.0)),
                            )
                        };
                        row.spawn((ContextActionBtn, button(BG_ACCENT))).with_children(|b| {
                            b.spawn((ContextActionText, text("", 12.0, Color::WHITE)));
                        });
                        row.spawn((SetPostBtn, button(BG_BTN))).with_children(|b| {
                            b.spawn(text("Poste defensif ici", 12.0, TEXT_MAIN));
                        });
                        row.spawn((HealBtn, button(Color::srgb(0.16, 0.56, 0.34)))).with_children(|b| {
                            b.spawn(text("Au lit et soins", 12.0, Color::WHITE));
                        });
                        spawn_choices(row);
                    });
            });

            // 5. Construction par catégories (en bas au centre)
            root.spawn(centered(None, Some(0.0))).with_children(|col| {
                col.spawn((
                    Node { padding: UiRect::axes(Val::Px(10.0), Val::Px(4.0)), ..default() },
                    BackgroundColor(PANEL),
                    BorderRadius::all(Val::Px(6.0)),
                ))
                .with_children(|h| {
                    h.spawn((HudText::Hint, text("", 12.0, TEXT_MAIN)));
                });
                for category in BuildCategory::ALL {
                    col.spawn((CategoryRow(category), Node { column_gap: Val::Px(6.0), display: Display::None, ..default() }))
                        .with_children(|row| {
                            for &kind in category.buildings() {
                                row.spawn((
                                    Button,
                                    BuildBtn(kind),
                                    Node {
                                        padding: UiRect::axes(Val::Px(12.0), Val::Px(7.0)),
                                        flex_direction: FlexDirection::Column,
                                        align_items: AlignItems::Center,
                                        row_gap: Val::Px(4.0),
                                        border: UiRect::all(Val::Px(1.0)),
                                        ..default()
                                    },
                                    BackgroundColor(PANEL),
                                    BorderColor(BORDER_AMBER),
                                    BorderRadius::all(Val::Px(7.0)),
                                ))
                                .with_children(|b| {
                                    b.spawn(text(kind.name(), 13.0, Color::WHITE));
                                    if Tech::for_building(kind).is_some() {
                                        b.spawn((LockLabel(kind), text("A rechercher", 10.5, Color::srgb(1.0, 0.56, 0.46))));
                                    }
                                    b.spawn(Node { column_gap: Val::Px(5.0), align_items: AlignItems::Center, ..default() })
                                        .with_children(|costs| {
                                            let (scrap, stone, crystal, water) = kind.cost();
                                            for (icon, n) in [
                                                (Icon::Scrap, scrap), (Icon::Stone, stone), (Icon::Crystal, crystal), (Icon::Water, water),
                                            ] {
                                                if n > 0.0 {
                                                    costs.spawn(image(icon, 15.0));
                                                    costs.spawn(text(format!("{n:.0}"), 12.0, TEXT_GOLD));
                                                }
                                            }
                                            for (good, n) in Good::ALL.into_iter().zip(kind.goods_cost()) {
                                                if n > 0 {
                                                    costs.spawn(image(good.icon(), 15.0));
                                                    costs.spawn(text(n.to_string(), 12.0, TEXT_GOLD));
                                                }
                                            }
                                        });
                                });
                            }
                        });
                }
                col.spawn((
                    Node { padding: UiRect::axes(Val::Px(10.0), Val::Px(5.0)), column_gap: Val::Px(3.0), ..default() },
                    Interaction::default(),
                    BackgroundColor(PANEL),
                    BorderRadius::top(Val::Px(12.0)),
                ))
                .with_children(|bar| {
                    let mut entries: Vec<(HudBtn, Icon, &str)> =
                        BuildCategory::ALL.iter().map(|c| (HudBtn::Category(*c), category_icon(*c), c.name())).collect();
                    entries.push((HudBtn::Craft, Icon::Hammer, "Fabriquer"));
                    entries.push((HudBtn::Crew, Icon::Crew, "Equipage"));
                    entries.push((HudBtn::Research, Icon::Science, "Recherche"));
                    entries.push((HudBtn::Expedition, Icon::Compass, "Expedition"));
                    entries.push((HudBtn::Alert, Icon::Siren, "Alerte"));
                    for (btn, icon, label) in entries {
                        bar.spawn((
                            Button,
                            btn,
                            Node {
                                width: Val::Px(73.0),
                                padding: UiRect::vertical(Val::Px(5.0)),
                                flex_direction: FlexDirection::Column,
                                align_items: AlignItems::Center,
                                row_gap: Val::Px(3.0),
                                ..default()
                            },
                            BackgroundColor(Color::NONE),
                            BorderRadius::all(Val::Px(7.0)),
                        ))
                        .with_children(|b| {
                            b.spawn(image(icon, 28.0));
                            b.spawn(text(label, 12.0, TEXT_MAIN));
                        });
                    }
                });
            });
        });
}

fn category_icon(category: BuildCategory) -> Icon {
    match category {
        BuildCategory::Camp => Icon::House,
        BuildCategory::Energy => Icon::Bolt,
        BuildCategory::Supplies => Icon::Sprout,
        BuildCategory::Production => Icon::Gear,
        BuildCategory::Defense => Icon::Target,
    }
}

fn hide_hud(mut q: Query<&mut Visibility, Or<(With<HudRoot>, With<WorldLabel>)>>) {
    for mut v in &mut q {
        *v = Visibility::Hidden;
    }
}

fn show_hud(mut q: Query<&mut Visibility, With<HudRoot>>) {
    for mut v in &mut q {
        *v = Visibility::Visible;
    }
}

/// Crée le portrait et l'étiquette de chaque nouveau colon.
fn populate_crew(
    mut commands: Commands,
    icons: Res<Icons>,
    row_q: Query<Entity, With<CrewRow>>,
    existing: Query<&CrewPortrait>,
    colonists: Query<(Entity, &Colonist)>,
    mut sel: ResMut<Selection>,
) {
    let Ok(row) = row_q.get_single() else { return };
    for (i, (ent, col)) in colonists.iter().enumerate() {
        if existing.iter().any(|p| p.0 == ent) {
            continue;
        }
        if i == 0 && sel.selected.is_none() {
            sel.selected = Some(SelectedKind::Colonist(ent));
        }
        let first_name = short_name(col.name);
        let card = commands
            .spawn((
                CrewUi,
                Node {
                    width: Val::Px(84.0),
                    flex_direction: FlexDirection::Column,
                    align_items: AlignItems::Center,
                    row_gap: Val::Px(2.0),
                    ..default()
                },
            ))
            .with_children(|c| {
                c.spawn((
                    Button,
                    CrewPortrait(ent),
                    ImageNode::new(icons.portraits[col.face % icons.portraits.len()].clone()),
                    Node { width: Val::Px(66.0), height: Val::Px(66.0), border: UiRect::all(Val::Px(2.0)), ..default() },
                    BorderColor(Color::NONE),
                    BorderRadius::all(Val::Px(5.0)),
                ));
                c.spawn((
                    Node { width: Val::Px(66.0), height: Val::Px(5.0), ..default() },
                    BackgroundColor(Color::srgba(0.0, 0.0, 0.0, 0.65)),
                ))
                .with_children(|bar| {
                    bar.spawn((
                        CrewHealthBar(ent),
                        Node { width: Val::Percent(100.0), height: Val::Percent(100.0), ..default() },
                        BackgroundColor(Color::srgb(0.35, 0.78, 0.36)),
                    ));
                });
                c.spawn((
                    Node {
                        padding: UiRect::axes(Val::Px(5.0), Val::Px(2.0)),
                        flex_direction: FlexDirection::Column,
                        align_items: AlignItems::Center,
                        ..default()
                    },
                    BackgroundColor(Color::srgba(0.06, 0.05, 0.04, 0.62)),
                    BorderRadius::all(Val::Px(4.0)),
                ))
                .with_children(|t| {
                    t.spawn((text(first_name, 12.5, TEXT_MAIN), TextLayout::new_with_no_wrap()));
                    t.spawn((CrewStatusText(ent), text("", 10.0, TEXT_MUTED), TextLayout::new_with_no_wrap()));
                });
            })
            .id();
        commands.entity(row).add_child(card);

        // Étiquette flottante au-dessus du colon
        commands
            .spawn((
                CrewUi,
                WorldLabel(ent),
                GlobalZIndex(-1),
                Visibility::Hidden,
                Node {
                    position_type: PositionType::Absolute,
                    width: Val::Px(120.0),
                    flex_direction: FlexDirection::Column,
                    align_items: AlignItems::Center,
                    row_gap: Val::Px(2.0),
                    ..default()
                },
            ))
            .with_children(|l| {
                l.spawn((
                    Node { padding: UiRect::axes(Val::Px(6.0), Val::Px(2.0)), ..default() },
                    BackgroundColor(Color::srgba(0.05, 0.04, 0.03, 0.58)),
                    BorderRadius::all(Val::Px(4.0)),
                ))
                .with_children(|t| {
                    t.spawn((
                        WorldLabelText(ent),
                        text(first_name, 11.5, Color::WHITE),
                        TextLayout::new(JustifyText::Center, LineBreak::NoWrap),
                    ));
                });
                l.spawn((
                    Node { width: Val::Px(64.0), height: Val::Px(4.0), ..default() },
                    BackgroundColor(Color::srgba(0.0, 0.0, 0.0, 0.6)),
                ))
                .with_children(|bar| {
                    bar.spawn((
                        WorldLabelBar(ent),
                        Node { width: Val::Percent(0.0), height: Val::Percent(100.0), ..default() },
                        BackgroundColor(Color::WHITE),
                    ));
                });
            });
    }
}

/// « Ayla Varn » devient « Ayla », mais « Dr. Senn » reste entier.
pub fn short_name(name: &str) -> &str {
    if name.starts_with("Dr.") { name } else { name.split(' ').next().unwrap_or(name) }
}

fn set_text(t: &mut Mut<Text>, value: String) {
    if t.0 != value {
        t.0 = value;
    }
}

fn update_crew(
    sel: Res<Selection>,
    colonists: Query<&Colonist>,
    mut portraits: Query<(&CrewPortrait, &Interaction, &mut BorderColor, &mut ImageNode)>,
    mut bars: Query<(&CrewHealthBar, &mut Node, &mut BackgroundColor)>,
    mut statuses: Query<(&CrewStatusText, &mut Text)>,
) {
    for (p, inter, mut border, mut img) in &mut portraits {
        let Ok(c) = colonists.get(p.0) else { continue };
        let color = if sel.selected == Some(SelectedKind::Colonist(p.0)) {
            CYAN
        } else if *inter != Interaction::None {
            BORDER_AMBER
        } else if c.is_alive() && (c.body.needs_care() || c.deprived) {
            Color::srgb(0.90, 0.22, 0.16)
        } else {
            Color::srgba(0.0, 0.0, 0.0, 0.7)
        };
        border.set_if_neq(BorderColor(color));
        let tint = if c.is_alive() { Color::WHITE } else { Color::srgb(0.28, 0.28, 0.30) };
        if img.color != tint {
            img.color = tint;
        }
    }
    for (b, mut node, mut bg) in &mut bars {
        let Ok(c) = colonists.get(b.0) else { continue };
        let width = Val::Percent(c.health.round());
        if node.width != width {
            node.width = width;
        }
        bg.set_if_neq(BackgroundColor(if c.health > 60.0 {
            Color::srgb(0.35, 0.78, 0.36)
        } else if c.health > 30.0 {
            Color::srgb(0.93, 0.68, 0.22)
        } else {
            Color::srgb(0.88, 0.24, 0.18)
        }));
    }
    for (s, mut t) in &mut statuses {
        if let Ok(c) = colonists.get(s.0) {
            set_text(&mut t, c.status.into());
        }
    }
}

/// Place les étiquettes au-dessus de chaque colon visible à l'écran.
fn update_world_labels(
    cams: Query<(&Camera, &GlobalTransform), With<RtsCamera>>,
    colonists: Query<(&Colonist, &GlobalTransform)>,
    mut labels: Query<(&WorldLabel, &mut Node, &mut Visibility), Without<WorldLabelBar>>,
    mut texts: Query<(&WorldLabelText, &mut Text)>,
    mut bars: Query<(&WorldLabelBar, &mut Node)>,
) {
    let Ok((cam, cam_tr)) = cams.get_single() else { return };
    let mut placed: Vec<Vec2> = Vec::new();
    for (label, mut node, mut vis) in &mut labels {
        let screen = colonists
            .get(label.0)
            .ok()
            .filter(|(c, _)| c.is_present())
            .and_then(|(_, tr)| cam.world_to_viewport(cam_tr, tr.translation() + Vec3::Y * 2.6).ok());
        if let Some(mut p) = screen {
            // Colons groupés : les étiquettes s'empilent au lieu de se recouvrir
            while let Some(other) = placed.iter().find(|o| (o.x - p.x).abs() < 84.0 && (o.y - p.y).abs() < 40.0) {
                p.y = other.y - 41.0;
            }
            placed.push(p);
            node.left = Val::Px((p.x - 60.0).round());
            node.top = Val::Px((p.y - 34.0).round());
            vis.set_if_neq(Visibility::Visible);
        } else {
            vis.set_if_neq(Visibility::Hidden);
        }
    }
    for (label, mut t) in &mut texts {
        if let Ok((c, _)) = colonists.get(label.0) {
            set_text(&mut t, format!("{}\n{}", short_name(c.name), c.status));
        }
    }
    for (bar, mut node) in &mut bars {
        if let Ok((c, _)) = colonists.get(bar.0) {
            node.width = Val::Percent((c.progress * 100.0).clamp(0.0, 100.0).round());
        }
    }
}

fn is_danger(log: &str) -> bool {
    ["ASSAUT", "ATTAQUE", "CANICULE", "METEORITES", "Coup de chaleur", "EVEIL", "BALISE", "ALERTE ACTIVEE", "mort(e)", "effondre", "Coupure", "manque", "blesse", "Court-circuit", "Eruption", "Tempete", "craquer", "CRISE"]
        .iter()
        .any(|w| log.contains(w))
}

fn update_hud_text(
    state: Res<ColonyState>,
    sel: Res<Selection>,
    build_btns: Query<(&Interaction, &BuildBtn)>,
    mut texts: Query<(&HudText, &mut Text, &mut TextColor)>,
    mut strips: Query<(&LogStrip, &mut Node, &mut BackgroundColor)>,
) {
    let hovered = build_btns.iter().find(|(i, _)| **i != Interaction::None).map(|(_, b)| b.0);
    for (kind, mut t, mut color) in &mut texts {
        let stock = |v: f32| (format!("{v:.0}"), if v >= state.storage_cap { TEXT_GOLD } else { TEXT_MAIN });
        let (value, col) = match *kind {
            HudText::Clock => {
                let mode = if state.paused { "  PAUSE" } else { "" };
                (format!("Jour {}  {:02}h{mode}", state.day, state.hour as u32), TEXT_MAIN)
            }
            HudText::Weather => {
                let (label, c) = match state.weather {
                    Weather::Clear => ("Ciel degage", TEXT_MUTED),
                    Weather::Storm => ("Tempete de sable", Color::srgb(0.95, 0.66, 0.34)),
                    Weather::Flare => ("Eruption solaire", Color::srgb(0.98, 0.42, 0.28)),
                };
                match state.meteors.label().or_else(|| state.heat_wave.label()) {
                    Some(hot) => (format!("{:.0}C - {hot}", state.temp_c), Color::srgb(0.98, 0.42, 0.28)),
                    None => (format!("{:.0}C exterieur - {label}", state.temp_c), c),
                }
            }
            HudText::Power => {
                let c = if state.grid_ok { TEXT_MAIN } else { Color::srgb(0.98, 0.42, 0.28) };
                let stored = if state.power_capacity > 0.0 {
                    format!("   Batteries {:.0}/{:.0} Wh", state.power_stored, state.power_capacity)
                } else {
                    String::new()
                };
                (format!("+{:.0} / -{:.0} W{stored}", state.power_gen, state.power_use), c)
            }
            HudText::Monoliths => {
                (format!("Monolithes {}/3", state.monoliths_active), CYAN)
            }
            HudText::Attack => match state.attack.announced_in() {
                Some(hours) => (format!("ATTAQUE dans {:.0}h", hours.ceil()), Color::srgb(0.98, 0.42, 0.28)),
                None => ("Aucune attaque en vue".into(), LIFE),
            },
            HudText::Noise => (format!("Bruit du camp : {}", noise_label(state.resonance)), TEXT_MUTED),
            HudText::Objective => (state.current_objective(), TEXT_GOLD),
            HudText::Hint => {
                let hint = if let Some((k, tech)) = hovered.and_then(|k| Tech::for_building(k).filter(|_| !state.research.allows(k)).map(|t| (k, t))) {
                    format!("{} : a debloquer avec la recherche \"{}\"", k.name(), tech.name())
                } else if let Some(k) = hovered {
                    format!("{} : {}", k.name(), k.desc())
                } else if let Some(k) = sel.build_mode.filter(|k| k.is_barrier()) {
                    format!("{} : clic gauche pour poser, R pour tourner, clic droit pour finir", k.name())
                } else if let Some(k) = sel.build_mode {
                    format!("{} : clic gauche au sol pour placer, clic droit pour annuler", k.name())
                } else {
                    "Glisser : camera   Droit + glisser : pivoter   Molette : zoom   Clic droit : ordre   R : controler".into()
                };
                (hint, TEXT_MAIN)
            }
            HudText::Resource(icon) => match icon {
                Icon::Scrap => stock(state.scrap),
                Icon::Stone => stock(state.stone),
                Icon::Crystal => stock(state.crystal),
                Icon::Water => stock(state.water),
                Icon::Food => stock(state.food),
                Icon::Meat => stock(state.meat),
                Icon::Meal => (state.pantry.total().to_string(), TEXT_MAIN),
                Icon::Medkit => (state.meds.to_string(), TEXT_MAIN),
                Icon::Alloy => (state.goods.get(Good::Alloy).to_string(), TEXT_MAIN),
                Icon::Component => (state.goods.get(Good::Component).to_string(), TEXT_MAIN),
                Icon::Cpu => (state.goods.get(Good::Cpu).to_string(), TEXT_MAIN),
                _ => (format!("{:.0}", state.science), TEXT_MAIN),
            },
            HudText::Log(i) => (state.logs.get(i).cloned().unwrap_or_default(), if i == 0 { TEXT_MAIN } else { TEXT_MUTED }),
        };
        set_text(&mut t, value);
        if color.0 != col {
            color.0 = col;
        }
    }
    for (strip, mut node, mut bg) in &mut strips {
        let log = state.logs.get(strip.0);
        let display = if log.is_some() { Display::Flex } else { Display::None };
        if node.display != display {
            node.display = display;
        }
        bg.set_if_neq(BackgroundColor(if log.is_some_and(|l| is_danger(l)) { DANGER } else { PANEL }));
    }
}

#[allow(clippy::type_complexity)]
fn update_selection_panel(
    state: Res<ColonyState>,
    sel: Res<Selection>,
    world_q: (
        Query<&Colonist>,
        Query<(&Building, Option<&Field>)>,
        Query<&ResourceNode>,
        Query<&AlienNest>,
        Query<&Monolith>,
        Query<&PeacefulAnimal>,
    ),
    mut info_q: Query<&mut Text, (With<InfoText>, Without<ContextActionText>)>,
    mut act_q: Query<&mut Text, (With<ContextActionText>, Without<InfoText>)>,
    mut nodes_q: Query<
        (&mut Node, Has<SelectionPanel>, Has<ContextActionBtn>, Has<SetPostBtn>),
        Or<(With<SelectionPanel>, With<ContextActionBtn>, With<SetPostBtn>, With<HealBtn>)>,
    >,
) {
    let (colonists, buildings, nodes, nests, monoliths, animals) = world_q;
    let mut info = String::new();
    let mut show_action: Option<&str> = None;
    let mut show_post = false;
    let mut show_heal = false;

    match sel.selected {
        Some(SelectedKind::Colonist(e)) => {
            if let Ok(c) = colonists.get(e) {
                let order_lbl = match c.order {
                    ColonistOrder::Auto if c.drafted => "MANUEL, il attend vos ordres",
                    ColonistOrder::Auto => "AUTO, il choisit son travail",
                    ColonistOrder::MoveTo(_) => "Deplacement ordonne",
                    ColonistOrder::Work(..) => "MANUEL, travail ordonne",
                    ColonistOrder::Sleep => "MANUEL, dort sur votre ordre",
                    ColonistOrder::Harvest(_) => "Recolte ciblee",
                    ColonistOrder::AttackNest(_) => "Assaut sur nid",
                    ColonistOrder::ActivateMonolith(_) => "Activation monolithe",
                };
                let inj_lbl = if c.body.needs_care() { " [A SOIGNER]" } else { "" };
                let skills: Vec<_> = Skill::ALL.iter().map(|s| format!("{} {}", s.name(), c.skills.level(*s))).collect();
                let tastes: String = [(Interest::Likes, "Aime"), (Interest::Dislikes, "N'aime pas"), (Interest::Incapable, "Incapable")]
                    .into_iter()
                    .filter_map(|(kind, label)| {
                        let names: Vec<_> = Skill::ALL.iter().filter(|s| c.skills.interest(**s) == kind).map(|s| s.name()).collect();
                        (!names.is_empty()).then(|| format!("\n{label} : {}", names.join(", ")))
                    })
                    .collect();
                let traits: Vec<_> = c.traits.iter().map(|t| format!("{} ({})", t.name(), t.desc())).collect();
                info = format!(
                    "COLON : {} ({}){}\nStatut : {}\nMode : {}\nSante: {:.0}% | Eau: {:.0}% | Faim: {:.0}%\nRepos: {:.0}% | Moral: {:.0}%\nCorps : {}\nArme : {} | Armure : {}\n\n{}{}\n\n{}\n\nClic droit sur le sol, une ressource, un animal, un chantier, un batiment ou un blesse : il y va, puis attend vos ordres",
                    c.name, c.role, inj_lbl, c.status, order_lbl, c.health, c.water, c.food, c.rest, c.morale, c.body.report(),
                    c.weapon.name(), c.armor.name(), skills.join(" | "), tastes, traits.join("\n")
                );
                show_action = c.is_present().then_some(match (c.drafted, c.order) {
                    (true, _) => "Rendre autonome (R)",
                    (_, ColonistOrder::Auto) => "Prendre le controle (R)",
                    _ => "Annuler l'ordre",
                });
                show_post = c.is_present();
                show_heal = c.is_present() && !c.body.asked && (c.body.is_ill() || c.health < 95.0);
            }
        }
        Some(SelectedKind::Building(e)) => {
            if let Ok((b, field)) = buildings.get(e) {
                info = format!(
                    "BATIMENT : {}\n{}\nEtat : {}\nPV : {:.0} / {:.0} ({:.0}%)\nEfficacite : {:.0}% | Surchauffe : {:.0}%",
                    b.kind.name(), b.kind.desc(), b.state_label(),
                    b.hp, b.max_hp, b.hp_ratio() * 100.0, b.efficiency() * 100.0, b.heat
                );
                if b.kind == BuildingType::Room {
                    let owner = colonists.iter().find(|c| c.room == Some(e)).map_or("personne", |c| c.name);
                    info.push_str(&format!("\nOccupant : {owner}"));
                }
                match b.kind {
                    BuildingType::Depot => info.push_str(&format!("\nStock maximum : {:.0} par ressource", state.storage_cap)),
                    BuildingType::Battery => info.push_str(&format!("\nReseau : {:.0} / {:.0} Wh stockes", state.power_stored, state.power_capacity)),
                    _ => {}
                }
                if let Some(field) = field.filter(|_| b.status == BuildStatus::Built) {
                    info.push_str(&field.describe());
                }
                show_action = Some(if b.status == BuildStatus::Ruined { "Deblayer (recupere 30%)" } else { "Simuler un impact" });
            }
        }
        Some(SelectedKind::Resource(e)) => {
            if let Ok(rn) = nodes.get(e) {
                info = format!(
                    "RESSOURCE : {}\nQuantite restante : {:.0}\nMarque pour recolte : {}\n\nAstuce : selectionnez un colon et faites clic droit ici pour recolter immediatement.",
                    rn.kind.label(&state.research), rn.amount, if rn.marked { "Oui" } else { "Non" }
                );
                show_action = Some(if rn.marked { "Annuler recolte" } else { "Marquer recolte" });
            }
        }
        Some(SelectedKind::Nest(e)) => {
            if let Ok(n) = nests.get(e) {
                info = format!(
                    "NID CRISTALLIN HOSTILE\nPV : {:.0} / {:.0}\nStatut : {}\n\nSelectionnez un colon et faites clic droit sur ce nid pour l'attaquer et reduire la menace.",
                    n.hp, n.max_hp, if n.alive { "Actif" } else { "Detruit" }
                );
            }
        }
        Some(SelectedKind::Monolith(e)) => {
            if let Ok(m) = monoliths.get(e) {
                info = format!(
                    "{}\nProgression : {:.0}%\nStatut : {}\n\nSelectionnez un colon et faites clic droit sur ce monolithe pour l'activer.",
                    m.name, m.progress * 100.0, if m.active { "ACTIF" } else { "En veille" }
                );
            }
        }
        Some(SelectedKind::Animal(e)) => {
            if let Ok(a) = animals.get(e) {
                info = format!(
                    "FAUNE PACIFIQUE : {}\nStatut : {}\n\nApprivoise, il reste pres de la base et produit des rations en continu. Chasse, il donne de la viande.\n{}",
                    state.research.name_of(a.species),
                    if a.tamed { "Apprivoise (camp)" } else { "Sauvage" },
                    if state.research.knows(a.species) { a.species.finding() } else { "Espece inconnue : a apprivoiser ou a chasser, puis a etudier au Bureau de recherche." }
                );
                if !a.tamed {
                    show_action = Some("Apprivoiser (6 Rations)");
                }
            }
        }
        None => {}
    }

    let show_panel = !info.is_empty();
    if let Ok(mut t) = info_q.get_single_mut() {
        set_text(&mut t, info);
    }
    if let (Some(label), Ok(mut t)) = (show_action, act_q.get_single_mut()) {
        set_text(&mut t, label.into());
    }
    for (mut node, is_panel, is_action, is_post) in &mut nodes_q {
        let visible = if is_panel {
            show_panel
        } else if is_action {
            show_action.is_some()
        } else if is_post {
            show_post
        } else {
            show_heal
        };
        let display = if visible { Display::Flex } else { Display::None };
        if node.display != display {
            node.display = display;
        }
    }
}

fn update_build_menu(
    state: Res<ColonyState>,
    sel: Res<Selection>,
    mut rows: Query<(&CategoryRow, &mut Node)>,
    mut builds: Query<(&BuildBtn, &Interaction, &mut BackgroundColor), Without<HudBtn>>,
    mut btns: Query<(&HudBtn, &Interaction, &mut BackgroundColor), Without<BuildBtn>>,
    mut locks: Query<(&LockLabel, &mut Node), Without<CategoryRow>>,
) {
    for (lock, mut node) in &mut locks {
        let display = if state.research.allows(lock.0) { Display::None } else { Display::Flex };
        if node.display != display {
            node.display = display;
        }
    }
    for (row, mut node) in &mut rows {
        let display = if sel.open_category == Some(row.0) { Display::Flex } else { Display::None };
        if node.display != display {
            node.display = display;
        }
    }
    for (b, inter, mut bg) in &mut builds {
        bg.set_if_neq(BackgroundColor(if sel.build_mode == Some(b.0) {
            BG_ACCENT
        } else if !state.research.allows(b.0) {
            Color::srgba(0.10, 0.10, 0.11, 0.72)
        } else if !state.can_build(b.0) {
            Color::srgba(0.30, 0.10, 0.08, 0.72)
        } else if *inter != Interaction::None {
            BG_BTN_HOVER
        } else {
            Color::srgba(0.12, 0.10, 0.08, 0.92)
        }));
    }
    for (b, inter, mut bg) in &mut btns {
        let active = match b {
            HudBtn::Speed(0) => state.paused,
            HudBtn::Speed(n) => !state.paused && state.speed == *n as f32,
            HudBtn::Category(c) => sel.open_category == Some(*c),
            HudBtn::Craft => sel.crafting_open,
            HudBtn::Crew => sel.crew_open,
            HudBtn::Research => sel.research_open,
            HudBtn::Expedition => sel.expedition_open,
            HudBtn::Alert => state.alert,
            HudBtn::Menu => false,
        };
        bg.set_if_neq(BackgroundColor(match b {
            HudBtn::Alert if active => Color::srgb(0.92, 0.18, 0.10),
            HudBtn::Alert => Color::srgb(0.46, 0.12, 0.09),
            _ if active => Color::srgb(0.56, 0.30, 0.12),
            _ if *inter != Interaction::None => BG_BTN_HOVER,
            HudBtn::Speed(_) | HudBtn::Menu => BG_BTN,
            _ => Color::NONE,
        }));
    }
}

fn handle_hud_buttons(
    mut state: ResMut<ColonyState>,
    mut sel: ResMut<Selection>,
    mut next: ResMut<NextState<AppScreen>>,
    builds: Query<(&Interaction, &BuildBtn), Changed<Interaction>>,
    btns: Query<(&Interaction, &HudBtn), Changed<Interaction>>,
) {
    for (inter, b) in &builds {
        if *inter == Interaction::Pressed {
            if let Some(tech) = Tech::for_building(b.0).filter(|_| !state.research.allows(b.0)) {
                state.log(format!("{} : etudiez d'abord \"{}\" au Bureau de recherche.", b.0.name(), tech.name()));
                sel.build_mode = None;
                continue;
            }
            sel.build_mode = if sel.build_mode == Some(b.0) { None } else { Some(b.0) };
        }
    }
    for (inter, b) in &btns {
        if *inter != Interaction::Pressed {
            continue;
        }
        match *b {
            HudBtn::Speed(0) => state.paused = !state.paused,
            HudBtn::Speed(n) => {
                state.paused = false;
                state.speed = n as f32;
            }
            HudBtn::Category(c) => {
                sel.build_mode = None;
                sel.open_category = if sel.open_category == Some(c) { None } else { Some(c) };
            }
            // Ces fenêtres occupent la même place : ouvrir l'une ferme les autres
            HudBtn::Craft => {
                sel.crafting_open = !sel.crafting_open;
                (sel.crew_open, sel.research_open, sel.expedition_open) = (false, false, false);
            }
            HudBtn::Crew => {
                sel.crew_open = !sel.crew_open;
                (sel.crafting_open, sel.research_open, sel.expedition_open) = (false, false, false);
            }
            HudBtn::Research => {
                sel.research_open = !sel.research_open;
                (sel.crafting_open, sel.crew_open, sel.expedition_open) = (false, false, false);
            }
            HudBtn::Expedition => {
                sel.expedition_open = !sel.expedition_open;
                (sel.crafting_open, sel.crew_open, sel.research_open) = (false, false, false);
            }
            HudBtn::Alert => {
                state.alert = !state.alert;
                let msg = if state.alert { "ALERTE ACTIVEE : l'equipage rejoint ses postes !" } else { "Fin d'alerte." };
                state.log(msg);
            }
            HudBtn::Menu => next.set(AppScreen::Paused),
        }
    }
}

fn handle_crew_clicks(
    mut sel: ResMut<Selection>,
    mut cam_q: Query<&mut RtsCamera>,
    colonists: Query<&Transform, With<Colonist>>,
    cards: Query<(&Interaction, &CrewPortrait), Changed<Interaction>>,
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

/// Une entité disparue (gisement épuisé, ruine déblayée) ne doit pas rester affichée.
fn clear_dangling_selection(mut sel: ResMut<Selection>, entities: Query<()>) {
    let entity = match sel.selected {
        Some(
            SelectedKind::Colonist(e) | SelectedKind::Building(e) | SelectedKind::Resource(e)
            | SelectedKind::Nest(e) | SelectedKind::Monolith(e) | SelectedKind::Animal(e),
        ) => e,
        None => return,
    };
    if !entities.contains(entity) {
        sel.selected = None;
    }
}

fn handle_context_actions(
    mut commands: Commands,
    sel: Res<Selection>,
    mut state: ResMut<ColonyState>,
    mut dmg_ev: EventWriter<DamageBuildingEvent>,
    mut colonists: Query<(&mut Colonist, &Transform)>,
    buildings: Query<(&Building, &Transform)>,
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
                    if c.drafted || c.order == ColonistOrder::Auto {
                        let told = c.toggle_control();
                        state.log(told);
                    } else {
                        c.order = ColonistOrder::Auto;
                        state.log(format!("Ordre annule : {} choisit de nouveau son travail.", c.name));
                    }
                }
            }
            Some(SelectedKind::Building(e)) => {
                if let Ok((b, tr)) = buildings.get(e) {
                    if b.status == BuildStatus::Ruined {
                        let (scrap, stone, crystal, _) = b.kind.cost();
                        state.scrap += scrap * 0.3;
                        state.stone += stone * 0.3;
                        state.crystal += crystal * 0.3;
                        for (good, n) in Good::ALL.into_iter().zip(b.kind.goods_cost()) {
                            state.goods.add(good, n * 3 / 10);
                        }
                        state.log(format!("Ruines deblayees : {}.", b.kind.name()));
                        commands.entity(e).despawn_recursive();
                        continue;
                    }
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
                        a.hunted = false;
                        let name = state.research.name_of(a.species);
                        state.log(format!("{name} apprivoise ! Il rejoint le camp."));
                        state.collect_sample(a.species);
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
            if let Ok((mut c, _)) = colonists.get_mut(e) {
                c.body.asked = true;
                c.drafted = false;
                c.order = ColonistOrder::Auto;
                let name = c.name;
                state.log(format!("{name} va au lit et attend un soigneur."));
                if state.meds == 0 {
                    state.log("Aucun Kit medical : fabriquez-en a l'Atelier, ou construisez une Infirmerie.");
                }
            }
        }
    }
}
