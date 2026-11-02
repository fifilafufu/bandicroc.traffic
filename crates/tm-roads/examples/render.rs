//! Developer tool: draws the Sandbox cases (or a saved model) to PNG files the way the map's
//! layers draw them (bridge shadow, kerb outline, surfaces, markings), so the road drawing can be
//! checked image by image without the app.
//!
//! `cargo run -p tm-roads --release --example render [-- model.json]` writes
//! `target/screenshots/sandbox/*.png`.

use std::path::Path;
use tm_roads::markings::ARROW_COLOR;
use tm_roads::{Align, Edit, FillKind, LaneSlot, RoadMesh, RoadModel, RoadProps, SANDBOX_ORIGIN, Style, V2};

/// Pixels per metre (`SCALE`, default 4); `ONLY` renders only scenes whose name contains it, and
/// `VIEW=x0,y0,x1,y1` replaces their frame (metres).
fn px_per_m() -> f64 {
    std::env::var("SCALE").ok().and_then(|v| v.parse().ok()).unwrap_or(4.0)
}
const SS: usize = 3; // supersampling per axis

type Rgb = [f64; 3];
const BG: Rgb = [247.0, 243.0, 234.0];
const ASPHALT: Rgb = [142.0, 145.0, 149.0];
const KERB: Rgb = [90.0, 93.0, 98.0];
const BRIDGE_KERB: Rgb = [28.0, 28.0, 30.0];
const WHITE: Rgb = [255.0, 255.0, 255.0];
const YELLOW: Rgb = [247.0, 208.0, 70.0];
/// Median green (the light theme's park colour).
const MEDIAN: Rgb = [196.0, 217.0, 168.0];

struct Canvas {
    w: usize,
    h: usize,
    x0: f64,
    y0: f64,
    px: Vec<Rgb>,
}

#[derive(Clone, Copy)]
struct View {
    x0: f64,
    y0: f64,
}

impl View {
    /// World point plus a pixel offset (map orientation: y north) → pixel coordinates.
    fn to_px(self, p: V2, off: V2) -> (f64, f64) {
        ((p.x - self.x0) * px_per_m() + off.x, (self.y0 - p.y) * px_per_m() - off.y)
    }
}

/// A triangle in pixel coordinates.
type Tri = [(f64, f64); 3];

impl Canvas {
    fn new(min: V2, max: V2) -> Canvas {
        let w = ((max.x - min.x) * px_per_m()).ceil() as usize;
        let h = ((max.y - min.y) * px_per_m()).ceil() as usize;
        Canvas { w, h, x0: min.x, y0: max.y, px: vec![BG; w * h] }
    }

    fn view(&self) -> View {
        View { x0: self.x0, y0: self.y0 }
    }

    /// Paints the union of the triangles in one colour (overlaps never darken twice).
    fn paint(&mut self, tris: &[(Tri, Rgb)], alpha: f64) {
        let (w, h) = (self.w * SS, self.h * SS);
        let mut cover: Vec<Option<Rgb>> = vec![None; w * h];
        for (t, c) in tris {
            let s = SS as f64;
            let p: Vec<(f64, f64)> = t.iter().map(|&(x, y)| (x * s, y * s)).collect();
            let minx = p.iter().map(|q| q.0).fold(f64::INFINITY, f64::min).floor().max(0.0) as usize;
            let maxx = (p.iter().map(|q| q.0).fold(f64::NEG_INFINITY, f64::max).ceil() as usize).min(w);
            let miny = p.iter().map(|q| q.1).fold(f64::INFINITY, f64::min).floor().max(0.0) as usize;
            let maxy = (p.iter().map(|q| q.1).fold(f64::NEG_INFINITY, f64::max).ceil() as usize).min(h);
            let area = (p[1].0 - p[0].0) * (p[2].1 - p[0].1) - (p[1].1 - p[0].1) * (p[2].0 - p[0].0);
            if area.abs() < 1e-12 {
                continue;
            }
            let edge = |a: (f64, f64), b: (f64, f64), x: f64, y: f64| {
                ((b.0 - a.0) * (y - a.1) - (b.1 - a.1) * (x - a.0)) * area.signum()
            };
            for y in miny..maxy {
                for x in minx..maxx {
                    let (fx, fy) = (x as f64 + 0.5, y as f64 + 0.5);
                    if edge(p[0], p[1], fx, fy) >= 0.0
                        && edge(p[1], p[2], fx, fy) >= 0.0
                        && edge(p[2], p[0], fx, fy) >= 0.0
                    {
                        cover[y * w + x] = Some(*c);
                    }
                }
            }
        }
        for y in 0..self.h {
            for x in 0..self.w {
                let mut sum = [0.0; 3];
                let mut n = 0.0;
                for sy in 0..SS {
                    for sx in 0..SS {
                        if let Some(c) = cover[(y * SS + sy) * w + x * SS + sx] {
                            for i in 0..3 {
                                sum[i] += c[i];
                            }
                            n += 1.0;
                        }
                    }
                }
                if n > 0.0 {
                    let a = alpha * n / (SS * SS) as f64;
                    let px = &mut self.px[y * self.w + x];
                    for i in 0..3 {
                        px[i] = px[i] * (1.0 - a) + sum[i] / n * a;
                    }
                }
            }
        }
    }

