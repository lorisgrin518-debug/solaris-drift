//! Petit menu posé à côté de ce qu'on sélectionne : tout ce qu'on peut y faire, et qui s'en charge.
//! Le clic droit et le menu donnent les mêmes ordres, par `Act`.
use bevy::ecs::system::SystemParam;
use bevy::prelude::*;

use crate::buildings::{BuildStatus, Building};
use crate::camera::{RtsCamera, WorldClicks};
use crate::colonists::{Away, Colonist, ColonistOrder};
use crate::fauna::PeacefulAnimal;
use crate::food::{Crop, Field};
use crate::hud::short_name;
use crate::industry::Good;
use crate::skills::Job;
use crate::state::{AppScreen, BuildingType, ColonyState, SelectedKind, Selection};
use crate::ui::{BG_ACCENT, BG_BTN, BG_BTN_HOVER, BORDER_AMBER, TEXT_GOLD, TEXT_MUTED};
use crate::world::{AlienNest, Monolith, ResourceNode};

pub struct MenuPlugin;

impl Plugin for MenuPlugin {
    fn build(&self, app: &mut App) {
        app.add_event::<Act>()
            .add_systems(Startup, spawn_menu)
            .add_systems(Update, (press, carry_out, remember_leader, draw).chain().after(WorldClicks).run_if(in_state(AppScreen::Playing)))
            .add_systems(OnExit(AppScreen::Playing), hide);
    }
}

/// Ce que le joueur demande, par le menu ou par un clic droit.
#[derive(Event, Clone, Copy, PartialEq, Debug)]
pub enum Act {
    Send(Entity, ColonistOrder),
    /// Ce colon va au lit et attend un soigneur.
    Care(Entity),
    Mark(Entity),
    Hunt(Entity),
    Tame(Entity),
    Sow(Entity, Crop),
    /// Déblaie une ruine.
    Clear(Entity),
    OpenCraft,
    OpenResearch,
    /// Confie les ordres du menu à un autre colon.
    Lead(Entity),
}

pub const TAME_COST: f32 = 6.0;

#[derive(SystemParam)]
pub struct Scene<'w, 's> {
    crew: Query<'w, 's, (Entity, &'static Colonist, &'static Transform)>,
    buildings: Query<'w, 's, (&'static Building, Option<&'static Field>)>,
    nodes: Query<'w, 's, &'static ResourceNode>,
    nests: Query<'w, 's, &'static AlienNest>,
    monoliths: Query<'w, 's, &'static Monolith>,
    animals: Query<'w, 's, &'static PeacefulAnimal>,
}

/// Une ligne du menu ; sans action, elle est grisée.
#[derive(Clone, PartialEq, Debug)]
struct Item {
    label: String,
    act: Option<Act>,
    /// Choix en cours, par exemple la culture semée.
    on: bool,
}

fn item(label: impl Into<String>, act: Act) -> Item {
    Item { label: label.into(), act: Some(act), on: false }
}

fn note(label: impl Into<String>) -> Item {
    Item { label: label.into(), act: None, on: false }
}

