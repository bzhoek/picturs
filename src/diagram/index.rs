use std::ops::Add;

use log::error;
use skia_safe::{Point, Rect, Size};

use crate::diagram::attributes::{ClosedAttributes, OpenAttributes};
use crate::diagram::types::{Displacement, Edge, Movement, ObjectEdge};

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
      "text" => Some(ShapeName::Text),
      "oval" => Some(ShapeName::Oval),
      _ => None
    }
  }

  /// The corners around these shapes are not on their outline
  pub(crate) fn outline_edge(&self, edge: &Edge, size: Size) -> Edge {
    match self {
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

#[derive(Clone, Debug, Default)]
pub struct Index<'i> {
  shapes: Vec<(ShapeName, Option<String>, Rect)>,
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
    self.insert_shape(name, attrs.id, rect);
  }

  pub fn insert_shape(&mut self, name: ShapeName, id: Option<&str>, rect: Rect) {
    let id = id.map(|s| s.to_owned());
    self.shapes.push((name, id, rect));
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
    self.find_object(&object.id).map(|(name, rect)| {
      Self::offset_from_rect(rect, &name.outline_edge(&object.edge, rect.size()),movements)
    })
  }

  /// Find a shape by id, or the last one of a type
  pub(crate) fn find_object(&self, name: &str) -> Option<(&ShapeName, &Rect)> {
    if name == "#last" {
      return self.shapes.last().map(|(shape, _id, rect)| (shape, rect));
    }
    match ShapeName::some(name) {
      Some(shape) => self.last(shape).map(|(shape, _id, rect)| (shape, rect)),
      None => self.find_id(name)
    }
  }

  fn last(&self, shape: ShapeName) -> Option<&(ShapeName, Option<String>, Rect)> {
    self.shapes.iter().rfind(|(name, _, _)| shape == *name)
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
        .map(|(name, rect)| {
          Self::point_from_rect(rect, &name.outline_edge(&edge.edge, rect.size()),movements)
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

  pub(crate) fn find_id(&self, other: &str) -> Option<(&ShapeName, &Rect)> {
    self.shapes.iter().find(|(_, id, _)| {
      if let Some(id) = id {
        return id.eq(other);
      }
      false
    }).map(|(name, _, rect)| (name, rect))
  }

  pub fn point_from_rect(rect: &Rect, edge: &Edge, displacements: &[Displacement]) -> Point {
    let point = edge.edge_point(rect);
    for displacement in displacements.iter() {
      let _ = point.add(displacement.offset());
    }
    point
  }
}