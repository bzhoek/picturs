use std::ops::Add;

use log::error;
use skia_safe::{Point, Rect, Size};

use crate::diagram::attributes::{ClosedAttributes, OpenAttributes};
use crate::diagram::route::{self, Heading, Terminal};
use crate::diagram::types::{Displacement, Edge, Movement, ObjectEdge, Radius};
use crate::skia::file_fold;

// Enough to find an outline within a hundredth of a pixel, on a line of 10,000 pixels
const HALVINGS: usize = 20;

#[derive(Debug, Clone, PartialEq)]
pub enum ShapeName {
  Box,
  Dot,
  Group,
  Circle,
  Ellipse,
  Cylinder,
  Diamond,
  Text,
  Oval,
  File,
  Arc,
  Arrow,
  Line,
  Path,
}

impl ShapeName {
  pub fn some(name: &str) -> Option<Self> {
    match name {
      "arc" => Some(ShapeName::Arc),
      "box" => Some(ShapeName::Box),
      "group" => Some(ShapeName::Group),
      "ellipse" => Some(ShapeName::Ellipse),
      "cylinder" => Some(ShapeName::Cylinder),
      "circle" => Some(ShapeName::Circle),
      "diamond" => Some(ShapeName::Diamond),
      "file" => Some(ShapeName::File),
      "text" => Some(ShapeName::Text),
      "oval" => Some(ShapeName::Oval),
      _ => None
    }
  }

  /// Without a position these could be ids, so `from line` is not the last line, but `last line` is
  fn positioned(name: &str) -> Option<Self> {
    match name {
      "arrow" => Some(ShapeName::Arrow),
      "dot" => Some(ShapeName::Dot),
      "line" => Some(ShapeName::Line),
      "path" => Some(ShapeName::Path),
      _ => Self::some(name)
    }
  }

  /// The corners around these shapes are not on their outline
  pub(crate) fn outline_edge(&self, edge: &Edge, size: Size, radius: Radius) -> Edge {
    match self {
      ShapeName::Box | ShapeName::Group => edge.on_rounded(size, radius),
      ShapeName::Cylinder => edge.on_cylinder(size, radius),
      ShapeName::File => edge.on_file(size, radius),
      ShapeName::Circle | ShapeName::Ellipse => edge.on_ellipse(),
      ShapeName::Diamond => edge.on_diamond(),
      ShapeName::Oval => edge.on_oval(size),
      _ => edge.clone()
    }
  }
}

impl From<&str> for ShapeName {
  fn from(name: &str) -> Self {
    Self::some(name).unwrap_or_else(|| panic!("unknown shape {}", name))
  }
}

#[derive(Clone, Debug)]
pub(crate) struct IndexedShape {
  name: ShapeName,
  id: Option<String>,
  rect: Rect,
  radius: Radius,
  /// Where a line stops, because the edges of its rectangle can be far from it
  end: Option<Point>,
}

impl IndexedShape {
  fn outline_edge(&self, edge: &Edge) -> Edge {
    self.name.outline_edge(edge, self.rect.size(), self.radius)
  }

  fn contains(&self, point: &Point) -> bool {
    let offset = *point - self.rect.center();
    let (width, height) = (self.rect.width() / 2., self.rect.height() / 2.);
    let (x, y) = (offset.x.abs(), offset.y.abs());
    let in_rounded = |radius: Radius| {
      let radius = radius.min(width).min(height);
      (x - width + radius).max(0.).hypot((y - height + radius).max(0.)) <= radius
    };
    match self.name {
      ShapeName::Box | ShapeName::Group => in_rounded(self.radius),
      ShapeName::Oval => in_rounded(f32::INFINITY),
      ShapeName::Circle | ShapeName::Ellipse => (x / width).hypot(y / height) <= 1.,
      ShapeName::Diamond => x / width + y / height <= 1.,
      ShapeName::Cylinder => {
        let curve = self.radius.min(height);
        x <= width && y <= height - curve + curve * (1. - (x / width).powi(2)).sqrt()
      }
      ShapeName::File => {
        let fold = file_fold(self.rect.size(), self.radius);
        in_rounded(0.) && (width - offset.x) + (height + offset.y) >= fold
      }
      ShapeName::Text => in_rounded(0.),
      // These have no outline to stop at
      ShapeName::Arc | ShapeName::Arrow | ShapeName::Dot | ShapeName::Line | ShapeName::Path => false
    }
  }

  fn obstacle(&self) -> Option<Rect> {
    self.contains(&self.rect.center()).then_some(self.rect)
  }

  /// A line that only touches the outline doesn't cross
  fn is_crossed_by(&self, points: &[Point]) -> bool {
    let center = self.rect.center();
    points.windows(2).any(|line| {
      let offset = line[1] - line[0];
      let steps = offset.length().ceil().max(1.) as usize;
      (0..=steps).any(|step| {
        let point = line[0] + offset * (step as f32 / steps as f32);
        self.contains(&(center + (point - center) * 1.02))
      })
    })
  }