impl Scene<'_, '_> {
    /// Ce qu'un colon peut faire ici ; le premier ordre est celui du clic droit.
    pub fn orders(&self, target: SelectedKind) -> Vec<(&'static str, ColonistOrder)> {
        use BuildingType::*;
        let e = target.entity();
        let mut list = Vec::new();
        match target {
            SelectedKind::Building(_) => {
                let Ok((b, _)) = self.buildings.get(e) else { return list };
                match b.status {
                    BuildStatus::Blueprint => list.push(("Construire", ColonistOrder::Work(Job::Build, e))),
                    BuildStatus::Ruined => {}
                    BuildStatus::Built => {
                        if b.hp_ratio() < 0.92 {
                            list.push(("Reparer", ColonistOrder::Work(Job::Repair, e)));
                        }
                        list.extend(match b.kind {
                            Lab => Some(("Etudier", ColonistOrder::Work(Job::Study, e))),
                            Kitchen => Some(("Cuisiner", ColonistOrder::Work(Job::Cook, e))),
                            Field => Some(("S'occuper du champ", ColonistOrder::Work(Job::Gather, e))),
                            Workshop | Furnace | Bench => Some(("Fabriquer", ColonistOrder::Work(Job::Craft, e))),
                            Shelter | Room => Some(("Aller dormir", ColonistOrder::Sleep)),
                            _ => None,
                        });
                    }
                }
            }
            SelectedKind::Colonist(_) if self.crew.get(e).is_ok_and(|(_, c, _)| c.needs_care()) => list.push(("Soigner", ColonistOrder::Work(Job::Heal, e))),
            SelectedKind::Colonist(_) => {}
            SelectedKind::Resource(_) => list.push(("Recolter", ColonistOrder::Harvest(e))),
            SelectedKind::Nest(_) if self.nests.get(e).is_ok_and(|n| n.alive) => list.push(("Attaquer", ColonistOrder::AttackNest(e))),
            SelectedKind::Nest(_) => {}
            SelectedKind::Monolith(_) if self.monoliths.get(e).is_ok_and(|m| !m.active) => list.push(("Activer", ColonistOrder::ActivateMonolith(e))),
            SelectedKind::Monolith(_) => {}
            SelectedKind::Animal(_) if self.animals.get(e).is_ok_and(|a| !a.tamed) => list.push(("Chasser", ColonistOrder::Work(Job::Hunt, e))),
            SelectedKind::Animal(_) => {}
        }
        list
    }

    /// Colons qui peuvent recevoir un ordre.
    fn ready(&self) -> Vec<(Entity, &Colonist, Vec3)> {
        self.crew.iter().filter(|(_, c, _)| c.is_alive() && c.away == Away::Here && c.mood.crisis().is_none()).map(|(e, c, t)| (e, c, t.translation)).collect()
    }

