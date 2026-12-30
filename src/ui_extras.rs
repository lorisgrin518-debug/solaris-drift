use bevy::prelude::*;
use bevy::ui::FocusPolicy;

use crate::buildings::Building;
use crate::colonists::Colonist;
use crate::state::{
    ActiveDilemma, AppScreen, ArmorKind, BuildingType, ColonyState, SelectedKind, Selection, TriggerRaidEvent,
    WeaponKind,
};

pub struct UiExtrasPlugin;

impl Plugin for UiExtrasPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(Startup, (setup_crafting_panel, setup_dilemma_modal))
            .add_systems(
                Update,
                (handle_craft_buttons, handle_dilemma_buttons).run_if(in_state(AppScreen::Playing)),
            )
            // Actifs sur tous les écrans pour se masquer au retour au menu principal
            .add_systems(Update, (sync_crafting_panel, sync_dilemma_modal));
    }
}

#[derive(Component)]
struct CraftingPanelRoot;
#[derive(Component)]
enum CraftAction {
    CookMeals,
    CraftMedkit,
    ForgePlasma,
    ForgeArmor,
    Close,
}

impl CraftAction {
    fn required_building(&self) -> Option<BuildingType> {
        match self {
            Self::CookMeals => Some(BuildingType::Kitchen),
            Self::CraftMedkit | Self::ForgePlasma | Self::ForgeArmor => Some(BuildingType::Workshop),
            Self::Close => None,
        }
    }
}

#[derive(Component)]
struct DilemmaModalRoot;
#[derive(Component)]
struct DilemmaTitleText;
#[derive(Component)]
struct DilemmaDescText;
#[derive(Component)]
struct DilemmaBtnAText;
#[derive(Component)]
struct DilemmaBtnBText;
#[derive(Component)]
enum DilemmaPick {
    A,
    B,
}

const BG_PANEL: Color = Color::srgba(0.08, 0.05, 0.04, 0.94);
const BG_BTN: Color = Color::srgb(0.24, 0.14, 0.09);
const BG_BTN_HOVER: Color = Color::srgb(0.38, 0.23, 0.14);
const BG_ACCENT: Color = Color::srgb(0.84, 0.46, 0.14);
const BORDER_AMBER: Color = Color::srgba(0.86, 0.54, 0.22, 0.75);
const TEXT_MAIN: Color = Color::srgb(0.97, 0.91, 0.82);
const TEXT_GOLD: Color = Color::srgb(0.98, 0.78, 0.38);

fn setup_crafting_panel(mut commands: Commands) {
    commands
        .spawn((
            CraftingPanelRoot,
            Interaction::default(),
            FocusPolicy::Block,
            Node {
                position_type: PositionType::Absolute,
                top: Val::Px(200.0),
                left: Val::Percent(50.0),
                margin: UiRect::left(Val::Px(-195.0)),
                width: Val::Px(390.0),
                padding: UiRect::all(Val::Px(14.0)),
                flex_direction: FlexDirection::Column,
                row_gap: Val::Px(8.0),
                border: UiRect::all(Val::Px(2.0)),
                display: Display::None,
                ..default()
            },
            BackgroundColor(BG_PANEL),
            BorderColor(BORDER_AMBER),
            BorderRadius::all(Val::Px(10.0)),
            GlobalZIndex(15),
        ))
        .with_children(|panel| {
            panel.spawn((
                Text::new("ATELIER, CUISINE & EQUIPEMENT"),
                TextFont { font_size: 15.0, ..default() },
                TextColor(TEXT_GOLD),
            ));
            panel.spawn((
                Text::new("Repas : Cuisine alimentee. Kits, armes et armures : Atelier alimente."),
                TextFont { font_size: 11.5, ..default() },
                TextColor(TEXT_MAIN),
            ));

            let recipes = [
                ("Cuisiner 2 Repas chauds (8 Rations)", CraftAction::CookMeals),
                ("Fabriquer 1 Kit medical (6F 4C)", CraftAction::CraftMedkit),
                ("Forger Fusil a plasma (16F 10C -> +100% degats)", CraftAction::ForgePlasma),
                ("Forger Armure composite (14F 12R -> -45% degats)", CraftAction::ForgeArmor),
                ("Fermer", CraftAction::Close),
            ];
            for (label, act) in recipes {
                let is_close = matches!(act, CraftAction::Close);
                panel
                    .spawn((
                        Button,
                        act,
                        Node {
                            width: Val::Percent(100.0),
                            padding: UiRect::axes(Val::Px(10.0), Val::Px(8.0)),
                            justify_content: JustifyContent::Center,
                            ..default()
                        },
                        BackgroundColor(if is_close { BG_BTN } else { BG_ACCENT }),
                        BorderRadius::all(Val::Px(6.0)),
                    ))
                    .with_children(|b| {
                        b.spawn((
                            Text::new(label),
                            TextFont { font_size: 12.5, ..default() },
                            TextColor(Color::WHITE),
                        ));
                    });
            }
        });
}

