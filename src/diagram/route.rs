use std::cmp::Reverse;
use std::collections::{BinaryHeap, HashMap};

use skia_safe::{Point, Rect};

// Less than the .25in that is common as padding, so a line doesn't run on the border of a group
const CLEARANCE: f32 = 24.;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub(crate) enum Heading { Up, Right, Down, Left }

impl Heading {
  const ALL: [Heading; 4] = [Heading::Up, Heading::Right, Heading::Down, Heading::Left];

  /// None when it is not clearly in one direction
  pub(crate) fn of(offset: Point) -> Option<Self> {
    match (offset.x, offset.y) {
      (0., y) if y < 0. => Some(Heading::Up),
      (0., y) if y > 0. => Some(Heading::Down),
      (x, 0.) if x < 0. => Some(Heading::Left),
      (x, 0.) if x > 0. => Some(Heading::Right),
      _ => None
    }
  }

  fn opposite(&self) -> Self {
    match self {
      Heading::Up => Heading::Down,
      Heading::Right => Heading::Left,
      Heading::Down => Heading::Up,
      Heading::Left => Heading::Right,
    }
  }

  fn step(&self, (x, y): (usize, usize)) -> Option<(usize, usize)> {
    match self {
      Heading::Up => Some((x, y.checked_sub(1)?)),
      Heading::Right => Some((x + 1, y)),
      Heading::Down => Some((x, y + 1)),
      Heading::Left => Some((x.checked_sub(1)?, y)),
    }
  }

  /// Straight on to the side of a rectangle around the point
  fn leave(&self, point: Point, lanes: &Rect) -> Point {
    match self {
      Heading::Up => Point::new(point.x, lanes.top),
      Heading::Right => Point::new(lanes.right, point.y),
      Heading::Down => Point::new(point.x, lanes.bottom),
      Heading::Left => Point::new(lanes.left, point.y),
    }
  }
}

/// Where a connection starts or ends, with the direction away from its shape
pub(crate) struct Terminal {
  pub point: Point,
  pub heading: Option<Heading>,
  pub shape: Option<Rect>,
  /// Already at a distance from its shape, so it can turn here
  pub clear: bool,
}

/// The route with the fewest corners, and then the shortest, that stays outside both shapes
pub(crate) fn around(source: &Terminal, target: &Terminal) -> Option<Vec<Point>> {
  let source_lanes = source.shape.map(|shape| lanes(&shape, target.shape.as_ref()));
  let target_lanes = target.shape.map(|shape| lanes(&shape, source.shape.as_ref()));
  let start = leave(source, source_lanes.as_ref());
  let end = leave(target, target_lanes.as_ref());

  let sides: Vec<Rect> = source_lanes.into_iter().chain(target_lanes).collect();
  let grid = Grid::new(&[start, end], &sides);

  let roomy: Vec<Rect> = sides.iter().map(|lanes| lanes.with_inset((0.5, 0.5))).collect();
  let tight: Vec<Rect> = source.shape.into_iter().chain(target.shape).collect();
  // An explicit distance can be closer to a shape than its lanes
  let route = [roomy, tight].iter().find_map(|obstacles| {
    grid.route((start, source.heading), (end, target.heading.map(|heading| heading.opposite())), obstacles)
  })?;

  let mut points = vec![source.point];
  points.extend(route);
  points.push(target.point);
  Some(without_straight_points(points))
}

fn leave(terminal: &Terminal, lanes: Option<&Rect>) -> Point {
  match (terminal.heading, lanes) {
    (Some(heading), Some(lanes)) if !terminal.clear => heading.leave(terminal.point, lanes),
    _ => terminal.point
  }
}

/// Where a line can pass a shape: halfway to the other shape, or at a fixed distance
fn lanes(shape: &Rect, other: Option<&Rect>) -> Rect {
  let mut lanes = shape.with_outset((CLEARANCE, CLEARANCE));
  if let Some(other) = other {
    if other.left >= shape.right { lanes.right = (shape.right + other.left) / 2. }
    if other.right <= shape.left { lanes.left = (shape.left + other.right) / 2. }
    if other.top >= shape.bottom { lanes.bottom = (shape.bottom + other.top) / 2. }
    if other.bottom <= shape.top { lanes.top = (shape.top + other.bottom) / 2. }
  }
  lanes
}

