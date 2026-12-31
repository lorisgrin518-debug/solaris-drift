//! Icônes et portraits originaux, dessinés par le code à partir de formes simples.
use bevy::prelude::*;
use bevy::render::render_asset::RenderAssetUsages;
use bevy::render::render_resource::{Extent3d, TextureDimension, TextureFormat};

type P = (f32, f32);
type Rgb = (u8, u8, u8);

/// Formes en coordonnées 0..1 (origine en haut à gauche).
enum Shape {
    Circle(P, f32),
    Ring(P, f32, f32),
    Line(P, P, f32),
    Poly(Vec<P>),
}

impl Shape {
    fn contains(&self, p: P) -> bool {
        let dist = |a: P, b: P| (a.0 - b.0).hypot(a.1 - b.1);
        match self {
            Shape::Circle(c, r) => dist(p, *c) <= *r,
            Shape::Ring(c, r, w) => (dist(p, *c) - r).abs() <= w * 0.5,
            Shape::Line(a, b, w) => {
                let (dx, dy) = (b.0 - a.0, b.1 - a.1);
                let len2 = (dx * dx + dy * dy).max(1e-6);
                let t = (((p.0 - a.0) * dx + (p.1 - a.1) * dy) / len2).clamp(0.0, 1.0);
                dist(p, (a.0 + dx * t, a.1 + dy * t)) <= w * 0.5
            }
            Shape::Poly(pts) => {
                let mut inside = false;
                let mut j = pts.len() - 1;
                for i in 0..pts.len() {
                    let (a, b) = (pts[i], pts[j]);
                    if (a.1 > p.1) != (b.1 > p.1) && p.0 < (b.0 - a.0) * (p.1 - a.1) / (b.1 - a.1) + a.0 {
                        inside = !inside;
                    }
                    j = i;
                }
                inside
            }
        }
    }
}