fn sync_crafting_panel(
    screen: Res<State<AppScreen>>,
    sel: Res<Selection>,
    mut q: Query<&mut Node, With<CraftingPanelRoot>>,
) {
    if let Ok(mut n) = q.get_single_mut() {
        n.display = if sel.crafting_open && *screen.get() != AppScreen::MainMenu { Display::Flex } else { Display::None };
    }
}

fn handle_craft_buttons(
    mut state: ResMut<ColonyState>,
    mut sel: ResMut<Selection>,
    mut colonists: Query<(Entity, &mut Colonist)>,
    buildings: Query<&Building>,
    mut btns: Query<(&Interaction, &CraftAction, &mut BackgroundColor), Changed<Interaction>>,
) {
    for (inter, act, mut bg) in &mut btns {
        let is_close = matches!(act, CraftAction::Close);
        match *inter {
            Interaction::Pressed => {
                if let Some(kind) = act.required_building() {
                    if !buildings.iter().any(|b| b.kind == kind && b.efficiency() > 0.0) {
                        state.log(format!("Il faut un batiment {} en etat et alimente.", kind.name()));
                        continue;
                    }
                }
                match act {
                CraftAction::CookMeals => {
                    if state.food >= 8.0 {
                        state.food -= 8.0;
                        state.meals += 2;
                        state.log("Cuisine : +2 Repas chauds prepares.");
                    } else {
                        state.log("Il faut 8 Rations pour cuisiner.");
                    }
                }
                CraftAction::CraftMedkit => {
                    if state.scrap >= 6.0 && state.crystal >= 4.0 {
                        state.scrap -= 6.0;
                        state.crystal -= 4.0;
                        state.meds += 1;
                        state.log("Infirmerie : +1 Kit medical fabrique.");
                    } else {
                        state.log("Ressources insuffisantes (6F, 4C).");
                    }
                }
                CraftAction::ForgePlasma => {
                    if state.scrap >= 16.0 && state.crystal >= 10.0 {
                        let target = match sel.selected {
                            Some(SelectedKind::Colonist(e)) => colonists.get_mut(e).ok(),
                            _ => None,
                        };
                        let mut equipped = None;
                        if let Some((_, mut c)) = target {
                            if c.is_alive() && c.weapon != WeaponKind::PlasmaRifle {
                                c.weapon = WeaponKind::PlasmaRifle;
                                equipped = Some(c.name);
                            }
                        }
                        if equipped.is_none() {
                            if let Some((_, mut c)) = colonists.iter_mut().find(|(_, c)| c.is_alive() && c.weapon != WeaponKind::PlasmaRifle) {
                                c.weapon = WeaponKind::PlasmaRifle;
                                equipped = Some(c.name);
                            }
                        }
                        if let Some(name) = equipped {
                            state.scrap -= 16.0;
                            state.crystal -= 10.0;
                            state.log(format!("{} equipe(e) d'un Fusil a plasma !", name));
                        } else {
                            state.log("Tout l'equipage a deja un Fusil a plasma.");
                        }
                    } else {
                        state.log("Ressources insuffisantes (16F, 10C).");
                    }
                }
                CraftAction::ForgeArmor => {
                    if state.scrap >= 14.0 && state.stone >= 12.0 {
                        let target = match sel.selected {
                            Some(SelectedKind::Colonist(e)) => colonists.get_mut(e).ok(),
                            _ => None,
                        };
                        let mut equipped = None;
                        if let Some((_, mut c)) = target {
                            if c.is_alive() && c.armor != ArmorKind::CompositeArmor {
                                c.armor = ArmorKind::CompositeArmor;
                                equipped = Some(c.name);
                            }
                        }
                        if equipped.is_none() {
                            if let Some((_, mut c)) = colonists.iter_mut().find(|(_, c)| c.is_alive() && c.armor != ArmorKind::CompositeArmor) {
                                c.armor = ArmorKind::CompositeArmor;
                                equipped = Some(c.name);
                            }
                        }
                        if let Some(name) = equipped {
                            state.scrap -= 14.0;
                            state.stone -= 12.0;
                            state.log(format!("{} equipe(e) d'une Armure composite !", name));
                        } else {
                            state.log("Tout l'equipage a deja une Armure composite.");
                        }
                    } else {
                        state.log("Ressources insuffisantes (14F, 12R).");
                    }
                }
                CraftAction::Close => {
                    sel.crafting_open = false;
                }
                }
            }
            Interaction::Hovered => *bg = BackgroundColor(BG_BTN_HOVER),
            Interaction::None => *bg = BackgroundColor(if is_close { BG_BTN } else { BG_ACCENT }),
        }
    }
}

