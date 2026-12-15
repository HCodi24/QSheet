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
    /// Folders the user named for drawings that are not beside this one.
    pub(super) extra: Vec<PathBuf>,
    /// Every drawing found around the file, by lower-case name; built when one is first missed.
    pub(super) index: Option<HashMap<String, PathBuf>>,
    pub(super) loaded: HashMap<PathBuf, Option<Rc<CadDocument>>>,
    pub(super) out: Drawing,
}

/// Folders searched above the drawing's own, so that a project's sibling folders are covered.
const LEVELS_UP: usize = 3;
/// Deepest folder looked into, and most entries visited: a stray huge folder must not stall a read.
const MAX_DEPTH_DOWN: usize = 8;
const MAX_VISITED: usize = 200_000;

/// The drawings under the file's folder, the folders the user named, and the folders above it, by
/// lower-case file name. The nearest one wins when a name occurs twice.
fn drawings_around(folder: &Path, named: &[PathBuf]) -> HashMap<String, PathBuf> {
    let mut roots: Vec<PathBuf> = vec![folder.to_path_buf()];
    roots.extend(named.iter().cloned());
    roots.extend(folder.ancestors().skip(1).take(LEVELS_UP).map(Path::to_path_buf));
    let (mut index, mut seen, mut visited) = (HashMap::new(), Vec::<PathBuf>::new(), 0);
    for root in roots {
        let mut stack = vec![(root, 0)];
        while let Some((dir, depth)) = stack.pop() {
            if seen.contains(&dir) || visited > MAX_VISITED {
                continue;
            }
            seen.push(dir.clone());
            let Ok(entries) = std::fs::read_dir(&dir) else { continue };
            for entry in entries.flatten() {
                visited += 1;
                let path = entry.path();
                if path.is_dir() {
                    if depth < MAX_DEPTH_DOWN {
                        stack.push((path, depth + 1));
                    }
                } else if path.extension().is_some_and(|e| e.eq_ignore_ascii_case("dwg")) {
                    if let Some(name) = path.file_name() {
                        index.entry(name.to_string_lossy().to_lowercase()).or_insert(path);
                    }
                }
            }
        }
    }
    index
}

impl Builder {
    /// The file an xref points to. The stored path is relative to where the author saved the
    /// drawing, which is rarely where it is now, so the usual neighbours are tried too.
    pub(super) fn xref(&mut self, stored: &str) -> Option<Rc<CadDocument>> {
        let mut name = Path::new(stored).file_name()?.to_owned();
        if Path::new(&name).extension().is_none() {
            name.push(".dwg");
        }
        let wanted = name.to_string_lossy().into_owned();
        let found = Some(self.folder.join(stored)).filter(|p| p.is_file()).or_else(|| {
            let (folder, extra) = (&self.folder, &self.extra);
            let index = self.index.get_or_insert_with(|| drawings_around(folder, extra));
            index.get(&wanted.to_lowercase()).cloned()
        });
        let Some(found) = found else {
            if !self.out.missing.contains(&wanted) {
                self.out.missing.push(wanted);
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

    fn note_xref(&mut self, name: &str, state: &'static str) {
        match self.out.xrefs.iter_mut().find(|x| x.name == name) {
            Some(x) => x.count += 1,
            None => self.out.xrefs.push(super::Xref { name: name.to_string(), state, count: 1 }),
        }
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
                    // A bound xref keeps its old path but carries its drawing inside the file, and
                    // that is what is shown: the file named may be gone, or have changed since.
                    let bound = document.entities_in_block(&i.block_name).next().is_some();
                    match path.clone().filter(|p| !p.is_empty() && !bound) {
                        Some(stored) => {
                            let other = self.xref(&stored);
                            self.note_xref(&i.block_name, if other.is_some() { "loaded" } else { "missing" });
                            if let Some(other) = other {
                                self.entities(&other, other.model_space_entities(), &inner, depth + 1);
                            }
                        }
                        None => {
                            if path.as_ref().is_some_and(|p| !p.is_empty()) {
                                self.note_xref(&i.block_name, "bound");
                            }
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
                    let before = self.out.labels.len();
                    self.entities(document, document.entities_in_block(block), map, depth + 1);
                    // A missing block or one without text still has the dimension's own value.
                    if self.out.labels.len() == before {
                        self.dimension_label(map, layer, d);
                    }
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