    /// Titre du menu et ses lignes.
    fn menu(&self, target: SelectedKind, state: &ColonyState, leader: Option<Entity>, at: Vec3) -> Option<(String, Vec<Item>)> {
        let e = target.entity();
        let title = match target {
            // Un colon a déjà sa fiche ; on le dirige par clic droit
            SelectedKind::Colonist(_) => return None,
            SelectedKind::Building(_) => self.buildings.get(e).ok()?.0.kind.name().to_string(),
            SelectedKind::Resource(_) => self.nodes.get(e).ok()?.kind.label(&state.research).to_string(),
            SelectedKind::Nest(_) => "Nid cristallin".into(),
            SelectedKind::Monolith(_) => self.monoliths.get(e).ok()?.name.into(),
            SelectedKind::Animal(_) => state.research.name_of(self.animals.get(e).ok()?.species).to_string(),
        };
        let mut items = Vec::new();

        // D'abord ce que fait un colon : le dernier sélectionné, sinon le plus proche
        let ready = self.ready();
        let orders = self.orders(target);
        let who = ready.iter().position(|r| Some(r.0) == leader).or_else(|| {
            (0..ready.len()).min_by(|a, b| ready[*a].2.distance(at).total_cmp(&ready[*b].2.distance(at)))
        });
        let doctor = matches!(self.buildings.get(e), Ok((b, _)) if b.kind == BuildingType::Medbay && b.status == BuildStatus::Built);
        if let (Some(i), true) = (who, doctor || !orders.is_empty()) {
            let (worker, c, _) = ready[i];
            let name = short_name(c.name);
            if ready.len() > 1 {
                items.push(item(format!("Qui : {name}  (changer)"), Act::Lead(ready[(i + 1) % ready.len()].0)));
            }
            for (label, order) in &orders {
                items.push(match order {
                    ColonistOrder::Work(job, _) if !c.skills.can(job.skill()) => note(format!("{label} : {name} en est incapable")),
                    _ => item(format!("{label} : {name}"), Act::Send(worker, *order)),
                });
            }
            if doctor {
                items.push(if c.body.asked {
                    note(format!("{name} attend deja des soins"))
                } else if c.wants_care() {
                    item(format!("Se faire soigner : {name}"), Act::Care(worker))
                } else {
                    note(format!("{name} est en bonne sante"))
                });
            }
        } else if !orders.is_empty() {
            items.push(note("Aucun colon disponible"));
        }

        match target {
            SelectedKind::Building(_) => {
                let (b, field) = self.buildings.get(e).ok()?;
                match (b.status, b.kind) {
                    (BuildStatus::Ruined, _) => items.push(item("Deblayer (recupere 30%)", Act::Clear(e))),
                    (BuildStatus::Built, BuildingType::Lab) => items.push(item("Choisir la recherche", Act::OpenResearch)),
                    (BuildStatus::Built, BuildingType::Kitchen) => items.push(item("Choisir les repas", Act::OpenCraft)),
                    (BuildStatus::Built, BuildingType::Workshop | BuildingType::Furnace | BuildingType::Bench) => items.push(item("Choisir quoi fabriquer", Act::OpenCraft)),
                    (BuildStatus::Built, BuildingType::Field) => {
                        for crop in Crop::ALL.into_iter().filter(|c| c.unlocked(&state.research)) {
                            items.push(Item { on: field.is_some_and(|f| f.crop == crop), ..item(format!("Semer : {}", crop.name()), Act::Sow(e, crop)) });
                        }
                    }
                    _ => {}
                }
                if items.is_empty() {
                    items.push(note("Marche tout seul : rien a faire ici"));
                }
            }
            SelectedKind::Resource(_) => {
                let marked = self.nodes.get(e).ok()?.marked;
                items.push(item(if marked { "Ne plus recolter" } else { "A recolter, par n'importe qui" }, Act::Mark(e)));
            }
            SelectedKind::Animal(_) => {
                let a = self.animals.get(e).ok()?;
                if a.tamed {
                    items.push(note("Apprivoise : il donne des rations"));
                } else {
                    items.push(item(if a.hunted { "Annuler la chasse".into() } else { format!("A chasser, par n'importe qui ({:.0} viandes)", a.meat()) }, Act::Hunt(e)));
                    let label = format!("Apprivoiser ({TAME_COST:.0} rations)");
                    items.push(if state.food >= TAME_COST { item(label, Act::Tame(e)) } else { note(format!("{label} : pas assez")) });
                }
            }
            SelectedKind::Nest(_) if items.is_empty() => items.push(note("Nid detruit")),
            SelectedKind::Monolith(_) if items.is_empty() => items.push(note("Monolithe deja actif")),
            _ => {}
        }
        Some((title, items))
    }
}

/// Le dernier colon sélectionné est celui à qui le menu confie le travail.
fn remember_leader(mut sel: ResMut<Selection>) {
    if let Some(SelectedKind::Colonist(e)) = sel.selected {
        if sel.leader != Some(e) {
            sel.leader = Some(e);
        }
    }
}