// ==================== MODALE DE DILEMME DYNAMIQUE ====================

fn setup_dilemma_modal(mut commands: Commands) {
    commands
        .spawn((
            DilemmaModalRoot,
            Interaction::default(),
            FocusPolicy::Block,
            Node {
                position_type: PositionType::Absolute,
                width: Val::Percent(100.0),
                height: Val::Percent(100.0),
                justify_content: JustifyContent::Center,
                align_items: AlignItems::Center,
                display: Display::None,
                ..default()
            },
            BackgroundColor(Color::srgba(0.03, 0.02, 0.01, 0.65)),
            GlobalZIndex(22),
        ))
        .with_children(|root| {
            root.spawn((
                Node {
                    width: Val::Px(520.0),
                    padding: UiRect::all(Val::Px(24.0)),
                    flex_direction: FlexDirection::Column,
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
                    Text::new("ALERTE EVENEMENT - DECISION REQUISE"),
                    TextFont { font_size: 12.0, ..default() },
                    TextColor(Color::srgb(0.28, 0.94, 0.92)),
                ));
                card.spawn((
                    DilemmaTitleText,
                    Text::new("Evenement"),
                    TextFont { font_size: 22.0, ..default() },
                    TextColor(TEXT_GOLD),
                ));
                card.spawn((
                    DilemmaDescText,
                    Text::new(""),
                    TextFont { font_size: 13.5, ..default() },
                    TextColor(TEXT_MAIN),
                ));

                card.spawn((
                    Button,
                    DilemmaPick::A,
                    Node {
                        width: Val::Percent(100.0),
                        padding: UiRect::all(Val::Px(12.0)),
                        justify_content: JustifyContent::Center,
                        ..default()
                    },
                    BackgroundColor(BG_ACCENT),
                    BorderRadius::all(Val::Px(8.0)),
                ))
                .with_children(|b| {
                    b.spawn((
                        DilemmaBtnAText,
                        Text::new("Choix A"),
                        TextFont { font_size: 13.0, ..default() },
                        TextColor(Color::WHITE),
                    ));
                });

                card.spawn((
                    Button,
                    DilemmaPick::B,
                    Node {
                        width: Val::Percent(100.0),
                        padding: UiRect::all(Val::Px(12.0)),
                        justify_content: JustifyContent::Center,
                        border: UiRect::all(Val::Px(1.0)),
                        ..default()
                    },
                    BackgroundColor(BG_BTN),
                    BorderColor(BORDER_AMBER),
                    BorderRadius::all(Val::Px(8.0)),
                ))
                .with_children(|b| {
                    b.spawn((
                        DilemmaBtnBText,
                        Text::new("Choix B"),
                        TextFont { font_size: 13.0, ..default() },
                        TextColor(TEXT_MAIN),
                    ));
                });
            });
        });
}

