use std::ops::Add;

use log::error;
use skia_safe::{Point, Rect, Size};

use crate::diagram::attributes::{ClosedAttributes, OpenAttributes};
use crate::diagram::types::{Displacement, Edge, Movement, ObjectEdge, Radius};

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
}

impl IndexedShape {
  fn outline_edge(&self, edge: &Edge) -> Edge {
    self.name.outline_edge(edge, self.rect.size(), self.radius)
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
    self.shapes.push(IndexedShape { name, id: id.map(str::to_owned), rect, radius });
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

  pub fn points_from(&self, start: &Point, source: &Option<ObjectEdge>, movement: &Option<Displacement>, target: &Option<ObjectEdge>, route: bool) -> Vec<Point> {
    let mut movements = vec![];
    let mut points = vec![];
    if let Some(object) = source {
      movements.push(Movement::ObjectStart { object: object.clone() })
    } else {
      points.push(*start);
    }
    if let Some(movement) = movement {
      movements.push(Movement::Relative { displacement: movement.clone() })
    }
    if let Some(object) = target {
      movements.push(Movement::ObjectEnd { object: object.clone() })
    }
    self.add_movements_as_points(start, &movements, route, &mut points);
    points
  }

  /// add points from movements to a vector
  pub fn add_movements_as_points(&self, start: &Point, movements: &[Movement], route: bool, points: &mut Vec<Point>) {
    let mut last = *start;
    for movement in movements.iter() {
      match movement {
        Movement::ObjectEnd { object } => {
          let terminal = self.point_from(object).unwrap_or_else(|| panic!("Index to have {:?}", object));
          if route {
            if let Some(point) = Self::straighten_point(last, terminal, object.edge.vertical()) {
              points.push(point);
            }
          }
          last = terminal;
        }
        Movement::ObjectStart { object } => {
          last = self.point_from(object).unwrap_or_else(|| panic!("Index to have {:?}", object));
        }
        Movement::Relative { displacement: movement } => {
          last = last.add(movement.offset());
        }
      }
      points.push(last);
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
        Movement::ObjectStart { object } => {
          point = self.point_from(object).unwrap_or_else(|| panic!("Index to have {:?}", object));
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