pub fn carry_out(
    mut commands: Commands,
    mut acts: EventReader<Act>,
    mut state: ResMut<ColonyState>,
    mut sel: ResMut<Selection>,
    mut crew: Query<&mut Colonist>,
    mut nodes: Query<&mut ResourceNode>,
    mut animals: Query<&mut PeacefulAnimal>,
    mut fields: Query<&mut Field>,
    buildings: Query<&Building>,
) {
    for act in acts.read() {
        match *act {
            Act::Send(who, order) => {
                let Ok(mut col) = crew.get_mut(who) else { continue };
                let name = col.name;
                if !col.is_alive() {
                    state.log(format!("{name} est decede(e) et ne peut plus recevoir d'ordre."));
                    continue;
                }
                if col.away != Away::Here {
                    state.log(format!("{name} est en expedition."));
                    continue;
                }
                if col.mood.crisis().is_some() {
                    state.log(format!("{name} est en crise et n'ecoute personne."));
                    continue;
                }
                // Une tâche dont il est incapable est refusée, sans interrompre ce qu'il fait
                if let ColonistOrder::Work(job, _) = order {
                    if !col.skills.can(job.skill()) {
                        state.log(format!("{name} en est incapable ({}).", job.skill().name()));
                        continue;
                    }
                }
                match order {
                    ColonistOrder::ActivateMonolith(_) => state.log(format!("{name} se dirige vers le Monolithe.")),
                    ColonistOrder::AttackNest(_) => state.log(format!("{name} attaque le Nid cristallin !")),
                    ColonistOrder::Harvest(e) => {
                        if let Ok(mut node) = nodes.get_mut(e) {
                            node.marked = true;
                        }
                        state.log(format!("{name} va recolter ce gisement."));
                    }
                    ColonistOrder::Work(Job::Hunt, e) => {
                        if let Some(mut a) = animals.get_mut(e).ok().filter(|a| !a.hunted) {
                            state.log(a.toggle_hunt());
                        }
                    }
                    _ => {}
                }
                col.obey(order);
            }
            Act::Care(who) => {
                let Ok(mut c) = crew.get_mut(who) else { continue };
                c.ask_care();
                state.log(format!("{} va au lit et attend un soigneur.", c.name));
                if state.meds == 0 {
                    state.log("Aucun Kit medical : fabriquez-en a l'Atelier, ou construisez une Infirmerie.");
                }
            }
            Act::Mark(e) => {
                let Ok(mut node) = nodes.get_mut(e) else { continue };
                node.marked = !node.marked;
                state.log(if node.marked { "Gisement marque pour recolte." } else { "Recolte annulee." });
            }
            Act::Hunt(e) => {
                let Ok(mut a) = animals.get_mut(e) else { continue };
                state.log(a.toggle_hunt());
            }
            Act::Tame(e) => {
                let Some(mut a) = animals.get_mut(e).ok().filter(|a| !a.tamed) else { continue };
                if state.food < TAME_COST {
                    state.log("Il faut 6 Rations pour apprivoiser cet animal.");
                    continue;
                }
                state.food -= TAME_COST;
                (a.tamed, a.hunted) = (true, false);
                let name = state.research.name_of(a.species);
                state.log(format!("{name} apprivoise ! Il rejoint le camp."));
                state.collect_sample(a.species);
            }
            Act::Sow(e, crop) => {
                if let Ok(mut f) = fields.get_mut(e) {
                    f.crop = crop;
                }
            }
            Act::Clear(e) => {
                let Some(b) = buildings.get(e).ok().filter(|b| b.status == BuildStatus::Ruined) else { continue };
                let (scrap, stone, crystal, _) = b.kind.cost();
                state.scrap += scrap * 0.3;
                state.stone += stone * 0.3;
                state.crystal += crystal * 0.3;
                for (good, n) in Good::ALL.into_iter().zip(b.kind.goods_cost()) {
                    state.goods.add(good, n * 3 / 10);
                }
                state.log(format!("Ruines deblayees : {}.", b.kind.name()));
                commands.entity(e).despawn_recursive();
            }
            // Ces fenêtres occupent la même place : ouvrir l'une ferme les autres
            Act::OpenCraft | Act::OpenResearch => {
                sel.crafting_open = *act == Act::OpenCraft;
                sel.research_open = *act == Act::OpenResearch;
                (sel.crew_open, sel.expedition_open) = (false, false);
            }
            Act::Lead(e) => sel.leader = Some(e),
        }
    }
}

// --- Affichage ---

#[derive(Component)]
struct Menu;
#[derive(Component)]
struct MenuBtn(Act);

const WIDTH: f32 = 250.0;
/// Largeur prise à gauche par la fiche de sélection, et hauteurs prises en haut et en bas par les barres.
const LEFT: f32 = 340.0;
const TOP: f32 = 110.0;
const BOTTOM: f32 = 110.0;

fn text(value: impl Into<String>, size: f32, color: Color) -> impl Bundle {
    (Text::new(value), TextFont { font_size: size, ..default() }, TextColor(color))
}

