use bevy::prelude::*;

use crate::buildings::Building;
use crate::state::{BuildingType, ColonyState, Selection, Weather};

pub struct UiPlugin;

impl Plugin for UiPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(Startup, setup_hud)
            .add_systems(Update, (update_hud_text, handle_hud_buttons));
    }
}

#[derive(Component)]
struct TopBarText;
#[derive(Component)]
struct ResonanceText;
#[derive(Component)]
struct LogText;
#[derive(Component)]
struct InfoText;
#[derive(Component)]
struct BuildBtn(BuildingType);
#[derive(Component)]
struct AlertBtn;

fn setup_hud(mut commands: Commands) {
    let panel_bg = BackgroundColor(Color::srgba(0.09, 0.05, 0.04, 0.85));
    let btn_bg = BackgroundColor(Color::srgb(0.24, 0.14, 0.09));

    // Barre supérieure : ressources + énergie + temps + météo
    commands
        .spawn((
            Node {
                position_type: PositionType::Absolute,
                top: Val::Px(10.0),
                left: Val::Px(10.0),
                right: Val::Px(10.0),
                padding: UiRect::axes(Val::Px(14.0), Val::Px(8.0)),
                justify_content: JustifyContent::SpaceBetween,
                ..default()
            },
            panel_bg,
            BorderRadius::all(Val::Px(8.0)),
        ))
        .with_children(|p| {
            p.spawn((TopBarText, Text::new("Solaris Drift"), TextFont { font_size: 15.0, ..default() }, TextColor(Color::srgb(0.98, 0.90, 0.78))));
            p.spawn((ResonanceText, Text::new("Resonance: 10%"), TextFont { font_size: 15.0, ..default() }, TextColor(Color::srgb(0.25, 0.95, 0.90))));
        });

    // Panneau d'info sélection (en haut à droite sous la barre)
    commands
        .spawn((
            Node {
                position_type: PositionType::Absolute,
                top: Val::Px(56.0),
                right: Val::Px(10.0),
                width: Val::Px(280.0),
                padding: UiRect::all(Val::Px(10.0)),
                ..default()
            },
            panel_bg,
            BorderRadius::all(Val::Px(8.0)),
        ))
        .with_children(|p| {
            p.spawn((
                InfoText,
                Text::new("ZQSD: camera | E/C: pivot | Molette: zoom\nEspace: pause | 1-3: vitesse\nI: simuler impact | K: assaut test"),
                TextFont { font_size: 13.0, ..default() },
                TextColor(Color::srgb(0.92, 0.82, 0.70)),
            ));
        });

    // Journal d'événements (en haut à gauche sous la barre)
    commands
        .spawn((
            Node {
                position_type: PositionType::Absolute,
                top: Val::Px(56.0),
                left: Val::Px(10.0),
                width: Val::Px(320.0),
                padding: UiRect::all(Val::Px(10.0)),
                ..default()
            },
            panel_bg,
            BorderRadius::all(Val::Px(8.0)),
        ))
        .with_children(|p| {
            p.spawn((LogText, Text::new(""), TextFont { font_size: 12.5, ..default() }, TextColor(Color::srgb(0.95, 0.86, 0.75))));
        });

    // Barre de construction en bas + Bouton Alerte 1 clic
    commands
        .spawn((
            Node {
                position_type: PositionType::Absolute,
                bottom: Val::Px(10.0),
                left: Val::Px(10.0),
                right: Val::Px(10.0),
                padding: UiRect::all(Val::Px(6.0)),
                flex_wrap: FlexWrap::Wrap,
                column_gap: Val::Px(5.0),
                row_gap: Val::Px(5.0),
                justify_content: JustifyContent::Center,
                ..default()
            },
            panel_bg,
            BorderRadius::all(Val::Px(8.0)),
        ))
        .with_children(|p| {
            for kind in BuildingType::ALL {
                p.spawn((
                    Button,
                    BuildBtn(kind),
                    Node { padding: UiRect::axes(Val::Px(8.0), Val::Px(6.0)), ..default() },
                    btn_bg,
                    BorderRadius::all(Val::Px(6.0)),
                ))
                .with_children(|b| {
                    b.spawn((Text::new(kind.name()), TextFont { font_size: 12.0, ..default() }, TextColor(Color::WHITE)));
                });
            }
            p.spawn((
                Button,
                AlertBtn,
                Node { padding: UiRect::axes(Val::Px(10.0), Val::Px(6.0)), ..default() },
                BackgroundColor(Color::srgb(0.55, 0.12, 0.08)),
                BorderRadius::all(Val::Px(6.0)),
            ))
            .with_children(|b| {
                b.spawn((Text::new("ALERTE"), TextFont { font_size: 12.5, ..default() }, TextColor(Color::WHITE)));
            });
        });
}