    fn save(&self, path: &Path) {
        let raw: Vec<u8> = (0..self.h)
            .flat_map(|y| {
                std::iter::once(0u8).chain(
                    self.px[y * self.w..(y + 1) * self.w]
                        .iter()
                        .flat_map(|c| c.map(|v| v.round().clamp(0.0, 255.0) as u8)),
                )
            })
            .collect();
        std::fs::write(path, png(self.w as u32, self.h as u32, &raw)).expect("write png");
    }
}

fn mix(a: Rgb, b: Rgb, f: f64) -> Rgb {
    [a[0] + (b[0] - a[0]) * f, a[1] + (b[1] - a[1]) * f, a[2] + (b[2] - a[2]) * f]
}

/// Draws the mesh like `RoadMeshLayer` and `MarkingLayer` do at this scale.
fn draw(mesh: &RoadMesh, c: &mut Canvas) {
    // The same values as ui/src/map/roadStyle.ts.
    let kerb_px = (0.4 * px_per_m()).max(2.5);
    let bridge_px = (1.5 * kerb_px).max(3.0);
    let offset = (3.0 * px_per_m()).max(3.0);
    let shift = V2::new(offset * 0.6, -offset * 0.8);
    let spread = (0.8 * px_per_m()).max(1.5);
    let marking_grow = ((1.3 - 0.12 * px_per_m()) / 2.0).max(0.0);
    let mut levels: Vec<i8> = mesh.fills.iter().map(|f| f.level).collect();
    levels.sort_unstable();
    levels.dedup();
    for level in levels {
        let fills: Vec<_> = mesh.fills.iter().filter(|f| f.level == level).collect();
        let bridge = level > 0;
        let view = c.view();
        let grown_kind =
            |islands: bool, grow: &dyn Fn(f64) -> f64, shift: V2, colour: &dyn Fn(f64) -> Rgb| -> Vec<(Tri, Rgb)> {
                fills
                    .iter()
                    .filter(|f| (f.kind == FillKind::Island) == islands)
                    .flat_map(|f| {
                        f.triangles.iter().map(move |t| {
                            let lift_avg = t.iter().map(|&i| f64::from(f.lift[i as usize])).sum::<f64>() / 3.0;
                            let tri = t.map(|i| {
                                let i = i as usize;
                                let lift = f64::from(f.lift[i]);
                                let g = grow(lift);
                                let mut o = f.outward[i];
                                if g > 6.0 && o.len() > 1.4 {
                                    o = o * (1.4 / o.len());
                                }
                                view.to_px(f.vertices[i], V2::new(o.x * g + shift.x * lift, o.y * g + shift.y * lift))
                            });
                            (tri, colour(lift_avg))
                        })
                    })
                    .collect()
            };
        let grown =
            |grow: &dyn Fn(f64) -> f64, shift: V2, colour: &dyn Fn(f64) -> Rgb| grown_kind(false, grow, shift, colour);
        if bridge {
            let passes = ((spread / 1.5).ceil() as usize).clamp(4, 10);
            for k in 0..passes {
                let s = spread * (passes - k) as f64 / passes as f64;
                let tris = grown(&|l| kerb_px + (bridge_px + s - kerb_px) * l, shift, &|_| [0.0; 3]);
                c.paint(&tris, 0.3 / passes as f64);
            }
        }
        if level >= 0 {
            let lift_px = if bridge { bridge_px } else { kerb_px };
            let tris = grown(&|l| kerb_px + (lift_px - kerb_px) * l, V2::default(), &|l| {
                if bridge { mix(KERB, BRIDGE_KERB, l) } else { KERB }
            });
            c.paint(&tris, 1.0);
        }
        let surface = if level < 0 { mix(ASPHALT, BG, 0.5) } else { ASPHALT };
        let tris = grown(&|_| 0.0, V2::default(), &|_| surface);
        c.paint(&tris, 1.0);
        // Medians: their own kerb, then green.
        let tris = grown_kind(true, &|_| kerb_px, V2::default(), &|_| KERB);
        c.paint(&tris, 1.0);
        let tris = grown_kind(true, &|_| 0.0, V2::default(), &|_| MEDIAN);
        c.paint(&tris, 1.0);
        for arrows in [false, true] {
            let marks: Vec<(Tri, Rgb)> = mesh
                .markings
                .iter()
                .filter(|m| m.level == level && (m.color == ARROW_COLOR) == arrows)
                .flat_map(|m| {
                    let colour = if m.color == 1 { YELLOW } else { WHITE };
                    m.triangles.iter().map(move |t| {
                        (t.map(|i| view.to_px(m.vertices[i as usize], m.side[i as usize] * marking_grow)), colour)
                    })
                })
                .collect();
            // Flow arrows are faint (ui/src/map/roadStyle.ts ARROW_OPACITY).
            c.paint(&marks, if arrows { 0.28 } else { 1.0 });
        }
    }
}