fn spawn_menu(mut commands: Commands) {
    commands.spawn((
        Menu,
        // `Interaction` empêche les clics d'atteindre le terrain derrière
        Interaction::default(),
        Node {
            position_type: PositionType::Absolute,
            display: Display::None,
            width: Val::Px(WIDTH),
            padding: UiRect::all(Val::Px(8.0)),
            border: UiRect::all(Val::Px(1.0)),
            flex_direction: FlexDirection::Column,
            row_gap: Val::Px(4.0),
            ..default()
        },
        BackgroundColor(Color::srgba(0.10, 0.09, 0.08, 0.92)),
        BorderColor(BORDER_AMBER),
        BorderRadius::all(Val::Px(8.0)),
    ));
}

fn hide(mut menu: Query<&mut Node, With<Menu>>) {
    for mut node in &mut menu {
        node.display = Display::None;
    }
}

/// Coin du menu : à droite de l'objet, à gauche si la place manque, jamais sous les autres panneaux.
fn corner(at: Vec2, gap: f32, window: Vec2, lines: usize) -> Vec2 {
    let tall = 42.0 + 31.0 * lines as f32;
    let x = if at.x + gap + WIDTH > window.x - 8.0 { at.x - gap - WIDTH } else { at.x + gap };
    Vec2::new(x.min(window.x - WIDTH - 8.0).max(LEFT), (at.y - tall / 2.0).min(window.y - BOTTOM - tall).max(TOP)).round()
}

fn draw(
    mut commands: Commands,
    sel: Res<Selection>,
    state: Res<ColonyState>,
    scene: Scene,
    places: Query<&GlobalTransform>,
    windows: Query<&Window>,
    cams: Query<(&Camera, &GlobalTransform), With<RtsCamera>>,
    mut menu: Query<(Entity, &mut Node, &Interaction), With<Menu>>,
    mut buttons: Query<(&Interaction, &mut BackgroundColor), With<MenuBtn>>,
    mut shown: Local<Option<(String, Vec<Item>)>>,
) {
    let Ok((root, mut node, over)) = menu.get_single_mut() else { return };
    let busy = sel.build_mode.is_some() || sel.crafting_open || sel.research_open || sel.crew_open || sel.expedition_open;
    let found = sel.selected.filter(|_| !busy).and_then(|target| {
        let at = places.get(target.entity()).ok()?.translation();
        Some((at, scene.menu(target, &state, sel.leader, at)?))
    });
    let Some((at, content)) = found else {
        if node.display != Display::None {
            node.display = Display::None;
        }
        return;
    };
    // La souris est sur le menu : il ne bouge plus, même si l'animal s'éloigne
    let held = *over != Interaction::None || buttons.iter().any(|(i, _)| *i != Interaction::None);
    if node.display == Display::None || !held {
        if let (Ok(win), Ok((cam, cam_at))) = (windows.get_single(), cams.get_single()) {
            let Ok(p) = cam.world_to_viewport(cam_at, at + Vec3::Y) else {
                node.display = Display::None;
                return;
            };
            // Assez loin pour ne pas couvrir l'objet, quel que soit le zoom
            let size = scene.buildings.get(sel.selected.map_or(Entity::PLACEHOLDER, |k| k.entity())).map_or(1.0, |(b, _)| b.kind.radius() + 0.9);
            let edge = cam.world_to_viewport(cam_at, at + Vec3::Y + cam_at.right() * size).map_or(0.0, |e| e.x - p.x);
            let spot = corner(p, edge + 30.0, Vec2::new(win.width(), win.height()), content.1.len());
            (node.left, node.top) = (Val::Px(spot.x), Val::Px(spot.y));
        }
        node.display = Display::Flex;
    }
    for (inter, mut bg) in &mut buttons {
        if *inter != Interaction::None {
            bg.set_if_neq(BackgroundColor(BG_BTN_HOVER));
        } else if bg.0 == BG_BTN_HOVER {
            bg.0 = BG_BTN;
        }
    }
    if shown.as_ref() == Some(&content) {
        return;
    }
    commands.entity(root).despawn_descendants().with_children(|p| {
        p.spawn(text(content.0.clone(), 13.0, TEXT_GOLD));
        for line in &content.1 {
            let row = Node { padding: UiRect::axes(Val::Px(9.0), Val::Px(6.0)), ..default() };
            match line.act {
                Some(act) => {
                    p.spawn((Button, MenuBtn(act), row, BackgroundColor(if line.on { BG_ACCENT } else { BG_BTN }), BorderRadius::all(Val::Px(5.0))))
                        .with_children(|b| {
                            b.spawn(text(line.label.clone(), 12.0, Color::WHITE));
                        });
                }
                None => {
                    p.spawn(row).with_children(|b| {
                        b.spawn(text(line.label.clone(), 12.0, TEXT_MUTED));
                    });
                }
            }
        }
    });
    *shown = Some(content);
}