fn sync_dilemma_modal(
    screen: Res<State<AppScreen>>,
    dilemma: Res<ActiveDilemma>,
    mut root_q: Query<&mut Node, With<DilemmaModalRoot>>,
    mut title_q: Query<&mut Text, (With<DilemmaTitleText>, Without<DilemmaDescText>, Without<DilemmaBtnAText>, Without<DilemmaBtnBText>)>,
    mut desc_q: Query<&mut Text, (With<DilemmaDescText>, Without<DilemmaTitleText>, Without<DilemmaBtnAText>, Without<DilemmaBtnBText>)>,
    mut a_q: Query<&mut Text, (With<DilemmaBtnAText>, Without<DilemmaTitleText>, Without<DilemmaDescText>, Without<DilemmaBtnBText>)>,
    mut b_q: Query<&mut Text, (With<DilemmaBtnBText>, Without<DilemmaTitleText>, Without<DilemmaDescText>, Without<DilemmaBtnAText>)>,
) {
    let Ok(mut node) = root_q.get_single_mut() else { return };
    let visible = *screen.get() != AppScreen::MainMenu;
    if let Some(d) = dilemma.current.as_ref().filter(|_| visible) {
        node.display = Display::Flex;
        if let Ok(mut t) = title_q.get_single_mut() { t.0 = d.title.into(); }
        if let Ok(mut t) = desc_q.get_single_mut() { t.0 = d.desc.into(); }
        if let Ok(mut t) = a_q.get_single_mut() { t.0 = d.option_a.into(); }
        if let Ok(mut t) = b_q.get_single_mut() { t.0 = d.option_b.into(); }
    } else {
        node.display = Display::None;
    }
}

fn handle_dilemma_buttons(
    mut state: ResMut<ColonyState>,
    mut dilemma: ResMut<ActiveDilemma>,
    mut raid_ev: EventWriter<TriggerRaidEvent>,
    mut btns: Query<(&Interaction, &DilemmaPick, &mut BackgroundColor), Changed<Interaction>>,
) {
    for (inter, pick, mut bg) in &mut btns {
        let is_a = matches!(pick, DilemmaPick::A);
        match *inter {
            Interaction::Pressed => {
                if let Some(d) = dilemma.current.take() {
                    match (d.id, pick) {
                        (0, DilemmaPick::A) => {
                            state.crystal += 22.0;
                            state.scrap += 12.0;
                            state.resonance = (state.resonance + 18.0).min(100.0);
                            state.log("Meteorites recoltees : +22 Cristal, +12 Ferraille.");
                        }
                        (0, DilemmaPick::B) => {
                            state.resonance = (state.resonance - 10.0).max(0.0);
                            state.food += 10.0;
                            state.log("Camp abrite : -10% Resonance, +10 Rations.");
                        }
                        (1, DilemmaPick::A) => {
                            state.scrap += 25.0;
                            state.meds += 2;
                            state.meals += 3;
                            raid_ev.send(TriggerRaidEvent { size: 4, label: "BALISE ORBITALE".into() });
                            state.log("Capsule pillee : +25F, +2 Kits, +3 Repas - ASSAUT!");
                        }
                        (1, DilemmaPick::B) => {
                            state.science += 35.0;
                            state.crystal += 12.0;
                            state.log("Balise scannee : +35 Science, +12 Cristal.");
                        }
                        (2, DilemmaPick::A) => {
                            state.crystal += 18.0;
                            state.science += 25.0;
                            state.resonance = (state.resonance + 14.0).min(100.0);
                            state.log("Surcharge captee : +18 Cristal, +25 Science.");
                        }
                        (2, DilemmaPick::B) => {
                            state.water += 18.0;
                            state.resonance = (state.resonance - 8.0).max(0.0);
                            state.log("Condenseurs proteges : +18 Eau, -8% Resonance.");
                        }
                        (_, DilemmaPick::A) => {
                            state.water = (state.water - 10.0).max(0.0);
                            state.food += 22.0;
                            state.meals += 2;
                            state.science += 15.0;
                            state.log("Echange avec le troupeau : +22 Rations, +2 Repas, +15 Sci.");
                        }
                        (_, DilemmaPick::B) => {
                            state.science += 12.0;
                            state.crystal += 8.0;
                            state.log("Observation du troupeau : +12 Science, +8 Cristal.");
                        }
                    }
                    state.paused = false;
                }
            }
            Interaction::Hovered => *bg = BackgroundColor(BG_BTN_HOVER),
            Interaction::None => *bg = BackgroundColor(if is_a { BG_ACCENT } else { BG_BTN }),
        }
    }
}