fn props(class: &str, fwd: u8, back: u8, level: i8) -> RoadProps {
    RoadProps { class: class.into(), lanes_forward: fwd, lanes_backward: back, level }
}

fn edit(m: RoadModel, e: Edit, keys: &Style) -> RoadModel {
    tm_roads::apply(&m, &e, keys).expect("edit").model
}

fn road(m: RoadModel, pts: &[(f64, f64)], p: RoadProps, keys: &Style) -> RoadModel {
    edit(
        m,
        Edit::AddRoad {
            points: pts.iter().map(|&(x, y)| V2::new(x, y)).collect(),
            props: p,
            snap_m: 3.0,
            start_slot: None,
            end_slot: None,
            start_align: None,
            end_align: None,
            ramp_taper_m: None,
        },
        keys,
    )
}

/// A road attached to lanes of another road's end: (road, its `to` end, first lane, lanes).
fn branch(
    m: RoadModel,
    pts: &[(f64, f64)],
    class: &str,
    start: Option<(u32, bool, u8, u8)>,
    end: Option<(u32, bool, u8, u8)>,
    keys: &Style,
) -> RoadModel {
    let slot =
        |s: Option<(u32, bool, u8, u8)>| s.map(|(road, at_end, first, count)| LaneSlot { road, at_end, first, count });
    edit(
        m,
        Edit::AddRoad {
            points: pts.iter().map(|&(x, y)| V2::new(x, y)).collect(),
            props: props(class, 1, 1, 0),
            snap_m: 0.0,
            start_slot: slot(start),
            end_slot: slot(end),
            start_align: None,
            end_align: None,
            ramp_taper_m: None,
        },
        keys,
    )
}

/// A road whose end is placed beside a narrower road's free end (`align` looking out of its end).
fn beside(m: RoadModel, pts: &[(f64, f64)], p: RoadProps, align: Align, keys: &Style) -> RoadModel {
    edit(
        m,
        Edit::AddRoad {
            points: pts.iter().map(|&(x, y)| V2::new(x, y)).collect(),
            props: p,
            snap_m: 0.0,
            start_slot: None,
            end_slot: None,
            start_align: None,
            end_align: Some(align),
            ramp_taper_m: None,
        },
        keys,
    )
}

/// A road attached to lanes of another road's end, with its own lanes (as the Sandbox sends it).
fn on_lanes(m: RoadModel, pts: &[(f64, f64)], p: RoadProps, start: LaneSlot, keys: &Style) -> RoadModel {
    edit(
        m,
        Edit::AddRoad {
            points: pts.iter().map(|&(x, y)| V2::new(x, y)).collect(),
            props: p,
            snap_m: 0.0,
            start_slot: Some(start),
            end_slot: None,
            start_align: None,
            end_align: None,
            ramp_taper_m: None,
        },
        keys,
    )
}

/// A road drawn without snapping (as OpenStreetMap data arrives).
fn loose(m: RoadModel, pts: &[(f64, f64)], p: RoadProps, keys: &Style) -> RoadModel {
    edit(
        m,
        Edit::AddRoad {
            points: pts.iter().map(|&(x, y)| V2::new(x, y)).collect(),
            props: p,
            snap_m: 0.0,
            start_slot: None,
            end_slot: None,
            start_align: None,
            end_align: None,
            ramp_taper_m: None,
        },
        keys,
    )
}