fn press(buttons: Query<(&Interaction, &MenuBtn), Changed<Interaction>>, mut acts: EventWriter<Act>) {
    for (inter, button) in &buttons {
        if *inter == Interaction::Pressed {
            acts.send(button.0);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::research::{research_knowing, Species};
    use crate::state::ground_pos;

    fn game() -> (App, Entity, Entity) {
        let mut app = App::new();
        app.add_plugins((MinimalPlugins, bevy::state::app::StatesPlugin))
            .insert_state(AppScreen::Playing)
            .init_resource::<Selection>()
            .insert_resource(ColonyState { food: 20.0, research: research_knowing(&[Species::Ember]), ..default() })
            .add_plugins(MenuPlugin);
        let mut hire = |name, x: f32| {
            let at = ground_pos(x, 0.0, 0.0);
            app.world_mut().spawn((Colonist::new(name, "Test", at), Transform::from_translation(at))).id()
        };
        let (near, far) = (hire("Ana", 2.0), hire("Teo", 30.0));
        (app, near, far)
    }

    fn select(app: &mut App, target: SelectedKind) {
        app.world_mut().resource_mut::<Selection>().selected = Some(target);
        app.update();
    }

    fn labels(app: &mut App) -> Vec<String> {
        let w = app.world_mut();
        let menu = w.query_filtered::<Entity, With<Menu>>().single(w);
        let rows = w.get::<Children>(menu).map_or(Vec::new(), |c| c.iter().skip(1).copied().collect::<Vec<_>>());
        rows.iter().map(|r| w.get::<Text>(w.get::<Children>(*r).unwrap()[0]).unwrap().0.clone()).collect()
    }

    fn press(app: &mut App, start: &str) {
        let w = app.world_mut();
        let found = w.query_filtered::<(Entity, &Children), With<MenuBtn>>().iter(w).map(|(e, c)| (e, c[0])).collect::<Vec<_>>();
        let button = found.into_iter().find(|(_, t)| w.get::<Text>(*t).unwrap().0.starts_with(start)).unwrap_or_else(|| panic!("pas de bouton {start}")).0;
        *w.get_mut::<Interaction>(button).unwrap() = Interaction::Pressed;
        app.update();
        app.update();
    }

    fn order(app: &App, who: Entity) -> ColonistOrder {
        app.world().get::<Colonist>(who).unwrap().order
    }

    #[test]
    fn the_menu_sends_the_last_selected_colonist_or_the_nearest() {
        let (mut app, near, far) = game();
        let site = app.world_mut().spawn((Building { status: BuildStatus::Blueprint, ..Building::built(BuildingType::Lab) }, GlobalTransform::default())).id();
        select(&mut app, SelectedKind::Building(site));
        assert_eq!(labels(&mut app), ["Qui : Ana  (changer)", "Construire : Ana"]);

        select(&mut app, SelectedKind::Colonist(far));
        select(&mut app, SelectedKind::Building(site));
        press(&mut app, "Construire : Teo");
        assert_eq!(order(&app, far), ColonistOrder::Work(Job::Build, site));
        assert_eq!(order(&app, near), ColonistOrder::Auto);

        press(&mut app, "Qui");
        press(&mut app, "Construire : Ana");
        assert_eq!(order(&app, near), ColonistOrder::Work(Job::Build, site));
    }

    #[test]
    fn each_building_shows_what_it_can_do() {
        let (mut app, ana, _) = game();
        let mut lines = |kind: BuildingType, change: fn(&mut Building)| {
            let mut b = Building::built(kind);
            change(&mut b);
            let e = app.world_mut().spawn((b, GlobalTransform::default())).id();
            select(&mut app, SelectedKind::Building(e));
            labels(&mut app)
        };
        assert_eq!(lines(BuildingType::Solar, |_| ()), ["Marche tout seul : rien a faire ici"]);
        assert_eq!(lines(BuildingType::Solar, |b| b.hp *= 0.5)[1], "Reparer : Ana");
        assert_eq!(lines(BuildingType::Solar, |b| b.status = BuildStatus::Ruined), ["Deblayer (recupere 30%)"]);
        assert_eq!(lines(BuildingType::Lab, |_| ())[1..], ["Etudier : Ana", "Choisir la recherche"]);
        assert_eq!(lines(BuildingType::Kitchen, |_| ())[1..], ["Cuisiner : Ana", "Choisir les repas"]);
        assert_eq!(lines(BuildingType::Workshop, |_| ())[1..], ["Fabriquer : Ana", "Choisir quoi fabriquer"]);
        assert_eq!(lines(BuildingType::Shelter, |b| b.hp *= 0.5)[1..], ["Reparer : Ana", "Aller dormir : Ana"]);
        assert_eq!(lines(BuildingType::Medbay, |_| ())[1..], ["Ana est en bonne sante"]);
        app.world_mut().get_mut::<Colonist>(ana).unwrap().health = 60.0;
        app.update();
        press(&mut app, "Se faire soigner");
        assert!(app.world().get::<Colonist>(ana).unwrap().body.asked);
    }

    #[test]
    fn ruins_fields_plants_and_animals_answer_to_their_menu() {
        let (mut app, ana, _) = game();
        let w = app.world_mut();
        let field = w.spawn((Building::built(BuildingType::Field), Field::default(), GlobalTransform::default())).id();
        let plant = w.spawn((ResourceNode { kind: crate::world::NodeKind::Ember, amount: 9.0, marked: false }, GlobalTransform::default())).id();
        let prey = w.spawn((PeacefulAnimal::new(Species::Fennec, Vec3::ZERO), GlobalTransform::default())).id();
        let ruin = w.spawn((Building { status: BuildStatus::Ruined, ..Building::built(BuildingType::Solar) }, GlobalTransform::default())).id();

        select(&mut app, SelectedKind::Building(field));
        assert_eq!(labels(&mut app)[2..].len(), 2, "les seules plantes connues");
        press(&mut app, &format!("Semer : {}", Crop::Ember.name()));
        assert_eq!(app.world().get::<Field>(field).unwrap().crop, Crop::Ember);

        select(&mut app, SelectedKind::Resource(plant));
        press(&mut app, "A recolter");
        assert!(app.world().get::<ResourceNode>(plant).unwrap().marked);
        press(&mut app, "Recolter");
        assert_eq!(order(&app, ana), ColonistOrder::Harvest(plant));

        select(&mut app, SelectedKind::Animal(prey));
        press(&mut app, "A chasser");
        assert!(app.world().get::<PeacefulAnimal>(prey).unwrap().hunted);
        press(&mut app, "Apprivoiser");
        let a = app.world().get::<PeacefulAnimal>(prey).unwrap();
        assert!(a.tamed && !a.hunted);
        assert_eq!(app.world().resource::<ColonyState>().food, 14.0);

        select(&mut app, SelectedKind::Building(ruin));
        press(&mut app, "Deblayer");
        assert!(app.world().get_entity(ruin).is_err());
    }

    #[test]
    fn the_menu_stays_between_the_other_panels() {
        let size = Vec2::new(1440.0, 840.0);
        for at in [Vec2::ZERO, size, Vec2::new(1400.0, 20.0), Vec2::new(10.0, 830.0), size / 2.0] {
            let c = corner(at, 90.0, size, 7);
            assert!(c.x >= LEFT && c.x + WIDTH <= size.x && c.y >= TOP && c.y + 259.0 <= size.y - BOTTOM, "{at} -> {c}");
        }
    }
}