/// Dessine les formes dans l'ordre, avec un anticrénelage 4x4.
fn rasterize(size: usize, shapes: &[(Shape, Rgb)]) -> Image {
    const S: usize = 4;
    let mut data = Vec::with_capacity(size * size * 4);
    for y in 0..size {
        for x in 0..size {
            let (mut rgb, mut hits) = ([0u32; 3], 0u32);
            for i in 0..S * S {
                let px = (x as f32 + ((i % S) as f32 + 0.5) / S as f32) / size as f32;
                let py = (y as f32 + ((i / S) as f32 + 0.5) / S as f32) / size as f32;
                if let Some((_, c)) = shapes.iter().rev().find(|(s, _)| s.contains((px, py))) {
                    rgb[0] += c.0 as u32;
                    rgb[1] += c.1 as u32;
                    rgb[2] += c.2 as u32;
                    hits += 1;
                }
            }
            let n = hits.max(1);
            data.extend_from_slice(&[
                (rgb[0] / n) as u8,
                (rgb[1] / n) as u8,
                (rgb[2] / n) as u8,
                (hits * 255 / (S * S) as u32) as u8,
            ]);
        }
    }
    Image::new(
        Extent3d { width: size as u32, height: size as u32, depth_or_array_layers: 1 },
        TextureDimension::D2,
        data,
        TextureFormat::Rgba8UnormSrgb,
        RenderAssetUsages::default(),
    )
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Icon {
    Scrap,
    Stone,
    Crystal,
    Water,
    Food,
    Meat,
    Meal,
    Medkit,
    Science,
    House,
    Bolt,
    Sprout,
    Gear,
    Target,
    Hammer,
    Siren,
    Crew,
    Compass,
    Alloy,
    Component,
    Cpu,
}

const ORANGE: Rgb = (236, 128, 52);
const STEEL: Rgb = (176, 186, 196);

fn icon_shapes(icon: Icon) -> Vec<(Shape, Rgb)> {
    use Shape::*;
    let gear = |c: Rgb| {
        let mut v: Vec<(Shape, Rgb)> = (0..8)
            .map(|i| {
                let a = i as f32 * std::f32::consts::FRAC_PI_4;
                (Line((0.5, 0.5), (0.5 + a.cos() * 0.40, 0.5 + a.sin() * 0.40), 0.15), c)
            })
            .collect();
        v.push((Circle((0.5, 0.5), 0.30), c));
        v.push((Circle((0.5, 0.5), 0.12), (40, 28, 20)));
        v
    };
    match icon {
        Icon::Scrap => vec![
            (Poly(vec![(0.10, 0.62), (0.52, 0.42), (0.90, 0.60), (0.48, 0.84)]), (112, 122, 134)),
            (Poly(vec![(0.12, 0.44), (0.54, 0.22), (0.92, 0.40), (0.50, 0.64)]), STEEL),
            (Circle((0.36, 0.44), 0.04), (90, 98, 108)),
            (Circle((0.68, 0.41), 0.04), (90, 98, 108)),
        ],
        Icon::Stone => vec![
            (Poly(vec![(0.10, 0.74), (0.20, 0.38), (0.48, 0.20), (0.80, 0.34), (0.92, 0.72), (0.60, 0.86)]), (132, 116, 104)),
            (Poly(vec![(0.20, 0.38), (0.48, 0.20), (0.80, 0.34), (0.52, 0.50)]), (184, 166, 150)),
        ],
        Icon::Crystal => vec![
            (Poly(vec![(0.50, 0.06), (0.72, 0.34), (0.60, 0.92), (0.38, 0.92), (0.28, 0.34)]), (64, 200, 196)),
            (Poly(vec![(0.50, 0.06), (0.52, 0.92), (0.38, 0.92), (0.28, 0.34)]), (150, 244, 236)),
            (Poly(vec![(0.78, 0.48), (0.90, 0.64), (0.82, 0.92), (0.68, 0.92)]), (64, 200, 196)),
        ],
        Icon::Water => vec![
            (Poly(vec![(0.50, 0.06), (0.74, 0.50), (0.26, 0.50)]), (74, 164, 236)),
            (Circle((0.50, 0.62), 0.27), (74, 164, 236)),
            (Circle((0.41, 0.64), 0.07), (196, 230, 255)),
        ],
        Icon::Food => vec![
            (Circle((0.36, 0.58), 0.24), (120, 176, 74)),
            (Circle((0.64, 0.60), 0.24), (150, 200, 92)),
            (Line((0.50, 0.44), (0.58, 0.12), 0.07), (112, 84, 48)),
            (Circle((0.58, 0.52), 0.06), (214, 240, 160)),
        ],
        Icon::Meat => vec![
            (Line((0.52, 0.52), (0.84, 0.18), 0.11), (240, 232, 216)),
            (Circle((0.80, 0.13), 0.08), (240, 232, 216)),
            (Circle((0.89, 0.22), 0.08), (240, 232, 216)),
            (Circle((0.38, 0.62), 0.29), (184, 78, 58)),
            (Circle((0.54, 0.47), 0.16), (184, 78, 58)),
            (Circle((0.30, 0.55), 0.09), (226, 134, 104)),
        ],
        Icon::Meal => vec![
            (Poly(vec![(0.10, 0.50), (0.90, 0.50), (0.72, 0.84), (0.28, 0.84)]), (214, 150, 86)),
            (Circle((0.36, 0.48), 0.13), (236, 196, 110)),
            (Circle((0.62, 0.47), 0.15), (190, 88, 52)),
            (Line((0.40, 0.28), (0.44, 0.10), 0.05), (232, 232, 232)),
            (Line((0.60, 0.26), (0.56, 0.08), 0.05), (232, 232, 232)),
        ],
        Icon::Medkit => vec![
            (Poly(vec![(0.12, 0.26), (0.88, 0.26), (0.88, 0.84), (0.12, 0.84)]), (240, 236, 228)),
            (Line((0.50, 0.38), (0.50, 0.72), 0.14), (212, 58, 52)),
            (Line((0.33, 0.55), (0.67, 0.55), 0.14), (212, 58, 52)),
            (Line((0.38, 0.18), (0.62, 0.18), 0.08), STEEL),
        ],
        Icon::Science => vec![
            (Poly(vec![(0.42, 0.14), (0.58, 0.14), (0.58, 0.42), (0.84, 0.86), (0.16, 0.86), (0.42, 0.42)]), (206, 222, 236)),
            (Poly(vec![(0.34, 0.58), (0.66, 0.58), (0.80, 0.82), (0.20, 0.82)]), (158, 104, 224)),
            (Line((0.36, 0.13), (0.64, 0.13), 0.07), STEEL),
        ],
        Icon::Alloy => vec![
            (Poly(vec![(0.06, 0.80), (0.16, 0.56), (0.44, 0.56), (0.54, 0.80)]), (150, 162, 176)),
            (Poly(vec![(0.46, 0.80), (0.56, 0.56), (0.84, 0.56), (0.94, 0.80)]), (150, 162, 176)),
            (Poly(vec![(0.26, 0.52), (0.36, 0.28), (0.64, 0.28), (0.74, 0.52)]), (206, 216, 226)),
        ],
        Icon::Component => vec![
            (Poly(vec![(0.10, 0.22), (0.90, 0.22), (0.90, 0.80), (0.10, 0.80)]), (62, 142, 84)),
            (Line((0.22, 0.66), (0.60, 0.66), 0.05), (222, 190, 96)),
            (Line((0.60, 0.66), (0.60, 0.40), 0.05), (222, 190, 96)),
            (Circle((0.78, 0.66), 0.07), (222, 190, 96)),
            (Poly(vec![(0.22, 0.32), (0.48, 0.32), (0.48, 0.54), (0.22, 0.54)]), (34, 40, 48)),
            (Circle((0.72, 0.38), 0.09), ORANGE),
        ],
        Icon::Cpu => vec![
            (Line((0.32, 0.08), (0.32, 0.92), 0.06), (222, 190, 96)),
            (Line((0.50, 0.08), (0.50, 0.92), 0.06), (222, 190, 96)),
            (Line((0.68, 0.08), (0.68, 0.92), 0.06), (222, 190, 96)),
            (Line((0.08, 0.32), (0.92, 0.32), 0.06), (222, 190, 96)),
            (Line((0.08, 0.50), (0.92, 0.50), 0.06), (222, 190, 96)),
            (Line((0.08, 0.68), (0.92, 0.68), 0.06), (222, 190, 96)),
            (Poly(vec![(0.20, 0.20), (0.80, 0.20), (0.80, 0.80), (0.20, 0.80)]), (44, 50, 60)),
            (Poly(vec![(0.36, 0.36), (0.64, 0.36), (0.64, 0.64), (0.36, 0.64)]), (64, 200, 196)),
        ],
        Icon::House => vec![
            (Poly(vec![(0.20, 0.48), (0.80, 0.48), (0.80, 0.88), (0.20, 0.88)]), ORANGE),
            (Poly(vec![(0.50, 0.10), (0.94, 0.52), (0.06, 0.52)]), ORANGE),
            (Poly(vec![(0.42, 0.62), (0.58, 0.62), (0.58, 0.88), (0.42, 0.88)]), (40, 28, 20)),
        ],
        Icon::Bolt => vec![(
            Poly(vec![(0.60, 0.04), (0.20, 0.56), (0.46, 0.56), (0.36, 0.96), (0.80, 0.40), (0.52, 0.40)]),
            ORANGE,
        )],
        Icon::Sprout => vec![
            (Line((0.50, 0.90), (0.50, 0.42), 0.08), ORANGE),
            (Poly(vec![(0.50, 0.56), (0.14, 0.46), (0.10, 0.18), (0.40, 0.28)]), ORANGE),
            (Poly(vec![(0.50, 0.46), (0.86, 0.36), (0.90, 0.08), (0.60, 0.18)]), ORANGE),
            (Line((0.24, 0.92), (0.76, 0.92), 0.08), ORANGE),
        ],
        Icon::Gear => gear(ORANGE),
        Icon::Target => vec![
            (Ring((0.5, 0.5), 0.30, 0.08), ORANGE),
            (Line((0.5, 0.06), (0.5, 0.34), 0.07), ORANGE),
            (Line((0.5, 0.66), (0.5, 0.94), 0.07), ORANGE),
            (Line((0.06, 0.5), (0.34, 0.5), 0.07), ORANGE),
            (Line((0.66, 0.5), (0.94, 0.5), 0.07), ORANGE),
        ],
        Icon::Hammer => vec![
            (Line((0.30, 0.86), (0.60, 0.38), 0.11), ORANGE),
            (Poly(vec![(0.36, 0.20), (0.52, 0.08), (0.92, 0.38), (0.80, 0.54)]), ORANGE),
        ],
        Icon::Crew => vec![
            (Circle((0.68, 0.32), 0.14), (176, 92, 38)),
            (Poly(vec![(0.46, 0.84), (0.50, 0.58), (0.68, 0.50), (0.88, 0.58), (0.94, 0.84)]), (176, 92, 38)),
            (Circle((0.38, 0.34), 0.17), ORANGE),
            (Poly(vec![(0.06, 0.90), (0.12, 0.62), (0.38, 0.54), (0.64, 0.62), (0.70, 0.90)]), ORANGE),
        ],
        Icon::Compass => vec![
            (Circle((0.5, 0.5), 0.40), ORANGE),
            (Circle((0.5, 0.5), 0.31), (48, 32, 24)),
            (Poly(vec![(0.72, 0.26), (0.57, 0.57), (0.43, 0.43)]), (244, 232, 214)),
            (Poly(vec![(0.28, 0.74), (0.43, 0.43), (0.57, 0.57)]), (212, 72, 52)),
        ],
        Icon::Siren => vec![
            (Circle((0.5, 0.52), 0.26), (255, 224, 214)),
            (Poly(vec![(0.18, 0.62), (0.82, 0.62), (0.82, 0.84), (0.18, 0.84)]), (255, 224, 214)),
            (Line((0.5, 0.04), (0.5, 0.16), 0.07), (255, 224, 214)),
            (Line((0.14, 0.20), (0.23, 0.29), 0.07), (255, 224, 214)),
            (Line((0.86, 0.20), (0.77, 0.29), 0.07), (255, 224, 214)),
        ],
    }
}

struct Face {
    background: Rgb,
    suit: Rgb,
    skin: Rgb,
    hair: Rgb,
    long_hair: bool,
    beard: bool,
}

/// Portraits dans l'ordre de `colonists::profiles`.
const FACES: [Face; 8] = [
    Face { background: (70, 62, 66), suit: (240, 158, 46), skin: (188, 132, 96), hair: (44, 28, 24), long_hair: true, beard: false },
    Face { background: (54, 66, 80), suit: (64, 158, 240), skin: (226, 178, 142), hair: (120, 74, 40), long_hair: false, beard: true },
    Face { background: (56, 70, 60), suit: (97, 209, 112), skin: (240, 200, 170), hair: (190, 84, 44), long_hair: true, beard: false },
    Face { background: (74, 58, 62), suit: (224, 82, 97), skin: (134, 92, 68), hair: (196, 194, 192), long_hair: false, beard: false },
    Face { background: (64, 56, 78), suit: (168, 118, 226), skin: (206, 152, 116), hair: (36, 34, 44), long_hair: true, beard: false },
    Face { background: (50, 70, 72), suit: (52, 188, 184), skin: (112, 76, 56), hair: (30, 26, 26), long_hair: false, beard: true },
    Face { background: (76, 70, 50), suit: (232, 216, 92), skin: (232, 188, 154), hair: (224, 190, 116), long_hair: true, beard: false },
    Face { background: (62, 64, 70), suit: (214, 218, 230), skin: (222, 172, 134), hair: (92, 58, 40), long_hair: false, beard: false },
];

fn portrait_shapes(f: &Face) -> Vec<(Shape, Rgb)> {
    use Shape::*;
    let shade = |c: Rgb, k: f32| ((c.0 as f32 * k) as u8, (c.1 as f32 * k) as u8, (c.2 as f32 * k) as u8);
    let mut v = vec![(Poly(vec![(0.0, 0.0), (1.0, 0.0), (1.0, 1.0), (0.0, 1.0)]), f.background)];
    if f.long_hair {
        v.push((Circle((0.50, 0.40), 0.29), f.hair));
        v.push((Poly(vec![(0.21, 0.40), (0.79, 0.40), (0.82, 0.78), (0.18, 0.78)]), f.hair));
    }
    v.push((Poly(vec![(0.04, 1.0), (0.12, 0.84), (0.36, 0.76), (0.64, 0.76), (0.88, 0.84), (0.96, 1.0)]), f.suit));
    v.push((Poly(vec![(0.41, 0.60), (0.59, 0.60), (0.62, 0.80), (0.50, 0.88), (0.38, 0.80)]), shade(f.skin, 0.82)));
    v.push((Line((0.34, 0.78), (0.50, 0.90), 0.05), shade(f.suit, 0.65)));
    v.push((Line((0.66, 0.78), (0.50, 0.90), 0.05), shade(f.suit, 0.65)));
    v.push((Circle((0.50, 0.42), 0.215), f.skin));
    v.push((Poly(vec![(0.29, 0.44), (0.71, 0.44), (0.62, 0.66), (0.50, 0.72), (0.38, 0.66)]), f.skin));
    if f.beard {
        v.push((Poly(vec![(0.30, 0.52), (0.40, 0.56), (0.60, 0.56), (0.70, 0.52), (0.62, 0.68), (0.50, 0.75), (0.38, 0.68)]), f.hair));
    }
    // Frange, sourcils, yeux, nez, bouche
    v.push((Poly(vec![(0.27, 0.42), (0.29, 0.24), (0.46, 0.14), (0.64, 0.17), (0.73, 0.30), (0.73, 0.42), (0.64, 0.30), (0.42, 0.31)]), f.hair));
    for x in [0.41, 0.59] {
        v.push((Line((x - 0.055, 0.385), (x + 0.055, 0.38), 0.022), shade(f.hair, 0.7)));
        v.push((Circle((x, 0.435), 0.036), (244, 242, 238)));
        v.push((Circle((x, 0.437), 0.020), (38, 34, 40)));
    }
    v.push((Line((0.50, 0.44), (0.485, 0.525), 0.020), shade(f.skin, 0.75)));
    v.push((Line((0.44, 0.60), (0.56, 0.60), 0.022), shade(f.skin, 0.55)));
    v
}

#[derive(Resource)]
pub struct Icons {
    icons: Vec<(Icon, Handle<Image>)>,
    pub portraits: Vec<Handle<Image>>,
}

impl Icons {
    pub fn get(&self, icon: Icon) -> Handle<Image> {
        self.icons.iter().find(|(i, _)| *i == icon).map(|(_, h)| h.clone()).unwrap_or_default()
    }
}

impl FromWorld for Icons {
    fn from_world(world: &mut World) -> Self {
        use Icon::*;
        let mut images = world.resource_mut::<Assets<Image>>();
        let all = [
            Scrap, Stone, Crystal, Water, Food, Meat, Meal, Medkit, Science, House, Bolt, Sprout, Gear, Target, Hammer, Siren, Crew, Compass, Alloy,
            Component, Cpu,
        ];
        Self {
            icons: all.into_iter().map(|i| (i, images.add(rasterize(64, &icon_shapes(i))))).collect(),
            portraits: FACES.iter().map(|f| images.add(rasterize(128, &portrait_shapes(f)))).collect(),
        }
    }
}
