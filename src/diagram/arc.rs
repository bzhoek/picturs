use std::f32::consts::{FRAC_PI_2, SQRT_2};

use skia_safe::{Point, Rect};

use crate::diagram::bounds::Bounds;

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum Turn {
  Clockwise,
  #[default]
  CounterClockwise,
}

impl Turn {
  /// The y-axis points down, so angles increase clockwise
  fn sign(&self) -> f32 {
    match self {
      Turn::Clockwise => 1.,
      Turn::CounterClockwise => -1.,
    }
  }
}

impl From<&str> for Turn {
  fn from(turn: &str) -> Self {
    match turn {
      "cw" => Turn::Clockwise,
      _ => Turn::CounterClockwise,
    }
  }
}

/// Part of a circle, with angles in radians
#[derive(Clone, Debug, PartialEq)]
pub struct Arc {
  pub start: Point,
  pub end: Point,
  pub center: Point,
  pub radius: f32,
  pub start_angle: f32,
  pub sweep: f32,
}

impl Arc {
  /// `forward` is a unit vector in the direction of the first part of the curve
  pub fn quarter(start: Point, forward: Point, turn: Turn, radius: f32) -> Self {
    let side = Point::new(-forward.y, forward.x) * turn.sign();
    let end = start + (forward + side) * radius;
    Self::between(start, end, turn, None)
  }

  /// Always the short way around. Without a radius it is a quarter circle.
  pub fn between(start: Point, end: Point, turn: Turn, radius: Option<f32>) -> Self {
    let chord = end - start;
    let distance = chord.length();
    if distance == 0. {
      return Self { start, end, center: start, radius: 0., start_angle: 0., sweep: 0. };
    }

    let radius = radius.unwrap_or(distance / SQRT_2).max(distance / 2.);
    let half_sweep = (distance / 2. / radius).min(1.).asin();
    let heading = chord.y.atan2(chord.x) - turn.sign() * half_sweep;
    let start_angle = heading - turn.sign() * FRAC_PI_2;
    let center = start - Self::direction(start_angle) * radius;
    Self { start, end, center, radius, start_angle, sweep: turn.sign() * half_sweep * 2. }
  }

  fn direction(angle: f32) -> Point {
    Point::new(angle.cos(), angle.sin())
  }

  /// A point on the curve, `part` runs from 0 at the start to 1 at the end
  fn point_at(&self, part: f32) -> Point {
    self.center + Self::direction(self.start_angle + self.sweep * part) * self.radius
  }

  /// Points on the curve at a distance from the start and from the end
  pub fn points_near_ends(&self, distance: f32) -> (Point, Point) {
    let part = (distance / (self.radius * self.sweep.abs())).min(1.);
    (self.point_at(part), self.point_at(1. - part))
  }

  pub fn with_offset(&self, offset: Point) -> Self {
    Self { start: self.start + offset, end: self.end + offset, center: self.center + offset, ..self.clone() }
  }

  /// The start angle and sweep that remain after taking a length off both ends
  pub fn shortened(&self, start: f32, end: f32) -> (f32, f32) {
    let length = self.radius * self.sweep.abs();
    let (start, end) = (start / length, end / length);
    if start + end >= 1. {
      return (self.start_angle, 0.);
    }
    (self.start_angle + self.sweep * start, self.sweep * (1. - start - end))
  }

  pub fn is_empty(&self) -> bool {
    self.sweep == 0.
  }

  pub fn circle(&self) -> Rect {
    Rect::from_point_and_size(self.center, (0., 0.)).with_outset((self.radius, self.radius))
  }

  pub fn bounds(&self) -> Rect {
    let mut bounds = Bounds::bounds_from_points(&[self.start, self.end]);
    let end_angle = self.start_angle + self.sweep;
    let first = (self.start_angle.min(end_angle) / FRAC_PI_2).ceil() as i32;
    let last = (self.start_angle.max(end_angle) / FRAC_PI_2).floor() as i32;
    for quarter in first..=last {
      let extreme = self.center + Self::direction(quarter as f32 * FRAC_PI_2) * self.radius;
      Bounds::bounds_from_point(&mut bounds, &extreme);
    }
    bounds
  }
}

#[cfg(test)]
mod tests {
  use super::Turn::{Clockwise, CounterClockwise};
  use super::*;

  fn assert_near(expected: impl Into<Point>, actual: Point) {
    let expected = expected.into();
    assert!((expected - actual).length() < 0.01, "{expected:?} {actual:?}");
  }

  fn assert_rect(expected: [f32; 4], actual: Rect) {
    assert_near((expected[0], expected[1]), Point::new(actual.left, actual.top));
    assert_near((expected[2], expected[3]), Point::new(actual.right, actual.bottom));
  }

  #[test]
  fn quarter() {
    let (right, down) = (Point::new(1., 0.), Point::new(0., 1.));
    for (forward, turn, end, center) in [
      (right, CounterClockwise, (10., -10.), (0., -10.)),
      (right, Clockwise, (10., 10.), (0., 10.)),
      (down, CounterClockwise, (10., 10.), (10., 0.)),
      (down, Clockwise, (-10., 10.), (-10., 0.)),
    ] {
      let arc = Arc::quarter(Point::default(), forward, turn, 10.);
      assert_near(end, arc.end);
      assert_near(center, arc.center);
      assert_near(arc.start, arc.point_at(0.));
      assert_near(arc.end, arc.point_at(1.));
      assert!((arc.radius - 10.).abs() < 0.01);
      assert_near(forward * 0.1, arc.point_at(0.00637));
    }
  }

  #[test]
  fn between_goes_over_or_under() {
    let (start, end) = (Point::new(0., 0.), Point::new(100., 0.));
    let height = 50. * (SQRT_2 - 1.);
    assert_rect([0., -height, 100., 0.], Arc::between(start, end, Clockwise, None).bounds());
    assert_rect([0., 0., 100., height], Arc::between(start, end, CounterClockwise, None).bounds());
    assert_rect([0., 0., 100., height], Arc::between(end, start, Clockwise, None).bounds());
  }

  #[test]
  fn small_radius_is_half_a_circle() {
    let arc = Arc::between(Point::new(0., 0.), Point::new(100., 0.), Clockwise, Some(10.));
    assert_eq!(50., arc.radius);
    assert_rect([0., -50., 100., 0.], arc.bounds());
  }

  #[test]
  fn large_radius_is_flatter() {
    let arc = Arc::between(Point::new(0., 0.), Point::new(60., 0.), Clockwise, Some(50.));
    assert_rect([0., -10., 60., 0.], arc.bounds());
  }

  #[test]
  fn shortened() {
    let arc = Arc::quarter(Point::default(), Point::new(1., 0.), Clockwise, 10.);
    let tenth = arc.radius * arc.sweep.abs() / 10.;
    let (start, sweep) = arc.shortened(tenth, tenth * 2.);
    assert!((arc.start_angle + arc.sweep * 0.1 - start).abs() < 0.001);
    assert!((arc.sweep * 0.7 - sweep).abs() < 0.001);
    assert_eq!(0., arc.shortened(tenth * 6., tenth * 6.).1);
  }

  #[test]
  fn start_is_end() {
    let point = Point::new(5., 5.);
    for radius in [None, Some(0.), Some(10.)] {
      let arc = Arc::between(point, point, Clockwise, radius);
      assert!(arc.is_empty());
      assert_eq!(Rect::from_point_and_size(point, (0., 0.)), arc.bounds());
    }
  }
}