  /// Shortens the end of a line that is inside this shape
  fn chop_end(&self, points: &mut Vec<Point>) {
    while points.len() > 2 && self.contains(&points[points.len() - 2]) {
      points.pop();
    }
    let [.., before, last] = &mut points[..] else { return };
    if self.contains(before) || !self.contains(last) {
      return;
    }
    let (mut inside, mut outside) = (*last, *before);
    for _ in 0..HALVINGS {
      let middle = (inside + outside) * 0.5;
      if self.contains(&middle) { inside = middle } else { outside = middle }
    }
    // Otherwise a point just before a whole pixel moves to the pixel before it
    *last = Point::new((inside.x * 100.).round() / 100., (inside.y * 100.).round() / 100.);
  }
}

#[derive(Clone, Debug, Default)]
pub struct Index<'i> {
  shapes: Vec<IndexedShape>,
  open: Vec<(ShapeName, OpenAttributes<'i>)>,
  closed: Vec<(ShapeName, ClosedAttributes<'i>)>,
}

impl<'a> Index<'a> {
  pub(crate) fn add_open(&mut self, name: ShapeName, attrs: &OpenAttributes<'a>, rect: Rect) {
    self.open.push((name.clone(), attrs.clone()));
    self.insert_shape(name, attrs.id, rect);
  }

  pub(crate) fn add_closed(&mut self, name: ShapeName, attrs: &ClosedAttributes<'a>, rect: Rect) {
    self.closed.push((name.clone(), attrs.clone()));
    self.insert(name, attrs.id, rect, attrs.radius);
  }

  pub fn insert_shape(&mut self, name: ShapeName, id: Option<&str>, rect: Rect) {
    self.insert(name, id, rect, 0.);
  }

  fn insert(&mut self, name: ShapeName, id: Option<&str>, rect: Rect, radius: Radius) {
    self.shapes.push(IndexedShape { name, id: id.map(str::to_owned), rect, radius, end: None });
  }

  pub(crate) fn add_line(&mut self, name: ShapeName, attrs: &OpenAttributes<'a>, rect: Rect, end: Point) {
    self.add_open(name, attrs, rect);
    if let Some(shape) = self.shapes.last_mut() {
      shape.end = Some(end);
    }
  }

  pub(crate) fn last_open(&self, name: &ShapeName) -> Option<&OpenAttributes<'a>> {
    Self::last_attributes(name, &self.open)
  }

  pub(crate) fn last_closed(&self, name: &ShapeName) -> Option<&ClosedAttributes<'a>> {
    Self::last_attributes(name, &self.closed)
  }

  fn last_attributes<'b, T>(name: &ShapeName, shapes: &'b [(ShapeName, T)]) -> Option<&'b T> {
    shapes.iter().rev().find(|(other, _)| other == name).map(|(_, attrs)| attrs)
  }

  /// modify a rectangle by any edge and displacements
  pub fn position_rect(&self, location: &Option<(Edge, Vec<Displacement>, ObjectEdge)>, used: &mut Rect) {
    if let Some((edge, movements, object)) = &location {
      if let Some(rect) = self.offset_index(object, movements) {
        *used = Rect::from_xywh(rect.left, rect.top, used.width(), used.height());
        edge.offset(used);
      }
    }
  }

  fn offset_index(&self, object: &ObjectEdge, movements: &[Displacement]) -> Option<Rect> {
    self.find_object(&object.id).map(|shape| {
      if let Some(end) = shape.end.filter(|_| object.id == "#last") {
        return Self::offset_from_rect(&Rect::from_point_and_size(end, (0., 0.)), &Edge::center(), movements);
      }
      Self::offset_from_rect(&shape.rect, &shape.outline_edge(&object.edge), movements)
    })
  }

  /// Find a shape by id, or the last one of a type
  pub(crate) fn find_object(&self, name: &str) -> Option<&IndexedShape> {
    if name == "#last" {
      return self.shapes.last();
    }
    match ShapeName::some(name) {
      Some(name) => self.shapes.iter().rfind(|shape| shape.name == name),
      None => self.find_id(name)
    }
  }

  pub fn offset_from_rect(rect: &Rect, edge: &Edge, movements: &[Displacement]) -> Rect {
    let point = edge.edge_point(rect);
    let mut rect = Rect::from_xywh(point.x, point.y, rect.width(), rect.height());
    Self::offset_rect(&mut rect, movements);
    rect
  }

  pub fn offset_rect(rect: &mut Rect, movements: &[Displacement]) {
    for movement in movements.iter() {
      rect.offset(movement.offset());
    }
  }

  pub fn point_index(&self, edge: Option<&ObjectEdge>, movements: &[Displacement]) -> Option<Point> {
    edge.and_then(|edge| {
      self.find_id(&edge.id)
        .map(|shape| {
          Self::point_from_rect(&shape.rect, &shape.outline_edge(&edge.edge), movements)
        }).or_else(|| {
        error!("{} edge id not found", edge.id);
        None
      })
    })
  }

  pub fn points_from(&self, start: &Point, source: &Option<ObjectEdge>, movement: Option<Point>, target: &Option<ObjectEdge>, route: bool) -> Vec<Point> {
    let point_of = |object| self.point_from(object).unwrap_or_else(|| panic!("Index to have {:?}", object));

    let mut last = source.as_ref().map_or(*start, point_of);
    let mut points = vec![last];
    if let Some(movement) = movement {
      last = last.add(movement);
      points.push(last);
    }
    if let Some(object) = target {
      let terminal = point_of(object);
      if route {
        // An arrowhead has no direction after a corner at the same point
        points.extend(Self::straighten_point(last, terminal, object.edge.vertical()).filter(|corner| *corner != terminal));
      }
      points.push(terminal);
      if route {
        return self.route_around(&points, source.as_ref(), movement, object).unwrap_or(points);
      }
    }
    points
  }

  /// Another route when this one crosses a connected shape or runs along its side, unless it has to, like to a center
  fn route_around(&self, points: &[Point], source: Option<&ObjectEdge>, movement: Option<Point>, target: &ObjectEdge) -> Option<Vec<Point>> {
    let source_shape = source.and_then(|source| self.find_id(&source.id));
    let target_shape = self.find_id(&target.id)?;
    let along_source = movement.is_none() && source.is_some_and(|source| source.edge.is_followed_by(points[1] - points[0]));
    let along_target = target.edge.is_followed_by(points[points.len() - 1] - points[points.len() - 2]);
    let crossed = source_shape.into_iter().chain([target_shape]).any(|shape| shape.is_crossed_by(points));
    if !(along_source || along_target || crossed) {
      return None;
    }

    let leaving = match source {
      Some(source) => Some(source.edge.heading()?),
      None => None
    };
    let (start, leaving) = movement.map_or((points[0], leaving), |movement| (points[1], Heading::of(movement)));
    let source = Terminal { point: start, heading: leaving, shape: source_shape.and_then(IndexedShape::obstacle), clear: movement.is_some() };
    let target = Terminal { point: *points.last()?, heading: Some(target.edge.heading()?), shape: target_shape.obstacle(), clear: false };
    let route = route::around(&source, &target)?;
    Some(route::without_straight_points([points[0]].into_iter().chain(route).collect()))
  }

  /// Moves the ends from the center of a shape to its outline. An end at an explicit edge stays there.
  pub(crate) fn chop(&self, points: &mut Vec<Point>, source: Option<&ObjectEdge>, target: Option<&ObjectEdge>) {
    let centered = |object: Option<&ObjectEdge>| object
      .filter(|object| object.edge.tuple() == (0., 0.))
      .and_then(|object| self.find_id(&object.id));

    if let Some(shape) = centered(source) {
      points.reverse();
      shape.chop_end(points);
      points.reverse();
    }
    if let Some(shape) = centered(target) {
      shape.chop_end(points);
    }
  }

  fn straighten_point(last: Point, current: Point, vertical: bool) -> Option<Point> {
    if vertical && current.x != last.x {
      Point::new(current.x, last.y).into()
    } else if current.y != last.y {
      Point::new(last.x, current.y).into()
    } else {
      None
    }
  }

  /// return points from movements relative to a start point
  pub fn points_from_movements(&self, start: &Point, movements: &[Movement]) -> Vec<Point> {
    let mut point = *start;
    let points = movements.iter().map(|movement| {
      match movement {
        Movement::Relative { displacement: movement } => {
          point = point.add(movement.offset());
          point
        }
        Movement::ObjectEnd { object } => {
          point = self.point_from(object).unwrap_or_else(|| panic!("Index to have {:?}", object));
          point
        }
      }
    }).collect::<Vec<_>>();
    vec![*start].into_iter().chain(points).collect()
  }

  pub fn point_from(&self, edge: &ObjectEdge) -> Option<Point> {
    self.point_index(Some(edge), &[])
  }

  /// Find a shape by id, or by its position among the shapes of a type, like `2nd box` or `2nd last box`
  pub(crate) fn find_id(&self, other: &str) -> Option<&IndexedShape> {
    match other.split_whitespace().collect::<Vec<_>>()[..] {
      ["last", name] => self.shapes_named(name)?.next_back(),
      [ordinal, "last", name] => self.shapes_named(name)?.rev().nth(Self::offset_of(ordinal)?),
      [ordinal, name] => self.shapes_named(name)?.nth(Self::offset_of(ordinal)?),
      _ => self.shapes.iter().find(|shape| shape.id.as_deref() == Some(other))
        .or_else(|| self.shapes.last().filter(|_| other == "last"))
    }
  }

  fn shapes_named(&self, name: &str) -> Option<impl DoubleEndedIterator<Item=&IndexedShape>> {
    let name = ShapeName::positioned(name)?;
    Some(self.shapes.iter().filter(move |shape| shape.name == name))
  }

  fn offset_of(ordinal: &str) -> Option<usize> {
    match ordinal {
      "first" => Some(0),
      _ => ordinal.trim_end_matches(char::is_alphabetic).parse::<usize>().ok()?.checked_sub(1)
    }
  }

  pub fn point_from_rect(rect: &Rect, edge: &Edge, displacements: &[Displacement]) -> Point {
    let point = edge.edge_point(rect);
    for displacement in displacements.iter() {
      let _ = point.add(displacement.offset());
    }
    point
  }
}