fn main() {
    let profile = tm_profile::load(tm_profile::BUILT_IN_PL, "pl.json").expect("profile");
    let style = Style::from_profile(&profile);
    let k = &style;
    let out = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../target/screenshots/sandbox");
    std::fs::create_dir_all(&out).expect("folder");

    let mut scenes: Vec<(&str, RoadModel, V2, V2)> = Vec::new();
    if let Some(file) = std::env::args().nth(1) {
        let model: RoadModel =
            serde_json::from_str(&std::fs::read_to_string(&file).expect("read")).expect("model json");
        let pts: Vec<V2> = model.nodes.iter().map(|n| n.at).collect();
        let min = V2::new(
            pts.iter().map(|p| p.x).fold(f64::INFINITY, f64::min) - 30.0,
            pts.iter().map(|p| p.y).fold(f64::INFINITY, f64::min) - 30.0,
        );
        let max = V2::new(
            pts.iter().map(|p| p.x).fold(f64::NEG_INFINITY, f64::max) + 30.0,
            pts.iter().map(|p| p.y).fold(f64::NEG_INFINITY, f64::max) + 30.0,
        );
        scenes.push(("model", model, min, max));
    } else {
        let e = RoadModel::default;
        scenes.push((
            "1-straight",
            road(e(), &[(0.0, 0.0), (120.0, 0.0)], props("G", 1, 1, 0), k),
            V2::new(-10.0, -25.0),
            V2::new(130.0, 25.0),
        ));
        scenes.push((
            "2-curve",
            road(e(), &[(0.0, 0.0), (70.0, 0.0), (70.0, 70.0)], props("Z", 1, 1, 0), k),
            V2::new(-10.0, -15.0),
            V2::new(85.0, 80.0),
        ));
        let t = road(
            road(e(), &[(-70.0, 0.0), (70.0, 0.0)], props("G", 1, 1, 0), k),
            &[(0.0, 60.0), (0.0, 1.0)],
            props("L", 1, 1, 0),
            k,
        );
        scenes.push(("3-t-junction", t, V2::new(-60.0, -20.0), V2::new(60.0, 60.0)));
        let x = road(
            road(e(), &[(-70.0, 0.0), (70.0, 0.0)], props("GP", 2, 2, 0), k),
            &[(0.0, -60.0), (0.0, 60.0)],
            props("Z", 1, 1, 0),
            k,
        );
        scenes.push(("4-crossroads", x, V2::new(-60.0, -50.0), V2::new(60.0, 50.0)));
        let r = road(
            road(e(), &[(-90.0, 0.0), (90.0, 0.0)], props("Z", 1, 1, 0), k),
            &[(0.0, -90.0), (0.0, 90.0)],
            props("L", 1, 1, 0),
            k,
        );
        let r = edit(r, Edit::AddRoundabout { centre: V2::default(), radius_m: 16.0, props: props("Z", 1, 0, 0) }, k);
        scenes.push(("5-roundabout", r, V2::new(-55.0, -55.0), V2::new(55.0, 55.0)));
        let l = road(e(), &[(0.0, 0.0), (220.0, 0.0)], props("G", 1, 1, 0), k);
        let id = l.roads[0].id;
        let l = edit(l, Edit::SplitRoad { id, at: V2::new(90.0, 0.0) }, k);
        let second = l.roads.iter().find(|r| r.id != id).map(|r| r.id).unwrap_or(id);
        let l = edit(l, Edit::SetRoad { id: second, props: props("G", 2, 1, 0) }, k);
        scenes.push(("6-lane-change", l, V2::new(20.0, -20.0), V2::new(200.0, 20.0)));
        let b = road(e(), &[(-120.0, -50.0), (-120.0, 50.0)], props("L", 1, 1, 0), k);
        let b = road(b, &[(120.0, -50.0), (120.0, 50.0)], props("L", 1, 1, 0), k);
        let b = road(b, &[(0.0, -70.0), (0.0, 70.0)], props("G", 2, 2, 0), k);
        let b = road(b, &[(-120.0, 0.0), (120.0, 0.0)], props("G", 1, 1, 1), k);
        scenes.push(("7-bridge", b, V2::new(-130.0, -50.0), V2::new(130.0, 50.0)));
        // Every class side by side at its standard lanes (D, L, Z, G one lane each way; GP, S two).
        let mut classes = e();
        for (i, (class, lanes)) in [("D", 1), ("L", 1), ("Z", 1), ("G", 1), ("GP", 2), ("S", 2)].into_iter().enumerate()
        {
            let x = 12.0 + 32.0 * i as f64 + if i >= 4 { 10.0 * (i - 3) as f64 } else { 0.0 };
            classes = road(classes, &[(x, -45.0), (x, 45.0)], props(class, lanes, lanes, 0), k);
        }
        scenes.push(("c-classes", classes, V2::new(-5.0, -40.0), V2::new(225.0, 40.0)));
        let d = road(e(), &[(0.0, 0.0), (90.0, 0.0)], props("D", 4, 2, 0), k);
        scenes.push(("c-d-4-plus-2", d, V2::new(5.0, -18.0), V2::new(85.0, 18.0)));
        // A merge: a one-way G road loses its right lane (P-1c over the taper and beyond).
        let mg = road(e(), &[(0.0, 0.0), (240.0, 0.0)], props("G", 3, 0, 0), k);
        let id = mg.roads[0].id;
        let mg = edit(mg, Edit::SplitRoad { id, at: V2::new(120.0, 0.0) }, k);
        let second = mg.roads.iter().find(|r| r.id != id).map(|r| r.id).unwrap_or(id);
        let mg = edit(mg, Edit::SetRoad { id: second, props: props("G", 2, 0, 0) }, k);
        scenes.push(("c-merge", mg, V2::new(30.0, -20.0), V2::new(220.0, 20.0)));
        let bs = road(e(), &[(-120.0, -50.0), (-120.0, 50.0)], props("Z", 1, 1, 0), k);
        let bs = road(bs, &[(120.0, -50.0), (120.0, 50.0)], props("Z", 1, 1, 0), k);
        let bs = road(bs, &[(0.0, -70.0), (0.0, 70.0)], props("GP", 2, 2, 0), k);
        let bs = road(bs, &[(-120.0, 0.0), (120.0, 0.0)], props("G", 1, 1, 1), k);
        scenes.push(("c-bridge", bs, V2::new(-130.0, -50.0), V2::new(130.0, 50.0)));
        // Splits and merges at lane level.
        let dual = road(e(), &[(0.0, 0.0), (120.0, 0.0)], props("GP", 2, 2, 0), k);
        let t = dual.roads[0].id;
        let dual = branch(dual, &[(120.0, 6.0), (220.0, 55.0)], "GP", Some((t, true, 0, 2)), None, k);
        let dual = branch(dual, &[(120.0, -6.0), (220.0, -55.0)], "GP", Some((t, true, 2, 2)), None, k);
        scenes.push(("s-divided-split", dual, V2::new(60.0, -45.0), V2::new(215.0, 45.0)));
        let four = road(e(), &[(0.0, 0.0), (100.0, 0.0)], props("G", 4, 0, 0), k);
        let t = four.roads[0].id;
        let four22 = branch(four.clone(), &[(100.0, 5.0), (200.0, 50.0)], "G", Some((t, true, 0, 2)), None, k);
        let four22 = branch(four22, &[(100.0, -5.0), (200.0, -50.0)], "G", Some((t, true, 2, 2)), None, k);
        scenes.push(("s-four-lanes-2-2", four22, V2::new(50.0, -40.0), V2::new(200.0, 40.0)));
        let four31 = branch(four, &[(100.0, 2.0), (210.0, 20.0)], "G", Some((t, true, 0, 3)), None, k);
        let four31 = branch(four31, &[(100.0, -6.0), (190.0, -60.0)], "Z", Some((t, true, 3, 1)), None, k);
        scenes.push(("s-four-lanes-3-1", four31, V2::new(50.0, -45.0), V2::new(200.0, 35.0)));
        let mrg = road(e(), &[(100.0, 0.0), (200.0, 0.0)], props("G", 4, 0, 0), k);
        let t = mrg.roads[0].id;
        let mrg = branch(mrg, &[(0.0, -50.0), (100.0, -5.0)], "G", None, Some((t, false, 0, 2)), k);
        let mrg = branch(mrg, &[(0.0, 50.0), (100.0, 5.0)], "G", None, Some((t, false, 2, 2)), k);
        scenes.push(("s-merge", mrg, V2::new(0.0, -40.0), V2::new(150.0, 40.0)));
        // A divided road continuing as a 1 + 1 road: the median ends with a nose, then an excluded area.
        let narrowing = road(e(), &[(0.0, 0.0), (120.0, 0.0)], props("GP", 2, 2, 0), k);
        let narrowing = road(narrowing, &[(120.0, 0.0), (220.0, 30.0)], props("L", 1, 1, 0), k);
        scenes.push(("s-divided-to-single", narrowing, V2::new(40.0, -25.0), V2::new(200.0, 35.0)));
        // The user's fourth check (C3.1): a sharp corner drawn as two roads, a narrow road splitting
        // into its two directions, side roads at angles other than 90° (leaving and joining).
        for (name, class) in [("b-corner-l", "L"), ("b-corner-g", "G")] {
            let c = road(e(), &[(0.0, -80.0), (0.0, 0.0)], props(class, 1, 1, 0), k);
            let c = road(c, &[(0.0, 0.0), (90.0, 0.0)], props(class, 1, 1, 0), k);
            scenes.push((name, c, V2::new(-30.0, -70.0), V2::new(70.0, 25.0)));
        }
        // As drawn with lane snapping: the new road picks every lane of the road end.
        let cs = road(e(), &[(90.0, 0.0), (0.0, 0.0)], props("L", 1, 1, 0), k);
        let t = cs.roads[0].id;
        let cs = branch(cs, &[(0.0, 0.0), (0.0, -80.0)], "L", Some((t, true, 0, 2)), None, k);
        scenes.push(("b-corner-lanes", cs, V2::new(-30.0, -70.0), V2::new(70.0, 25.0)));
        // Two lanes turning off at 90°, two going on.
        let b90 = road(e(), &[(0.0, 0.0), (100.0, 0.0)], props("G", 4, 0, 0), k);
        let t = b90.roads[0].id;
        let b90 = branch(b90, &[(100.0, 3.5), (220.0, 3.5)], "G", Some((t, true, 0, 2)), None, k);
        let b90 = branch(b90, &[(100.0, -3.5), (100.0, -110.0)], "G", Some((t, true, 2, 2)), None, k);
        scenes.push(("b-branch-90", b90, V2::new(40.0, -100.0), V2::new(200.0, 25.0)));
        // A fast road (GP) exit: a long, narrow hatched gore.
        let gp = road(e(), &[(0.0, 0.0), (100.0, 0.0)], props("GP", 4, 0, 0), k);
        let t = gp.roads[0].id;
        let gp = branch(gp, &[(100.0, 7.0), (260.0, 60.0)], "GP", Some((t, true, 0, 2)), None, k);
        let gp = branch(gp, &[(100.0, -7.0), (260.0, -60.0)], "GP", Some((t, true, 2, 2)), None, k);
        scenes.push(("b-fast-exit", gp, V2::new(60.0, -35.0), V2::new(230.0, 35.0)));
        let narrow = road(e(), &[(0.0, -80.0), (0.0, 0.0)], props("L", 1, 1, 0), k);
        let t = narrow.roads[0].id;
        let narrow = branch(narrow, &[(-70.0, 40.0), (-25.0, 30.0), (-2.0, 0.0)], "L", None, Some((t, true, 0, 1)), k);
        let narrow = branch(narrow, &[(2.0, 0.0), (25.0, 30.0), (70.0, 40.0)], "L", Some((t, true, 1, 1)), None, k);
        scenes.push(("b-split-narrow", narrow, V2::new(-60.0, -40.0), V2::new(60.0, 45.0)));
        for (dir, out) in [("leave", true), ("join", false)] {
            let mut m = road(e(), &[(-40.0, 0.0), (460.0, 0.0)], props("G", 1, 1, 0), k);
            for (i, deg) in [15.0_f64, 30.0, 45.0, 60.0, 75.0].into_iter().enumerate() {
                let x = 20.0 + 90.0 * i as f64;
                let (s, c) = deg.to_radians().sin_cos();
                let far = (x + 70.0 * c, 70.0 * s);
                let pts = if out { [(x, 0.0), far] } else { [far, (x, 0.0)] };
                m = road(m, &pts, props("L", 1, 1, 0), k);
            }
            scenes.push((
                if out { "b-angles-leave" } else { "b-angles-join" },
                m,
                V2::new(-20.0, -25.0),
                V2::new(440.0, 75.0),
            ));
            let _ = dir;
        }
        // Ramps (C3.3): one-way roads meeting a road at a shallow angle on the right of its
        // traffic join or leave it along an added lane.
        let ramp = props("Z", 1, 0, 0);
        let on = road(e(), &[(0.0, 0.0), (420.0, 0.0)], props("G", 2, 0, 0), k);
        let on = road(on, &[(-20.0, -50.0), (100.0, 0.0)], ramp.clone(), k);
        scenes.push(("r-on-ramp", on.clone(), V2::new(40.0, -40.0), V2::new(330.0, 20.0)));
        let off = road(e(), &[(0.0, 0.0), (420.0, 0.0)], props("G", 2, 0, 0), k);
        let off = road(off, &[(200.0, 0.0), (420.0, -60.0)], ramp.clone(), k);
        scenes.push(("r-off-ramp", off, V2::new(90.0, -40.0), V2::new(400.0, 20.0)));
        // A two-way road: an on-ramp for the eastbound traffic (from the south), an off-ramp for the
        // westbound traffic (to the north).
        let two = road(e(), &[(0.0, 0.0), (600.0, 0.0)], props("G", 1, 1, 0), k);
        let two = road(two, &[(-20.0, -50.0), (100.0, 0.0)], ramp.clone(), k);
        let two = road(two, &[(450.0, 0.0), (230.0, 60.0)], ramp.clone(), k);
        scenes.push(("r-two-way", two, V2::new(40.0, -40.0), V2::new(560.0, 45.0)));
        // A motorway: long acceleration and deceleration lanes.
        let a = road(e(), &[(0.0, 0.0), (1100.0, 0.0)], props("A", 2, 0, 0), k);
        let a = road(a, &[(-60.0, -60.0), (120.0, 0.0)], props("A", 1, 0, 0), k);
        let a = road(a, &[(560.0, 0.0), (1060.0, -70.0)], props("A", 1, 0, 0), k);
        scenes.push(("r-motorway", a, V2::new(60.0, -50.0), V2::new(1060.0, 25.0)));
        // Joining a 2-lane road to a 3-lane road (2 lanes eastwards, 1 westwards), aligned to the
        // left edge, centred and to the right edge (rows from the top), in both drawing orders.
        let wide = props("G", 2, 1, 0);
        let rows = [(Some(Align::Left), 0.0, (1, 1)), (None, -40.0, (1, 1)), (Some(Align::Right), -80.0, (2, 0))];
        let mut wide_first = e();
        let mut narrow_first = e();
        for (align, y, (f, b)) in rows {
            // The 3-lane road first, then the 2-lane road from its end.
            wide_first = road(wide_first, &[(0.0, y), (100.0, y)], wide.clone(), k);
            let w = wide_first.roads.last().map(|r| r.id).unwrap_or_default();
            wide_first = match align {
                // Looking out of the 3-lane road's end, its lanes left to right: westbound, then
                // the two eastbound ones.
                Some(a) => {
                    let first = if a == Align::Left { 0 } else { 1 };
                    // On from the middle of the picked lanes (as snapping draws it): 3 × 3.5 m
                    // lanes and 0.5 m shoulders (kept on both sides) put it 1.75 m to the side.
                    let side = if a == Align::Left { 1.75 } else { -1.75 };
                    on_lanes(
                        wide_first,
                        &[(100.0, y + side), (200.0, y + side)],
                        props("G", f, b, 0),
                        LaneSlot { road: w, at_end: true, first, count: 2 },
                        k,
                    )
                }
                None => road(wide_first, &[(100.0, y), (200.0, y)], props("G", f, b, 0), k),
            };
            // The 2-lane road first, then the 3-lane road ending on it.
            narrow_first = road(narrow_first, &[(100.0, y), (200.0, y)], props("G", f, b, 0), k);
            narrow_first = match align {
                Some(a) => beside(narrow_first, &[(0.0, y), (100.0, y)], wide.clone(), a, k),
                None => road(narrow_first, &[(0.0, y), (100.0, y)], wide.clone(), k),
            };
        }
        scenes.push(("w-align-wide-first", wide_first, V2::new(30.0, -95.0), V2::new(170.0, 15.0)));
        scenes.push(("w-align-narrow-first", narrow_first.clone(), V2::new(30.0, -95.0), V2::new(170.0, 15.0)));
        // A road attached to the open lane end left by the left-aligned join (narrow drawn first).
        let open = narrow_first;
        // The first 3-lane road is the top row's (aligned left): its free lane is the right one.
        let port_road = open
            .roads
            .iter()
            .find(|r| (r.props.lanes_forward, r.props.lanes_backward) == (2, 1))
            .map(|r| r.id)
            .unwrap_or_default();
        let open = on_lanes(
            open,
            &[(100.0, -4.0), (190.0, -30.0)],
            props("Z", 1, 0, 0),
            LaneSlot { road: port_road, at_end: true, first: 2, count: 1 },
            k,
        );
        scenes.push(("w-open-lane", open, V2::new(30.0, -35.0), V2::new(170.0, 15.0)));
        // Careless drawing, without snapping (as OSM data arrives).
        let main = || road(e(), &[(-80.0, 0.0), (80.0, 0.0)], props("G", 1, 1, 0), k);
        let near = loose(main(), &[(10.0, 60.0), (10.0, 5.5)], props("L", 1, 1, 0), k);
        scenes.push(("x-ends-near-a-road", near, V2::new(-40.0, -20.0), V2::new(60.0, 40.0)));
        let over = loose(main(), &[(10.0, 60.0), (10.0, -2.5)], props("L", 1, 1, 0), k);
        scenes.push(("x-overshoots-a-road", over, V2::new(-40.0, -20.0), V2::new(60.0, 40.0)));
        let three = loose(e(), &[(-60.0, 0.0), (0.0, 0.0)], props("G", 1, 1, 0), k);
        let three = loose(three, &[(60.0, 10.0), (2.0, 1.0)], props("G", 1, 1, 0), k);
        let three = loose(three, &[(5.0, -60.0), (1.0, -2.0)], props("Z", 1, 1, 0), k);
        scenes.push(("x-three-almost-one-point", three, V2::new(-45.0, -40.0), V2::new(45.0, 35.0)));
        let shallow = road(main(), &[(70.0, 12.0), (0.0, 0.0)], props("L", 1, 1, 0), k);
        scenes.push(("x-shallow-angle", shallow, V2::new(-40.0, -20.0), V2::new(75.0, 25.0)));
        let ring =
            edit(e(), Edit::AddRoundabout { centre: V2::default(), radius_m: 16.0, props: props("Z", 1, 0, 0) }, k);
        let ring = loose(ring, &[(70.0, 3.0), (21.0, 2.0)], props("L", 1, 1, 0), k);
        scenes.push(("x-next-to-a-roundabout", ring, V2::new(-30.0, -30.0), V2::new(70.0, 30.0)));
        let close = road(main(), &[(0.0, 60.0), (0.0, 0.0)], props("L", 1, 1, 0), k);
        let close = road(close, &[(8.0, -60.0), (8.0, 0.0)], props("L", 1, 1, 0), k);
        scenes.push(("x-junctions-close-together", close, V2::new(-40.0, -40.0), V2::new(50.0, 40.0)));
        // Harder cases.
        let s = road(
            road(e(), &[(-80.0, 0.0), (80.0, 0.0)], props("G", 1, 1, 0), k),
            &[(-50.0, -60.0), (40.0, 60.0)],
            props("L", 1, 1, 0),
            k,
        );
        scenes.push(("8-skewed", s, V2::new(-70.0, -50.0), V2::new(70.0, 50.0)));
        let y = road(e(), &[(-90.0, 0.0), (0.0, 0.0)], props("G", 1, 1, 0), k);
        let y = road(y, &[(0.0, 0.0), (80.0, 45.0)], props("G", 1, 1, 0), k);
        let y = road(y, &[(0.0, 0.0), (80.0, -45.0)], props("Z", 1, 1, 0), k);
        let y = road(y, &[(-40.0, 0.0), (20.0, -30.0)], props("D", 1, 1, 0), k);
        scenes.push(("9-y-and-sharp", y, V2::new(-80.0, -50.0), V2::new(70.0, 50.0)));
        let j = road(e(), &[(-80.0, 0.0), (0.0, 0.0)], props("Z", 1, 1, 0), k);
        let j = road(j, &[(0.0, 0.0), (60.0, 35.0)], props("Z", 1, 1, 0), k);
        let j = road(j, &[(60.0, 35.0), (60.0, 90.0)], props("Z", 1, 1, 0), k);
        scenes.push(("10-joined-at-angles", j, V2::new(-60.0, -20.0), V2::new(80.0, 95.0)));
        let r2 = road(
            road(e(), &[(-100.0, 0.0), (100.0, 0.0)], props("GP", 2, 2, 0), k),
            &[(0.0, -100.0), (0.0, 100.0)],
            props("G", 1, 1, 0),
            k,
        );
        let r2 = road(r2, &[(-70.0, -70.0), (-15.0, -15.0)], props("L", 1, 1, 0), k);
        let r2 = edit(r2, Edit::AddRoundabout { centre: V2::default(), radius_m: 24.0, props: props("G", 2, 0, 0) }, k);
        scenes.push(("11-two-lane-roundabout", r2, V2::new(-70.0, -70.0), V2::new(70.0, 70.0)));
        let tight = road(e(), &[(0.0, 0.0), (20.0, 0.0), (20.0, 20.0)], props("G", 2, 2, 0), k);
        scenes.push(("12-tight-curve", tight, V2::new(-10.0, -20.0), V2::new(45.0, 30.0)));
        let short = road(
            road(e(), &[(-60.0, 0.0), (60.0, 0.0)], props("G", 1, 1, 0), k),
            &[(-6.0, -50.0), (-6.0, 50.0)],
            props("L", 1, 1, 0),
            k,
        );
        let short = road(short, &[(6.0, -50.0), (6.0, 50.0)], props("L", 1, 1, 0), k);
        scenes.push(("13-close-junctions", short, V2::new(-40.0, -30.0), V2::new(40.0, 30.0)));
    }
    let only = std::env::var("ONLY").unwrap_or_default();
    let view: Option<Vec<f64>> =
        std::env::var("VIEW").ok().map(|v| v.split(',').filter_map(|x| x.parse().ok()).collect());
    for (name, model, mut min, mut max) in scenes {
        if !name.contains(&only) {
            continue;
        }
        if let Some(v) = view.as_ref().filter(|v| v.len() == 4) {
            (min, max) = (V2::new(v[0], v[1]), V2::new(v[2], v[3]));
        }
        let mesh = tm_roads::build(&model, &style, SANDBOX_ORIGIN);
        if std::env::var("DEBUG_LIFT").is_ok() {
            for f in mesh.fills.iter().filter(|f| f.level > 0) {
                eprintln!("{name} level {} lifts {:?}", f.level, f.lift.iter().step_by(4).collect::<Vec<_>>());
            }
        }
        let mut c = Canvas::new(min, max);
        draw(&mesh, &mut c);
        let path = out.join(format!("{name}.png"));
        c.save(&path);
        println!(
            "{name}: {} problem(s), {} junction(s) → {}",
            mesh.report.issues.len(),
            mesh.stats.junctions,
            path.display()
        );
    }
}