fn update_hud_text(
    state: Res<ColonyState>,
    sel: Res<Selection>,
    buildings: Query<&Building>,
    mut top_q: Query<&mut Text, (With<TopBarText>, Without<ResonanceText>, Without<LogText>, Without<InfoText>)>,
    mut res_q: Query<&mut Text, (With<ResonanceText>, Without<TopBarText>, Without<LogText>, Without<InfoText>)>,
    mut log_q: Query<&mut Text, (With<LogText>, Without<TopBarText>, Without<ResonanceText>, Without<InfoText>)>,
    mut info_q: Query<&mut Text, (With<InfoText>, Without<TopBarText>, Without<ResonanceText>, Without<LogText>)>,
) {
    let w_lbl = match state.weather {
        Weather::Clear => "Degage",
        Weather::Storm => "Tempete de sable",
        Weather::Flare => "Eruption solaire",
    };
    if let Ok(mut t) = top_q.get_single_mut() {
        t.0 = format!(
            "Ferraille: {:.0} | Roche: {:.0} | Cristal: {:.0} | Eau: {:.0} | Rations: {:.0} | Repas: {} | Science: {:.0} | Reseau: +{:.0}/-{:.0}W | J{} {:02}h ({:.0}C, {})",
            state.scrap, state.stone, state.crystal, state.water, state.food, state.meals, state.science,
            state.power_gen, state.power_use, state.day, state.hour as u32, state.temp_c, w_lbl
        );
    }
    if let Ok(mut t) = res_q.get_single_mut() {
        let mode = if state.alert { " [ALERTE]" } else if state.paused { " [PAUSE]" } else { "" };
        t.0 = format!("Resonance: {:.0}% | Monolithes: {}/3{}", state.resonance, state.monoliths_active, mode);
    }
    if let Ok(mut t) = log_q.get_single_mut() {
        t.0 = state.logs.join("\n");
    }
    if let Ok(mut t) = info_q.get_single_mut() {
        if let Some(ent) = sel.selected {
            if let Ok(b) = buildings.get(ent) {
                t.0 = format!(
                    "{}\nEtat: {}\nPV: {:.0} / {:.0} ({:.0}%)\nEfficacite: {:.0}%\nSurchauffe: {:.0}%\n\n[I] Simuler un impact | [K] Assaut test",
                    b.kind.name(), b.state_label(), b.hp, b.max_hp, b.hp_ratio() * 100.0, b.efficiency() * 100.0, b.heat
                );
                return;
            }
        }
        t.0 = "ZQSD/WASD: camera | E/C: pivot | Molette: zoom\nClic gauche: selection / placer batiment\nEspace: pause | 1-3: vitesse\nI: simuler un impact | K: assaut test".into();
    }
}

fn handle_hud_buttons(
    mut state: ResMut<ColonyState>,
    mut sel: ResMut<Selection>,
    mut build_btns: Query<(&Interaction, &BuildBtn, &mut BackgroundColor), (Changed<Interaction>, Without<AlertBtn>)>,
    mut alert_q: Query<(&Interaction, &mut BackgroundColor), (Changed<Interaction>, With<AlertBtn>)>,
) {
    for (inter, btn, mut bg) in &mut build_btns {
        match *inter {
            Interaction::Pressed => {
                sel.build_mode = if sel.build_mode == Some(btn.0) { None } else { Some(btn.0) };
                *bg = BackgroundColor(Color::srgb(0.82, 0.42, 0.16));
            }
            Interaction::Hovered => *bg = BackgroundColor(Color::srgb(0.36, 0.22, 0.14)),
            Interaction::None => {
                *bg = if sel.build_mode == Some(btn.0) {
                    BackgroundColor(Color::srgb(0.75, 0.38, 0.14))
                } else {
                    BackgroundColor(Color::srgb(0.24, 0.14, 0.09))
                };
            }
        }
    }
    for (inter, mut bg) in &mut alert_q {
        if *inter == Interaction::Pressed {
            state.alert = !state.alert;
            *bg = if state.alert {
                BackgroundColor(Color::srgb(0.95, 0.18, 0.10))
            } else {
                BackgroundColor(Color::srgb(0.55, 0.12, 0.08))
            };
        }
    }
}
