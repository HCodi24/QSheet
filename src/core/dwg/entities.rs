//! Walks the entities of a drawing: blocks and referenced drawings are expanded in place.

use super::shapes::Map;
use super::{Drawing, Fill, MAX_DEPTH};
use acadrust::{CadDocument, DwgReader, EntityType};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::rc::Rc;

pub(super) struct Builder {
    /// Where the drawing lives: referenced drawings are looked up around it.
    pub(super) folder: PathBuf,
    pub(super) loaded: HashMap<PathBuf, Option<Rc<CadDocument>>>,
    pub(super) out: Drawing,
}

impl Builder {
    /// The file an xref points to. The stored path is relative to where the author saved the
    /// drawing, which is rarely where it is now, so the usual neighbours are tried too.
    pub(super) fn xref(&mut self, stored: &str) -> Option<Rc<CadDocument>> {
        let mut name = Path::new(stored).file_name()?.to_owned();
        if Path::new(&name).extension().is_none() {
            name.push(".dwg");
        }
        let up = self.folder.parent().map(Path::to_path_buf).unwrap_or_default();
        let candidates = [
            self.folder.join(stored),
            self.folder.join("Xref").join(&name),
            self.folder.join(&name),
            up.join("Xref").join(&name),
        ];
        let found = candidates.into_iter().find(|c| c.is_file());
        let Some(found) = found else {
            let shown = name.to_string_lossy().into_owned();
            if !self.out.missing.contains(&shown) {
                self.out.missing.push(shown);
            }
            return None;
        };
        self.loaded
            .entry(found.clone())
            .or_insert_with(|| {
                DwgReader::from_file(&found).and_then(|mut r| r.read()).ok().map(Rc::new)
            })
            .clone()
    }

    pub(super) fn entities<'b>(&mut self, document: &CadDocument, list: impl Iterator<Item = &'b EntityType>, map: &Map, depth: u32) {
        for entity in list {
            let layer = self.layer(&entity.common().layer);
            match entity {
                EntityType::Line(l) => {
                    self.line(map, layer, [l.start.x, l.start.y], [l.end.x, l.end.y])
                }
                EntityType::LwPolyline(p) => {
                    let v: Vec<_> = p.vertices.iter().map(|v| ([v.location.x, v.location.y], v.bulge)).collect();
                    self.bulged(map, layer, &v, p.is_closed);
                }
                EntityType::Arc(a) => {
                    self.arc(map, layer, [a.center.x, a.center.y], a.radius, a.start_angle, a.end_angle)
                }
                EntityType::Circle(c) => {
                    self.arc(map, layer, [c.center.x, c.center.y], c.radius, 0.0, std::f64::consts::TAU)
                }
                EntityType::Insert(i) if depth < MAX_DEPTH => {
                    let (sx, sy) = (i.x_scale(), i.y_scale());
                    let (s, c) = i.rotation.sin_cos();
                    let here = Map([sx * c, sx * s, -sy * s, sy * c, i.insert_point.x, i.insert_point.y]);
                    // shortcut: block base points and MINSERT arrays are ignored
                    let inner = map.after(&here);
                    let path = document.block_records.get(&i.block_name).map(|b| b.xref_path.clone());
                    match path.filter(|p| !p.is_empty()) {
                        Some(stored) => {
                            if let Some(other) = self.xref(&stored) {
                                self.entities(&other, other.model_space_entities(), &inner, depth + 1);
                            }
                        }
                        None => {
                            self.entities(document, document.entities_in_block(&i.block_name), &inner, depth + 1)
                        }
                    }
                    for a in i.attributes.iter().filter(|a| a.is_visible()) {
                        self.label(map, layer, [a.insertion_point.x, a.insertion_point.y], a.height, a.rotation, &a.value);
                    }
                }
                // The geometry of a dimension lives in an anonymous block drawn where it stands.
                EntityType::Dimension(d) if depth < MAX_DEPTH => {
                    let block = &d.base().block_name;
                    self.entities(document, document.entities_in_block(block), map, depth + 1);
                }
                EntityType::Text(t) => {
                    self.label(map, layer, [t.insertion_point.x, t.insertion_point.y], t.height, t.rotation, &t.value)
                }
                EntityType::MText(t) => {
                    self.label(map, layer, [t.insertion_point.x, t.insertion_point.y], t.height, t.rotation, &t.value)
                }
                EntityType::Hatch(h) => self.hatch(map, layer, h),
                EntityType::Solid(s) => {
                    let c = |v: &acadrust::types::Vector3| [v.x, v.y];
                    let p = [c(&s.first_corner), c(&s.second_corner), c(&s.fourth_corner), c(&s.third_corner)];
                    // An outline round saved paint would clutter the plan and pass for a door frame.
                    if !self.out.layers[usize::from(layer)].starts_with(super::PAINT_LAYER) {
                        self.path(map, layer, &p, true);
                    }
                    let q = p.map(|[x, y]| map.apply(x, y).map(|v| v as f32));
                    self.out.fills.push(Fill { corners: q, layer });
                }
                EntityType::Leader(l) => {
                    let p: Vec<_> = l.vertices.iter().map(|v| [v.x, v.y]).collect();
                    self.path(map, layer, &p, false);
                }
                EntityType::Polyline3D(l) => {
                    let p: Vec<_> = l.vertices.iter().map(|v| [v.position.x, v.position.y]).collect();
                    self.path(map, layer, &p, l.flags.closed);
                }
                EntityType::Spline(sp) => {
                    // shortcut: a spline is drawn through its fit points, or its control polygon
                    let from = if sp.fit_points.is_empty() { &sp.control_points } else { &sp.fit_points };
                    let p: Vec<_> = from.iter().map(|v| [v.x, v.y]).collect();
                    self.path(map, layer, &p, false);
                }
                EntityType::Ellipse(e) => {
                    let (ax, ay) = (e.major_axis.x, e.major_axis.y);
                    let (bx, by) = (-ay * e.minor_axis_ratio, ax * e.minor_axis_ratio);
                    let sweep = (e.end_parameter - e.start_parameter).rem_euclid(std::f64::consts::TAU);
                    let sweep = if sweep == 0.0 { std::f64::consts::TAU } else { sweep };
                    let p: Vec<_> = (0..=48)
                        .map(|k| {
                            let t = e.start_parameter + sweep * f64::from(k) / 48.0;
                            [e.center.x + ax * t.cos() + bx * t.sin(), e.center.y + ay * t.cos() + by * t.sin()]
                        })
                        .collect();
                    self.path(map, layer, &p, false);
                }
                EntityType::Point(_) | EntityType::Wipeout(_) | EntityType::Viewport(_) => {}
                _ => self.out.skipped += 1,
            }
        }
    }
}
