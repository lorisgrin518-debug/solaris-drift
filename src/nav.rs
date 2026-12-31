//! Chemins des colons : ils contournent les clôtures et les murs, et passent par les portails.
use std::cmp::Reverse;
use std::collections::BinaryHeap;

use bevy::prelude::*;

use crate::buildings::{BuildStatus, Building, BARRIER_HALF};
use crate::state::{AppScreen, MAP_HALF};

pub struct NavPlugin;

impl Plugin for NavPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Nav>().add_systems(PreUpdate, survey.run_if(in_state(AppScreen::Playing)));
    }
}

const CELL: f32 = 0.75;
const EDGE: f32 = MAP_HALF + 10.0;
const SIDE: usize = (2.0 * EDGE / CELL) as usize;
/// Enjamber une clôture reste possible, mais seulement si le détour est vraiment trop long.
const CLIMB: f32 = 150.0;
/// Longer une clôture de trop près est à peine découragé.
const SQUEEZE: f32 = 3.0;
/// Vitesse de celui qui enjambe.
const CLIMB_PACE: f32 = 0.35;
/// Distance gardée entre un défenseur et la clôture qui le protège.
const STAND_BACK: f32 = 1.3;

#[derive(Clone, Copy, PartialEq, Debug)]
struct Line {
    at: Vec2,
    turn: f32,
    gate: bool,
}

impl Line {
    fn local(&self, p: Vec2) -> Vec2 {
        (Quat::from_rotation_y(-self.turn) * Vec3::new(p.x - self.at.x, 0.0, p.y - self.at.y)).xz()
    }

    /// Fraction du trajet à laquelle il coupe cette ligne.
    fn crossed(&self, from: Vec2, to: Vec2, margin: f32) -> Option<f32> {
        let (a, b) = (self.local(from), self.local(to));
        if (a.y < 0.0) == (b.y < 0.0) {
            return None;
        }
        let t = a.y / (a.y - b.y);
        ((a.x + (b.x - a.x) * t).abs() <= BARRIER_HALF + margin).then_some(t)
    }
}

/// Clôtures, murs et portails debout.
#[derive(Resource, Default)]
pub struct Nav {
    lines: Vec<Line>,
    /// Cases trop proches d'une clôture.
    tight: Vec<bool>,
    version: u32,
}

/// Trajet en cours d'un colon.
#[derive(Clone, Debug, Default)]
pub struct Route {
    goal: Vec2,
    version: u32,
    points: Vec<Vec2>,
}

fn survey(mut nav: ResMut<Nav>, sites: Query<(&Building, &Transform)>) {
    let lines: Vec<Line> = sites
        .iter()
        .filter(|(b, _)| b.kind.is_barrier() && b.status == BuildStatus::Built)
        .map(|(b, t)| Line { at: t.translation.xz(), turn: b.turn, gate: !b.kind.stops_crew() })
        .collect();
    if lines != nav.lines {
        nav.set(lines);
    }
}

fn cell(p: Vec2) -> usize {
    let n = |v: f32| (((v + EDGE) / CELL).max(0.0) as usize).min(SIDE - 1);
    n(p.y) * SIDE + n(p.x)
}

fn center(i: usize) -> Vec2 {
    Vec2::new((i % SIDE) as f32 + 0.5, (i / SIDE) as f32 + 0.5) * CELL - EDGE
}

impl Nav {
    fn set(&mut self, lines: Vec<Line>) {
        self.version += 1;
        self.tight = vec![false; SIDE * SIDE];
        for l in lines.iter().filter(|l| !l.gate) {
            let r = (BARRIER_HALF / CELL) as i32 + 2;
            for (dx, dy) in (-r..=r).flat_map(|x| (-r..=r).map(move |y| (x, y))) {
                let i = cell(l.at + Vec2::new(dx as f32, dy as f32) * CELL);
                let p = l.local(center(i)).abs();
                self.tight[i] |= p.x <= BARRIER_HALF + 0.5 && p.y <= 0.6;
            }
        }
        self.lines = lines;
    }