pub(crate) fn without_straight_points(points: Vec<Point>) -> Vec<Point> {
  let mut corners: Vec<Point> = vec![];
  for point in points {
    if corners.last() == Some(&point) {
      continue;
    }
    if let [.., before, last] = corners[..] {
      if Heading::of(last - before).is_some_and(|heading| Heading::of(point - last) == Some(heading)) {
        corners.pop();
      }
    }
    corners.push(point);
  }
  corners
}

struct Grid {
  xs: Vec<f32>,
  ys: Vec<f32>,
}

type Node = ((usize, usize), Option<Heading>);

impl Grid {
  fn new(points: &[Point], sides: &[Rect]) -> Self {
    let sorted = |values: Vec<f32>| {
      let mut values = values;
      values.sort_by(f32::total_cmp);
      values.dedup();
      values
    };
    Self {
      xs: sorted(points.iter().map(|point| point.x).chain(sides.iter().flat_map(|rect| [rect.left, rect.right])).collect()),
      ys: sorted(points.iter().map(|point| point.y).chain(sides.iter().flat_map(|rect| [rect.top, rect.bottom])).collect()),
    }
  }

  fn index_of(&self, point: Point) -> Option<(usize, usize)> {
    Some((self.xs.iter().position(|x| *x == point.x)?, self.ys.iter().position(|y| *y == point.y)?))
  }

  fn point_at(&self, (x, y): (usize, usize)) -> Option<Point> {
    Some(Point::new(*self.xs.get(x)?, *self.ys.get(y)?))
  }

  fn route(&self, (start, leaving): (Point, Option<Heading>), (end, arriving): (Point, Option<Heading>), obstacles: &[Rect]) -> Option<Vec<Point>> {
    let blocked = |from: Point, to: Point| obstacles.iter().any(|rect| {
      from.x.min(to.x) < rect.right && from.x.max(to.x) > rect.left && from.y.min(to.y) < rect.bottom && from.y.max(to.y) > rect.top
    });
    if blocked(start, start) || blocked(end, end) {
      return None;
    }

    let first: Node = (self.index_of(start)?, leaving);
    let end = self.index_of(end)?;
    let mut previous: HashMap<Node, Node> = HashMap::new();
    let mut costs = HashMap::from([(first, (0, 0))]);
    let mut queue = BinaryHeap::from([Reverse(((0, 0), false, first))]);

    while let Some(Reverse(((corners, length), done, node))) = queue.pop() {
      let (position, heading) = node;
      if done {
        let nodes = std::iter::successors(Some(node), |node| previous.get(node).copied());
        let mut points: Vec<Point> = nodes.filter_map(|(position, _)| self.point_at(position)).collect();
        points.reverse();
        return Some(points);
      }
      if costs.get(&node).is_some_and(|cost| *cost < (corners, length)) {
        continue;
      }
      if position == end && (heading.is_none() || arriving != heading.map(|heading| heading.opposite())) {
        let turn = u32::from(arriving.is_some() && heading.is_some() && arriving != heading);
        queue.push(Reverse(((corners + turn, length), true, node)));
      }
      let Some(from) = self.point_at(position) else { continue };
      for next in Heading::ALL {
        if heading == Some(next.opposite()) {
          continue;
        }
        let Some((step, to)) = next.step(position).and_then(|step| Some((step, self.point_at(step)?))) else { continue };
        if blocked(from, to) {
          continue;
        }
        let turn = u32::from(heading.is_some_and(|heading| heading != next));
        let cost = (corners + turn, length + ((to - from).length() * 100.).round() as u32);
        let node_next = (step, Some(next));
        if costs.get(&node_next).is_none_or(|known| cost < *known) {
          costs.insert(node_next, cost);
          previous.insert(node_next, node);
          queue.push(Reverse((cost, false, node_next)));
        }
      }
    }
    None
  }
}
