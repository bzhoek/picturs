#[cfg(test)]
mod tests;

use std::fmt::Display;
use std::ops::{Add, Mul};

use crate::diagram::arc::Arc;
use crate::diagram::attributes::{ClosedAttributes, EdgeMovement, OpenAttributes};
use crate::fonts::{self, default_font};
use skia_safe::{scalar, Color, Font, Point, Rect, Size, Vector};

use crate::diagram::parser::TEXT_PADDING;
use crate::diagram::route::{without_straight_points, Heading};
use crate::diagram::types::EdgeDirection::{Horizontal, Vertical};
use crate::skia::{file_fold, Effect};
use crate::trig::{x_from_degrees, y_from_degrees};

pub const BLOCK_PADDING: f32 = 8.;

pub type Used = Rect;
pub type Thickness = f32;

pub struct R(pub Rect);

impl Display for R {
  fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
    write!(f, "({:>6.1},{:>6.1})-({:>6.1},{:>6.1})", self.0.left, self.0.top, self.0.right, self.0.bottom)
  }
}

#[allow(clippy::large_enum_variant)]
#[derive(Debug, PartialEq)]
pub enum Node<'a> {
  Canvas(Size),
  Grid,
  Group(ClosedAttributes<'a>, Used, Vec<Node<'a>>),
  Closed(ClosedAttributes<'a>, Used, Option<Paragraph>, Shape),
  Open(OpenAttributes<'a>, Rect, Shape),
  Font(Font),
  Move(Rect),
}

pub type Radius = f32;

#[derive(Debug, PartialEq)]
pub enum Shape {
  Circle,
  Ellipse,
  Oval,
  Rectangle,
  Cylinder,
  Diamond,
  File,
  Text(Vec<Paragraph>, Option<EdgeMovement>),

  Arc(Arc, Vec<Caption>, Endings),
  Arrow(Vec<Point>, Vec<Caption>, Endings),
  Line(Vec<Point>, Vec<Caption>, Endings),
  Sline(Vec<Point>, Vec<Caption>, Endings),
  Path(Vec<Point>, Vec<Caption>, Endings),

  Dot(Point, Radius, Vec<Caption>),
}

#[derive(Clone, Debug, PartialEq)]
pub struct StyledText {
  pub text: String,
  pub style: fonts::Style,
}

#[derive(Debug, PartialEq)]
pub struct Paragraph {
  pub texts: Vec<StyledText>,
  pub widths: Vec<f32>,
  pub height: f32,
  pub size: Size,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Caption {
  pub text: String,
  pub style: fonts::Style,
  pub rect_edge: Edge, // to edge of containing rect
  pub caption_edge: Edge, // to edge of caption
  pub bounds: Rect,
  pub line_height: f32,
  pub opaque: bool,
}

impl Caption {
  /// Captions in the same place become lines of text, in the order that they are written
  pub fn place_all(captions: &[Caption], used: &Rect) -> Vec<Rect> {
    captions.iter().enumerate().map(|(index, caption)| {
      let (before, after) = captions.split_at(index);
      let height = |others: &[Caption]| others.iter()
        .filter(|other| other.is_at_same_place(caption, used))
        .map(|other| other.line_height).sum::<f32>();
      // A caption above its point grows up, one below it grows down, and others to both sides
      let up = 0.5 + caption.caption_edge.y;
      caption.place_in_rect(used).with_offset((0., height(before) * (1. - up) - height(&after[1..]) * up))
    }).collect()
  }

  /// The center of a line with corners can be far from it, so captions for the center go to its middle segment
  pub fn place_along(captions: &[Caption], used: &Rect, points: &[Point]) -> Vec<Rect> {
    let placed = Self::place_all(captions, used);
    let corners = without_straight_points(points.to_vec());
    let Some((from, to)) = Self::middle_segment(&corners).filter(|_| corners.len() > 2) else { return placed };

    let is_centered = |caption: &Caption| caption.rect_edge.tuple() == (0., 0.);
    let centered: Vec<Caption> = captions.iter().filter(|caption| is_centered(caption)).cloned().map(|mut caption| {
      // Above or below the middle of a vertical segment is on the line
      if from.x == to.x && caption.caption_edge.y != 0. {
        caption.caption_edge = if caption.caption_edge.y > 0. { Edge::left() } else { Edge::right() };
      }
      caption
    }).collect();
    let mut along = Self::place_all(&centered, &Rect::from_point_and_size((from + to) * 0.5, (0., 0.))).into_iter();
    captions.iter().zip(placed)
      .map(|(caption, rect)| if is_centered(caption) { along.next().unwrap_or(rect) } else { rect })
      .collect()
  }

  /// The segment that has the point halfway the length of the line
  fn middle_segment(points: &[Point]) -> Option<(Point, Point)> {
    let length = |line: &[Point]| (line[1] - line[0]).length();
    let half = points.windows(2).map(length).sum::<f32>() / 2.;
    let mut passed = 0.;
    points.windows(2).find(|line| {
      passed += length(line);
      // Exactly halfway can be a corner
      passed >= half - 0.01
    }).map(|line| (line[0], line[1]))
  }

  fn is_at_same_place(&self, other: &Caption, used: &Rect) -> bool {
    self.rect_edge.edge_point(used) == other.rect_edge.edge_point(used)
      && (self.caption_edge.x, self.caption_edge.y) == (other.caption_edge.x, other.caption_edge.y)
  }

  pub fn padding() -> (f32, f32) {
    (TEXT_PADDING, TEXT_PADDING / 2.)
  }
  
  pub fn place_in_rect(&self, used: &Rect) -> Rect {
    let edge_point = self.rect_edge.edge_point(used);
    let padding = Self::padding();
    let caption_rect = Rect::from_size(self.bounds.size()).with_outset(padding);
    let caption_center = caption_rect.center();
    let delta = edge_point - caption_center;
    let moved_caption = caption_rect.with_offset(delta);
    let caption_delta = self.caption_edge.edge_delta(&caption_rect);
    let final_caption = moved_caption.with_offset(caption_delta);
    final_caption.with_inset(padding)
  }
}

#[derive(Clone, Debug, Default, PartialEq)]
pub enum Ending {
  #[default]
  None,
  Arrow,
  Dot,
}

impl From<&str> for Ending {
  fn from(item: &str) -> Self {
    match item {
      "<" | ">" => Ending::Arrow,
      "*" => Ending::Dot,
      _ => Ending::None,
    }
  }
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Endings {
  pub start: Ending,
  pub end: Ending,
}

impl From<&str> for Endings {
  fn from(str: &str) -> Self {
    let mut chars = str.chars();
    let start = match chars.next().unwrap() {
      '<' => Ending::Arrow,
      '*' => Ending::Dot,
      _ => Ending::None,
    };
    let end = match chars.last().unwrap() {
      '>' => Ending::Arrow,
      '*' => Ending::Dot,
      _ => Ending::None,
    };
    Self {
      start,
      end,
    }
  }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Config {
  pub(crate) group: ShapeConfig,
  pub(crate) continuation: Continuation,
  pub(crate) unit: Unit,
  pub(crate) line: LineConfig,
  pub(crate) arrow: LineConfig,
  pub(crate) circle: ShapeConfig,
  pub(crate) dot: Length,
  pub(crate) ellipse: ShapeConfig,
  pub(crate) oval: ShapeConfig,
  pub(crate) rectangle: ShapeConfig,
  pub(crate) text: ShapeConfig,
  pub(crate) file: ShapeConfig,
  pub(crate) cylinder: ShapeConfig,
  pub(crate) diamond: ShapeConfig,
  pub(crate) font: Font,
}

#[derive(Clone, Debug, PartialEq)]
pub struct ShapeConfig {
  // all in pixels
  pub(crate) padding: f32,
  pub(crate) width: f32,
  pub(crate) height: f32,
  pub(crate) radius: f32,
  pub(crate) space: f32,
  pub(crate) stroke: Color,
  pub(crate) fill: Color,
  pub(crate) text: Color,
  pub(crate) thickness: Thickness,
  pub(crate) effect: Effect,
}

#[derive(Clone, Debug, PartialEq)]
pub struct LineConfig {
  pub(crate) length: f32,
  pub(crate) stroke: Option<Color>,
  pub(crate) thickness: Thickness,
  pub(crate) effect: Effect,
}

impl Default for LineConfig {
  fn default() -> Self {
    Self { length: LINE.pixels(), stroke: None, thickness: THICKNESS, effect: Effect::default() }
  }
}

impl Default for ShapeConfig {
  fn default() -> Self {
    Self::stroke(Color::BLACK)
  }
}

impl ShapeConfig {
  pub fn stroke(color: Color) -> Self {
    Self {
      padding: 0.,
      width: WIDTH.pixels(),
      height: HEIGHT.pixels(),
      radius: 0.,
      space: 0.,
      stroke: color,
      fill: Color::TRANSPARENT,
      text: Color::BLACK,
      thickness: THICKNESS,
      effect: Effect::default(),
    }
  }
}

impl Default for Config {
  fn default() -> Self {
    Self::new(Continuation::new("right"))
  }
}

impl Config {
  pub fn new(flow: Continuation) -> Self {
    Self {
      group: ShapeConfig::stroke(Color::TRANSPARENT),
      continuation: flow,
      dot: DOT_RADIUS,
      circle: ShapeConfig {
        width: HEIGHT.pixels(),
        ..Default::default()
      },
      cylinder: ShapeConfig {
        radius: CYLINDER_RADIUS.pixels(),
        ..Default::default()
      },
      diamond: ShapeConfig {
        width: DIAMOND_WIDTH.pixels(),
        height: DIAMOND_HEIGHT.pixels(),
        ..Default::default()
      },
      ellipse: ShapeConfig::default(),
      line: LineConfig::default(),
      arrow: LineConfig::default(),
      oval: ShapeConfig {
        width: OVAL_WIDTH.pixels(),
        ..Default::default()
      },
      rectangle: ShapeConfig::default(),
      text: ShapeConfig::default(),
      unit: Unit::default(),
      file: ShapeConfig {
        width: HEIGHT.pixels(),
        height: WIDTH.pixels(),
        radius: FILE_FOLD.pixels(),
        ..Default::default()
      },
      font: default_font(),
    }
  }

  pub fn measure_string(&self, str: &str) -> Rect {
    Self::measure_in(str, &self.font)
  }

  pub fn measure_in(str: &str, font: &Font) -> Rect {
    let width = fonts::measure(str, font);
    let (_, metrics) = font.metrics();
    Rect {
      left: 0.,
      right: Self::round_to_decimals(width as f64, 1) as f32,
      top: Self::round_to_decimals(metrics.ascent as f64, 1) as f32,
      bottom: Self::round_to_decimals(metrics.descent as f64, 1) as f32,
    }
  }

  fn round_to_decimals(num: f64, decimals: u32) -> f64 {
    let factor = 10f64.powi(decimals as i32);
    (num * factor).round() / factor
  }

  pub fn measure_strings(text: &str, font: &Font, width: f32) -> (Vec<scalar>, scalar) {
    let (font_height, _font_metrics) = font.metrics();
    let advance = font_height / 4.;
    let line_height = fonts::line_height(font);

    let (mut x, mut y) = (0.0, line_height);
    let mut widths: Vec<scalar> = vec![];

    for word in text.split_whitespace() {
      let word_width = fonts::measure(word, font);
      if x + word_width > width {
        y += line_height;
        widths.push(x.ceil());
        x = 0.;
      }
      x += word_width + advance;
    }

    widths.push(x.ceil());
    (widths, y)
  }
}

/// A continuation is a pair of edges that are connected
#[derive(Clone, Debug, PartialEq)]
pub struct Continuation {
  pub(crate) direction: EdgeDirection,
  pub(crate) start: Edge,
  pub(crate) end: Edge,
}

impl Continuation {
  pub fn new(name: &str) -> Self {
    match name {
      "right-top" | "top" => Continuation::start("en", Horizontal),
      "right" => Continuation::start("e", Horizontal),
      "down" => Continuation::start("s", Vertical),
      "down-left" | "left" => Continuation::start("sw", Vertical),
      _ => panic!("Unknown direction {}", name),
    }
  }

  pub fn start(start: impl Into<Edge>, direction: EdgeDirection) -> Self {
    let end = start.into();
    Self {
      direction,
      start: end.flip(),
      end,
    }
  }
}

#[derive(Copy, Clone, Debug, Default, PartialEq)]
pub enum EdgeDirection {
  #[default]
  Horizontal,
  Vertical,
}

// Transform factors from center to edge
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Edge {
  pub direction: EdgeDirection,
  pub x: f32,
  pub y: f32,
}

// first character determines the direction (horizontal or vertical)
impl From<&str> for Edge {
  fn from(item: &str) -> Self {
    let dot_removed = item.trim_start_matches('.');
    match dot_removed.to_lowercase().as_str() {
      "n" | "up" | "above" => Self::above(),
      "ne" => Self {
        direction: Vertical,
        x: 0.5,
        y: -0.5,
      },
      "en" | "right-top" => Self {
        direction: Horizontal,
        x: 0.5,
        y: -0.5,
      },
      "e" | "right" => Self::right(),
      "se" => Self {
        direction: Vertical,
        x: 0.5,
        y: 0.5,
      },
      "s" | "down" | "below" => Self::below(),
      "sw" => Self {
        direction: Vertical,
        x: -0.5,
        y: 0.5,
      },
      "w" | "left" => Self::left(),
      "nw" => Self {
        direction: Vertical,
        x: -0.5,
        y: -0.5,
      },
      "wn" => Self {
        direction: Horizontal,
        x: -0.5,
        y: -0.5,
      },
      _ => Self::center(),
    }
  }
}

impl From<f32> for Edge {
  fn from(degrees: f32) -> Self {
    let x = x_from_degrees(degrees) / 2.;
    let y = y_from_degrees(degrees) / -2.; // TODO: check with tests/types.rs:80
    let direction = if y.abs() == 0. {
      Horizontal
    } else {
      Vertical
    };
    Self {
      direction,
      x,
      y,
    }
  }
}

impl Edge {
  pub fn above() -> Self {
    Self {
      direction: Vertical,
      x: 0.,
      y: -0.5,
    }
  }

  pub fn below() -> Self {
    Self {
      direction: Vertical,
      x: 0.,
      y: 0.5,
    }
  }

  pub fn left() -> Self {
    Self {
      direction: Horizontal,
      x: -0.5,
      y: 0.,
    }
  }

  pub fn right() -> Self {
    Self {
      direction: Horizontal,
      x: 0.5,
      y: 0.,
    }
  }

  pub fn center() -> Self {
    Self {
      direction: Horizontal,
      x: 0.,
      y: 0.,
    }
  }

  pub fn flip(&self) -> Self {
    match self.direction {
      Horizontal => Self {
        direction: Horizontal,
        x: -self.x,
        y: self.y,
      },
      Vertical => Self {
        direction: Vertical,
        x: self.x,
        y: -self.y,
      },
    }
  }

  pub fn mirror(&self) -> Self {
    match self.direction {
      Horizontal => Self {
        direction: Horizontal,
        x: -self.x,
        y: -self.y,
      },
      Vertical => Self {
        direction: Vertical,
        x: -self.x,
        y: -self.y,
      },
    }
  }
  pub fn tuple(&self) -> (f32, f32) {
    (self.x, self.y)
  }

  pub fn vector(&self) -> Vector {
    Vector::new(self.x, self.y).mul(2.0)
  }

  /// The point in the same direction from the center, but on the outline of a diamond
  pub(crate) fn on_diamond(&self) -> Self {
    let distance = (self.x.abs() + self.y.abs()) * 2.;
    if distance == 0. {
      return self.clone();
    }
    Self { direction: self.direction, x: self.x / distance, y: self.y / distance }
  }

  pub(crate) fn on_ellipse(&self) -> Self {
    let distance = self.x.hypot(self.y) * 2.;
    if distance == 0. {
      return self.clone();
    }
    Self { direction: self.direction, x: self.x / distance, y: self.y / distance }
  }

  pub(crate) fn on_oval(&self, size: Size) -> Self {
    self.on_rounded(size, f32::INFINITY)
  }

  /// Only the corners differ from the rectangle, so this looks from the center of the nearest corner
  pub(crate) fn on_rounded(&self, size: Size, radius: Radius) -> Self {
    let radius = radius.min(size.width / 2.).min(size.height / 2.);
    let (x, y) = (size.width / 2. - radius, size.height / 2. - radius);
    let point = Point::new(self.x * size.width, self.y * size.height);
    let center = Point::new(point.x.clamp(-x, x), point.y.clamp(-y, y));
    let distance = (point - center).length();
    if distance == 0. {
      return self.clone();
    }
    let point = center + (point - center) * (radius / distance);
    Self { direction: self.direction, x: point.x / size.width, y: point.y / size.height }
  }

  /// Moves points near the ends of the side down to the ellipses, so a corner becomes the end of a straight side
  pub(crate) fn on_cylinder(&self, size: Size, radius: Radius) -> Self {
    let curve = radius.min(size.height / 2.) / size.height;
    let straight = 0.5 - curve;
    if size.is_empty() || self.y.abs() <= straight {
      return self.clone();
    }
    let y = straight + curve * (1. - (self.x * 2.).powi(2)).max(0.).sqrt();
    Self { direction: self.direction, x: self.x, y: y.copysign(self.y) }
  }

  /// Moves points in the top right corner to the fold
  pub(crate) fn on_file(&self, size: Size, radius: Radius) -> Self {
    let (right, top) = ((0.5 - self.x) * size.width, (0.5 + self.y) * size.height);
    let outside = file_fold(size, radius) - right - top;
    if size.is_empty() || outside <= 0. {
      return self.clone();
    }
    Self {
      direction: self.direction,
      x: self.x - outside / 2. / size.width,
      y: self.y + outside / 2. / size.height,
    }
  }

  /// Return the absolute edge point of the `rect`
  pub fn edge_point(&self, rect: &Rect) -> Point {
    let mut point = rect.center();
    point.offset((self.x * rect.width(), self.y * rect.height()));
    point
  }

  /// Returns the delta from the center of `rect`
  pub fn edge_delta(&self, rect: &Rect) -> Point {
    Point::new(-self.x * rect.width(), -self.y * rect.height())
  }

  /// Returns the offset to adjust top-left corner with
  pub fn topleft_offset(&self, rect: &Rect) -> Point {
    let point = Point::new(self.x, self.y);
    let point = point.add(Vector::new(0.5, 0.5));
    Point::new(-point.x * rect.width(), -point.y * rect.height())
  }

  // adjust the top-left corner of the rectangle so that is at the edge
  pub fn offset(&self, rect: &mut Rect) {
    let offset = self.topleft_offset(rect);
    rect.offset(offset);
  }

  pub fn horizontal(&self) -> bool {
    self.y == 0.
  }

  pub fn vertical(&self) -> bool {
    self.x == 0.
  }

  fn is_corner(&self) -> bool {
    (self.x.abs() - self.y.abs()).abs() < 0.001
  }

  /// Away from the nearest side, and for a corner its first letter. The center has none.
  pub(crate) fn heading(&self) -> Option<Heading> {
    let vertical = if self.is_corner() { self.direction == Vertical } else { self.y.abs() > self.x.abs() };
    Heading::of(if vertical { Point::new(0., self.y) } else { Point::new(self.x, 0.) })
  }

  /// A line can leave a corner in two directions, so it follows neither side
  pub(crate) fn is_followed_by(&self, line: Point) -> bool {
    !self.is_corner() && match self.heading() {
      Some(Heading::Up | Heading::Down) => line.y == 0. && line.x != 0.,
      Some(Heading::Left | Heading::Right) => line.x == 0. && line.y != 0.,
      None => false
    }
  }
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum Unit {
  Pt,
  Pc,
  Cm,
  Mm,
  In,
  #[default]
  Px,
  Unit,
}

impl From<&str> for Unit {
  fn from(item: &str) -> Self {
    match item {
      "cm" => Unit::Cm,
      "mm" => Unit::Mm,
      "in" => Unit::In,
      "pc" => Unit::Pc,
      "pt" => Unit::Pt,
      "px" => Unit::Px,
      "u" => Unit::Unit,
      _ => panic!("unknown unit {}", item),
    }
  }
}

// The defaults come from Pikchr, which also draws an inch as 144 pixels and text at 16 pixels.
// At 96 pixels per inch that text would be too large for the shapes.
pub const PPI: f32 = 144.;
pub const WIDTH: Length = Length { length: 0.75, unit: Unit::In };
pub const HEIGHT: Length = Length { length: 0.5, unit: Unit::In };
pub const OVAL_WIDTH: Length = Length { length: 1., unit: Unit::In };
pub const DIAMOND_WIDTH: Length = Length { length: 1., unit: Unit::In };
pub const DIAMOND_HEIGHT: Length = Length { length: 0.75, unit: Unit::In };
pub const CYLINDER_RADIUS: Length = Length { length: 0.075, unit: Unit::In };
pub const FILE_FOLD: Length = Length { length: 0.15, unit: Unit::In };
pub const LINE: Length = Length { length: 0.5, unit: Unit::In };
pub const ARC_RADIUS: Length = Length { length: 0.25, unit: Unit::In };
// These are 0.015in and 0.05in in Pikchr, but parts of a pixel make the edges blurry
pub const THICKNESS: Thickness = 2.;
pub const DASH: f32 = 7.;
// Pikchr also strokes the outline of a dot, which adds half the thickness to its radius
pub const DOT_RADIUS: Length = Length { length: THICKNESS * 1.5, unit: Unit::Px };

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Length {
  length: f32,
  unit: Unit,
}

impl Length {
  pub fn new(length: f32, unit: Unit) -> Self {
    Self {
      length,
      unit,
    }
  }

  pub fn pixels(&self) -> f32 {
    Self::pixels_for(self.length, self.unit)
  }

  pub fn pixels_for(length: f32, unit: Unit) -> f32 {
    match unit {
      Unit::Cm => length * PPI / 2.54,
      Unit::Mm => length * PPI / 25.4,
      Unit::In => length * PPI,
      Unit::Pc => length * PPI / 6.,
      Unit::Pt => length * PPI / 72.,
      _ => length * 1.,
    }
  }
}

#[derive(Clone, Debug, PartialEq)]
pub enum Movement {
  Relative {
    displacement: Displacement,
  },
  ObjectEnd {
    object: ObjectEdge,
  },
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Displacement {
  pub(crate) length: Length,
  pub edge: Edge,
}

impl Displacement {
  pub fn new(length: f32, unit: Unit, edge: Edge) -> Self {
    let length = Length::new(length, unit);
    Self {
      length,
      edge,
    }
  }

  pub fn offset(&self) -> Point {
    self.edge.vector().mul(self.length.pixels())
  }

  pub fn is_horizontal(&self) -> bool {
    self.edge.direction == Horizontal
  }

  pub fn is_vertical(&self) -> bool {
    self.edge.direction == Vertical
  }
}

#[derive(Clone, Debug, PartialEq)]
pub struct ObjectEdge {
  pub(crate) id: String,
  pub(crate) edge: Edge,
}

impl ObjectEdge {
  pub fn new(id: &str, edge: impl Into<Edge>) -> Self {
    Self {
      id: id.into(),
      edge: edge.into(),
    }
  }
}