    /// Aucune clôture à traverser en ligne droite (un portail se franchit).
    fn clear(&self, from: Vec2, to: Vec2) -> bool {
        self.lines.iter().all(|l| l.gate || l.crossed(from, to, 0.45).is_none())
    }

    /// Ce pas enjambe-t-il une clôture ou un mur ?
    pub fn climbs(&self, from: Vec2, to: Vec2) -> bool {
        self.lines.iter().any(|l| !l.gate && l.crossed(from, to, 0.2).is_some())
    }

    /// Comme `clear`, sans même frôler une clôture.
    fn roomy(&self, from: Vec2, to: Vec2) -> bool {
        let n = (from.distance(to) / (CELL * 0.5)).ceil().max(1.0) as usize;
        self.clear(from, to) && (0..=n).all(|k| !self.tight[cell(from.lerp(to, k as f32 / n as f32))])
    }

    /// Y a-t-il une clôture, un mur ou un portail entre ces deux points ?
    pub fn between(&self, from: Vec3, to: Vec3) -> bool {
        self.lines.iter().any(|l| l.crossed(from.xz(), to.xz(), 0.1).is_some())
    }

    /// Où se tenir, à l'abri de la première clôture qui sépare d'une créature.
    pub fn shelter_from(&self, here: Vec3, foe: Vec3) -> Option<Vec3> {
        let (a, b) = (here.xz(), foe.xz());
        let first = self.lines.iter().filter_map(|l| l.crossed(a, b, 0.1).map(|t| (l, t))).min_by(|x, y| x.1.total_cmp(&y.1));
        first.map(|(l, t)| {
            let side = (Quat::from_rotation_y(l.turn) * Vec3::Z).xz() * l.local(a).y.signum();
            let spot = a.lerp(b, t) + side * STAND_BACK;
            Vec3::new(spot.x, here.y, spot.y)
        })
    }

    /// Prochain point à rejoindre pour aller de `from` à `goal`, et allure pour y aller.
    pub fn next(&self, route: &mut Route, from: Vec3, goal: Vec3) -> (Vec3, f32) {
        let (here, end) = (from.xz(), goal.xz());
        if self.clear(here, end) {
            route.points.clear();
            return (goal, 1.0);
        }
        if route.points.is_empty() || route.version != self.version || route.goal.distance(end) > 1.5 {
            *route = Route { goal: end, version: self.version, points: self.path(here, end) };
        }
        while route.points.len() > 1 && (here.distance(route.points[0]) < 0.15 || self.roomy(here, route.points[1])) {
            route.points.remove(0);
        }
        let Some(&p) = route.points.first() else { return (goal, 1.0) };
        if here.distance(p) < 0.15 {
            route.points.clear();
        }
        let climbing = self.tight[cell(here)] && self.climbs(here, p);
        (Vec3::new(p.x, goal.y, p.y), if climbing { CLIMB_PACE } else { 1.0 })
    }

