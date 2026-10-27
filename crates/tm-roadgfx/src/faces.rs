//! Paved areas enclosed by short roads between junction nodes.
//!
//! Where two dual carriageways cross, OSM has four junction nodes joined by short pieces of road;
//! the small square between them is paved in reality. The short roads form a small planar graph;
//! its bounded faces (walked with the usual "turn as far right as possible" rule) are filled
//! without a kerb, so no island appears in the middle of the junction. Larger enclosed areas,
//! such as the island inside a slip lane, are bounded by longer roads and stay islands.

use crate::geom::{V2, triangulate};
use crate::{Fill, FillKind};
use std::collections::HashMap;

/// A short road piece between two junction nodes (part of a stroke, or a whole one).
pub(crate) struct ShortLink {
    pub from: u32,
    pub to: u32,
    /// Its drawn centreline from `from` to `to`.
    pub pts: Vec<V2>,
    pub hw: f64,
    pub class: u8,
    pub layer: i8,
    pub edge: u32,
}

/// Faces larger than this are real islands, not the middle of a junction.
const MAX_FACE_AREA_M2: f64 = 1200.0;
/// A face is filled only if it is mostly road already: area / perimeter (about half its inner
/// radius) at most this times the half width of the roads around it.
const MAX_FACE_DEPTH: f64 = 1.5;

/// One direction of a short road: from its start node to its end node, or back.
#[derive(Clone, Copy, PartialEq, Eq, Hash)]
struct Half {
    link: usize,
    reversed: bool,
}

pub(crate) fn enclosed_faces(links: &[ShortLink]) -> Vec<Fill> {
    let from = |h: Half| if h.reversed { links[h.link].to } else { links[h.link].from };
    let to = |h: Half| if h.reversed { links[h.link].from } else { links[h.link].to };
    // Direction away from the start of a half, over its first half metre or more.
    let direction = |h: Half| {
        let pts = &links[h.link].pts;
        let ordered: Vec<V2> = if h.reversed { pts.iter().rev().copied().collect() } else { pts.clone() };
        let origin = ordered[0];
        let far = ordered.iter().copied().find(|p| (*p - origin).len() >= 0.5).unwrap_or(ordered[ordered.len() - 1]);
        (far - origin).norm()
    };
    // Outgoing halves at each node, counter-clockwise by direction.
    let mut out: HashMap<u32, Vec<(f64, Half)>> = HashMap::new();
    for i in 0..links.len() {
        for reversed in [false, true] {
            let h = Half { link: i, reversed };
            let d = direction(h);
            out.entry(from(h)).or_default().push((d.y.atan2(d.x), h));
        }
    }
    for list in out.values_mut() {
        list.sort_by(|a, b| a.0.total_cmp(&b.0));
    }
    // After arriving along h, continue with the next outgoing half clockwise from h's reverse,
    // which keeps the face on the left.
    let next = |h: Half| -> Option<Half> {
        let list = out.get(&to(h))?;
        let back = Half { link: h.link, reversed: !h.reversed };
        let k = list.iter().position(|&(_, x)| x == back)?;
        Some(list[(k + list.len() - 1) % list.len()].1)
    };

    let mut seen = std::collections::HashSet::new();
    let mut faces = Vec::new();
    let mut starts: Vec<Half> = out.values().flatten().map(|&(_, h)| h).collect();
    starts.sort_by_key(|h| (h.link, h.reversed));
    for start in starts {
        if seen.contains(&start) {
            continue;
        }
        let mut walk = vec![start];
        seen.insert(start);
        let mut h = start;
        let closed = loop {
            let Some(n) = next(h) else { break false };
            if n == start {
                break true;
            }
            if !seen.insert(n) || walk.len() > 64 {
                break false;
            }
            walk.push(n);
            h = n;
        };
        if !closed || walk.len() < 2 {
            continue;
        }
        let mut ring: Vec<V2> = Vec::new();
        for h in &walk {
            let pts = &links[h.link].pts;
            let ordered: Box<dyn Iterator<Item = &V2>> =
                if h.reversed { Box::new(pts.iter().rev()) } else { Box::new(pts.iter()) };
            ring.extend(ordered.take(pts.len() - 1));
        }
        let area = signed_area(&ring);
        if area < 1.0 || area > MAX_FACE_AREA_M2 {
            continue; // the outside of a group of short roads, or a real island
        }
        let perimeter: f64 = (0..ring.len()).map(|k| (ring[(k + 1) % ring.len()] - ring[k]).len()).sum();
        let half_width = walk.iter().map(|h| links[h.link].hw).sum::<f64>() / walk.len() as f64;
        if area / perimeter > MAX_FACE_DEPTH * half_width {
            continue; // a traffic island between narrow roads
        }
        let triangles = triangulate(&ring);
        let first = &links[walk[0].link];
        let class = walk.iter().map(|h| links[h.link].class).min().unwrap_or(first.class);
        let n = ring.len();
        faces.push(Fill {
            level: first.layer,
            class,
            kind: FillKind::Junction,
            edge: Some(first.edge),
            outward: vec![V2::default(); n],
            line_outward: vec![V2::default(); n],
            lift: vec![if first.layer > 0 { 1.0 } else { 0.0 }; n],
            vertices: ring,
            triangles,
        });
    }
    faces
}

fn signed_area(ring: &[V2]) -> f64 {
    let n = ring.len();
    0.5 * (0..n).map(|k| ring[k].cross(ring[(k + 1) % n])).sum::<f64>()
}