/// A PNG (8-bit RGB) with stored (uncompressed) deflate blocks.
fn png(w: u32, h: u32, raw: &[u8]) -> Vec<u8> {
    let crc_table: Vec<u32> =
        (0..256u32).map(|n| (0..8).fold(n, |c, _| if c & 1 != 0 { 0xEDB8_8320 ^ (c >> 1) } else { c >> 1 })).collect();
    let crc =
        |data: &[u8]| !data.iter().fold(!0u32, |c, &b| crc_table[((c ^ u32::from(b)) & 0xFF) as usize] ^ (c >> 8));
    let mut out = b"\x89PNG\r\n\x1a\n".to_vec();
    let mut chunk = |kind: &[u8], data: &[u8]| {
        out.extend_from_slice(&(data.len() as u32).to_be_bytes());
        let mut body = kind.to_vec();
        body.extend_from_slice(data);
        out.extend_from_slice(&body);
        out.extend_from_slice(&crc(&body).to_be_bytes());
    };
    let mut ihdr = Vec::new();
    ihdr.extend_from_slice(&w.to_be_bytes());
    ihdr.extend_from_slice(&h.to_be_bytes());
    ihdr.extend_from_slice(&[8, 2, 0, 0, 0]);
    chunk(b"IHDR", &ihdr);
    let mut z = vec![0x78, 0x01];
    let blocks: Vec<&[u8]> = raw.chunks(65_535).collect();
    for (i, b) in blocks.iter().enumerate() {
        z.push(u8::from(i + 1 == blocks.len()));
        z.extend_from_slice(&(b.len() as u16).to_le_bytes());
        z.extend_from_slice(&(!(b.len() as u16)).to_le_bytes());
        z.extend_from_slice(b);
    }
    let (mut a, mut b) = (1u32, 0u32);
    for &byte in raw {
        a = (a + u32::from(byte)) % 65_521;
        b = (b + a) % 65_521;
    }
    z.extend_from_slice(&((b << 16) | a).to_be_bytes());
    chunk(b"IDAT", &z);
    chunk(b"IEND", &[]);
    out
}