    /// Chemin le plus court, simplifié en quelques points.
    fn path(&self, from: Vec2, to: Vec2) -> Vec<Vec2> {
        let (start, end) = (cell(from), cell(to));
        let guess = |i: usize| center(i).distance(center(end));
        let mut best = vec![f32::INFINITY; SIDE * SIDE];
        let mut came = vec![usize::MAX; SIDE * SIDE];
        let mut open = BinaryHeap::new();
        best[start] = 0.0;
        // Coûts en millimètres : le tas a besoin d'entiers
        open.push(Reverse(((guess(start) * 1000.0) as u32, start)));
        while let Some(Reverse((rank, i))) = open.pop() {
            if i == end {
                break;
            }
            if rank > ((best[i] + guess(i)) * 1000.0) as u32 {
                continue;
            }
            let (x, y) = ((i % SIDE) as i32, (i / SIDE) as i32);
            for (dx, dy) in [(1, 0), (-1, 0), (0, 1), (0, -1), (1, 1), (1, -1), (-1, 1), (-1, -1)] {
                let (nx, ny) = (x + dx, y + dy);
                if nx < 0 || ny < 0 || nx >= SIDE as i32 || ny >= SIDE as i32 {
                    continue;
                }
                let j = ny as usize * SIDE + nx as usize;
                let step = CELL * if dx != 0 && dy != 0 { std::f32::consts::SQRT_2 } else { 1.0 };
                let mut cost = best[i] + step;
                if self.tight[i] || self.tight[j] {
                    cost += if self.climbs(center(i), center(j)) { CLIMB } else { SQUEEZE };
                }
                if cost < best[j] {
                    best[j] = cost;
                    came[j] = i;
                    open.push(Reverse((((cost + guess(j)) * 1000.0) as u32, j)));
                }
            }
        }
        let mut steps = vec![to];
        let mut i = end;
        while i != start && came[i] != usize::MAX {
            i = came[i];
            steps.push(center(i));
        }
        steps.reverse();
        let mut points = Vec::new();
        let (mut at, mut i) = (from, 0);
        while i < steps.len() {
            let far = (i..steps.len()).rev().find(|j| self.roomy(at, steps[*j])).unwrap_or(i);
            at = steps[far];
            points.push(at);
            i = far + 1;
        }
        points
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::f32::consts::FRAC_PI_2;

    /// Enclos carré de quatre éléments de côté ; `gate` : portail au milieu du côté nord.
    fn pen(gate: bool) -> Nav {
        let mut lines = Vec::new();
        for k in 0..4 {
            let s = (k as f32 - 1.5) * 2.0 * BARRIER_HALF;
            let far = 4.0 * BARRIER_HALF;
            for side in [-far, far] {
                lines.push(Line { at: Vec2::new(s, side), turn: 0.0, gate: gate && k == 1 && side < 0.0 });
                lines.push(Line { at: Vec2::new(side, s), turn: FRAC_PI_2, gate: false });
            }
        }
        let mut nav = Nav::default();
        nav.set(lines);
        nav
    }

    /// Marche jusqu'au but ; renvoie la distance parcourue et si une clôture a été enjambée.
    fn walk(nav: &Nav, from: Vec3, goal: Vec3) -> (f32, bool) {
        let (mut at, mut route, mut done, mut climbed) = (from, Route::default(), 0.0, false);
        while at.distance(goal) > 0.2 {
            let (p, pace) = nav.next(&mut route, at, goal);
            let to = at + (p - at).clamp_length_max(0.25);
            climbed |= pace < 1.0 || nav.climbs(at.xz(), to.xz());
            done += at.distance(to);
            at = to;
            assert!(done < 400.0, "perdu en {at}");
        }
        (done, climbed)
    }

    #[test]
    fn the_way_out_goes_through_the_gate() {
        let (inside, south) = (Vec3::ZERO, Vec3::new(3.0, 0.0, 15.0));
        let (length, climbed) = walk(&pen(true), inside, south);
        assert!(!climbed && (25.0..45.0).contains(&length), "{length}");
        assert!(!walk(&pen(true), south, inside).1);
    }

    #[test]
    fn nobody_stays_locked_in_without_a_gate() {
        let (length, climbed) = walk(&pen(false), Vec3::ZERO, Vec3::new(3.0, 0.0, 15.0));
        assert!(climbed && length < 20.0, "{length}");
    }

    #[test]
    fn a_defender_stands_behind_the_fence() {
        let nav = pen(true);
        let spot = nav.shelter_from(Vec3::ZERO, Vec3::new(0.0, 0.0, 20.0)).unwrap();
        assert!((spot.z - (4.0 * BARRIER_HALF - STAND_BACK)).abs() < 0.01 && spot.x.abs() < 0.01, "{spot}");
        assert!(nav.shelter_from(Vec3::Z * 12.0, Vec3::Z * 20.0).is_none());
    }
}
