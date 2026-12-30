use log::{debug, warn};
use pest::iterators::{Pair, Pairs};
use pest::Parser;
use pest_derive::Parser;
use skia_safe::{Color, ISize, Point, Rect, Size};
use std::ops::Add;
use std::path::Path;

use crate::diagram::attributes::{Attributes, ClosedAttributes, OpenAttributes};
use crate::diagram::bounds::Bounds;
use crate::diagram::check::check_statement;
use crate::diagram::conversion::Conversion;
use crate::diagram::index::{Index, ShapeName};
use crate::diagram::renderer::Renderer;
use crate::diagram::rules::Rules;
use crate::diagram::types::{Caption, Config, Continuation, Displacement, Edge, EdgeDirection, Ending, Endings, Movement, Node, ObjectEdge, Paragraph, Shape, ShapeConfig, Unit, BLOCK_PADDING, HEIGHT};
use crate::skia::{Canvas, Effect};

#[cfg(test)]
mod tests;

#[derive(Parser)]
#[grammar = "picturs.pest"]
pub struct DiagramParser;

/// Has the line and column of the mistake in `line_col`
pub type ParseError = Box<pest::error::Error<Rule>>;

#[derive(Debug)]
pub struct Diagram<'a> {
  pub nodes: Vec<Node<'a>>,
  size: ISize,
  inset: Point,
  bounds: Rect,
}

impl<'i> Diagram<'i> {
  pub fn inset(size: impl Into<ISize>, inset: impl Into<Point>) -> Self {
    Self {
      nodes: vec![],
      size: size.into(),
      inset: inset.into(),
      bounds: Default::default(),
    }
  }

  /// Leaves the diagram unchanged when it returns an error
  pub fn parse_string(&mut self, string: &'i str) -> Result<Pairs<'i, Rule>, ParseError> {
    let top = DiagramParser::parse(Rule::picture, string)?;
    let config = Config::default();
    let mut index = Index::default();

    let cursor = Point::new(0.5, 0.5);
    let node = Node::Font(config.font.clone());
    let _ast = vec![node];
    let (ast, bounds) = Self::nodes_from(top.clone(), vec![], &cursor, config, &mut index)?;
    self.nodes = ast;
    self.bounds = bounds;
    Ok(top)
  }

  pub fn nodes_from<'a>(pairs: Pairs<'a, Rule>, mut ast: Vec<Node<'a>>, offset: &Point, mut config: Config, index: &mut Index<'a>)
                        -> Result<(Vec<Node<'a>>, Rect), ParseError> {
    let mut bounds = Rect::from_xywh(offset.x, offset.y, 0., 0.);
    let mut cursor = Point::new(offset.x, offset.y);

    for pair in pairs.into_iter() {
      check_statement(&pair, index)?;
      let result = Self::node_from(pair, &mut config, index, &mut cursor)?;

      if let Some((rect, node)) = result {
        match node {
          Node::Open(_, rect, _) => cursor = config.continuation.end.edge_point(&rect),
          _ => cursor = config.continuation.end.edge_point(&rect)
        }
        ast.push(node);
        Bounds::bounds_from_rect(&mut bounds, rect);
      }
    }
    Ok((ast, bounds))
  }

  fn node_from<'a>(pair: Pair<'a, Rule>, config: &mut Config, index: &mut Index<'a>, cursor: &mut Point) -> Result<Option<(Rect, Node<'a>)>, ParseError> {
    let result = match pair.as_rule() {
      Rule::grid => Some((Rect::new_empty(), Node::Grid)),
      Rule::canvas => Self::canvas_from(&pair, config),
      Rule::group => Self::group_from(&pair, config, index, cursor, &config.group)?,
      Rule::circle => Self::circle_from(&pair, config, index, cursor),
      Rule::cylinder => Self::cylinder_from(&pair, config, index, cursor),
      Rule::ellipse => Self::ellipse_from(&pair, config, index, cursor),
      Rule::file => Self::file_from(&pair, config, index, cursor),
      Rule::oval => Self::oval_from(&pair, config, index, cursor),
      Rule::rectangle => Self::box_from(&pair, config, index, cursor),
      Rule::arrow => Self::arrow_from(pair, config, index, cursor),
      Rule::line => Self::line_from(pair, config, index, cursor),
      Rule::sline => Self::sline_from(pair, config, index, cursor),
      Rule::path => Self::path_from(pair, config, index, cursor),
      Rule::text => Self::text_from(&pair, config, index, cursor),
      Rule::dot => Self::dot_from(&pair, config, index, cursor),
      Rule::flow_to => Self::flow_from(pair, cursor, config),
      Rule::move_to => Self::move_from(&pair, config, index, cursor),
      Rule::font_config => {
        config.font = Conversion::font_from(pair, &config.unit);
        let rect = Rect::from_xywh(cursor.x, cursor.y, 0., 0.);
        let node = Node::Font(config.font.clone());
        Some((rect, node))
      }
      Rule::unit_config => {
        config.unit = Unit::from(pair.into_inner().as_str());
        None
      }
      Rule::closed_config => {
        Self::config_shape(config, pair);
        None
      }
      Rule::line_config => {
        let length = Conversion::length_in(&pair, Rule::length, &config.unit).unwrap();
        config.line = length;
        None
      }
      Rule::continuation => {
        config.continuation = Continuation::new(pair.as_str());
        None
      }
      Rule::continue_from => {
        let direction = Conversion::str_for(&pair, Rule::continue_direction).unwrap();
        config.continuation = Continuation::new(direction);
        None
      }
      Rule::comment => None,
      Rule::identified | Rule::closed_attributes => None,
      Rule::EOI => None,
      _ => {
        warn!("Ignored {:?}", pair);
        None
      }
    };
    Ok(result)
  }

  fn canvas_from<'a>(pair: &Pair<'a, Rule>, config: &mut Config) -> Option<(Rect, Node<'a>)> {
    let mut size = Size::new_empty();
    pair.clone().into_inner().for_each(|pair| {
      match pair.as_rule() {
        Rule::sized => size = Conversion::sized_from(pair, &config.unit),
        Rule::width => size.width = Conversion::length_from(pair, &config.unit).pixels(),
        Rule::height => size.height = Conversion::length_from(pair, &config.unit).pixels(),
        _ => panic!("Unexpected {:?}", pair)
      }
    });
    Some((Rect::from_size(size), Node::Canvas(size)))
  }

  fn group_from<'a>(pair: &Pair<'a, Rule>, config: &Config, index: &mut Index<'a>, cursor: &Point, shape: &ShapeConfig) -> Result<Option<(Rect, Node<'a>)>, ParseError> {
    let closed = ClosedAttributes::from(pair, config, shape);
    let mut attrs = Self::closed_attrs(closed);
    Self::copy_same_attributes(index, &mut attrs, ShapeName::Group);

    if let Attributes::Closed {
      title,
      padding,
      location,
      ..
    } = &attrs
    {
      let mut used = Rect::from_xywh(cursor.x, cursor.y, 0., 0.);
      index.position_rect(location, &mut used);

      let mut inset = Point::new(used.left, used.bottom);
      inset.offset((*padding, *padding));

      let mut group_config = config.clone();
      if let Some(continuation) = Conversion::continuation_in(pair) {
        group_config.continuation = continuation;
      }
      let layout = |inset: &Point, index: &mut Index<'a>| {
        Self::nodes_from(pair.clone().into_inner(), vec![], inset, group_config.clone(), index)
      };

      // The position depends on the size, so measure on a copy of the index first.
      // Shifting afterwards would detach children from the shapes outside that they refer to.
      let (_, bounds) = layout(&inset, &mut index.clone())?;
      let measured = Self::group_rect(&bounds, title, *padding, config);
      let mut positioned = measured.with_offset(inset - Point::new(bounds.left, bounds.top));
      Self::adjust_topleft(&config.continuation, &mut positioned);
      inset.offset(Point::new(positioned.left, positioned.top) - Point::new(measured.left, measured.top));

      let (nodes, bounds) = layout(&inset, index)?;
      let used = Self::group_rect(&bounds, title, *padding, config);

      index.add(ShapeName::Group, attrs.clone(), used);

      return Ok(Some((used, Node::Group(attrs, used, nodes))));
    }
    Ok(None)
  }

  fn group_rect(bounds: &Rect, title: &Option<String>, padding: f32, config: &Config) -> Rect {
    let mut rect = bounds.with_outset((padding, padding));
    if let Some(title) = title {
      let text_inset = bounds.with_inset((TEXT_PADDING, TEXT_PADDING));
      let (_widths, down) = config.measure_strings(title, text_inset.width());
      rect.bottom = bounds.bottom + down + TEXT_PADDING;
    }
    rect
  }

  fn circle_from<'a>(pair: &Pair<'a, Rule>, config: &Config, index: &mut Index<'a>, cursor: &Point) -> Option<(Rect, Node<'a>)> {
    let closed = ClosedAttributes::from(pair, config, &config.circle);
    let mut attrs = Self::closed_attrs(closed);
    Self::copy_same_attributes(index, &mut attrs, ShapeName::Circle);

    if let Attributes::Closed {
      title,
      width,
      height,
      location,
      ..
    } = &attrs
    {
      let (paragraph, size) = Self::paragraph_sized(title.as_deref(), width, height, config, &config.circle);
      let mut used = Rect::from_xywh(cursor.x, cursor.y, size.height, size.height);

      Self::adjust_topleft(&config.continuation, &mut used);
      index.position_rect(location, &mut used);
      index.add(ShapeName::Circle, attrs.clone(), used);
      let circle = Node::Closed(attrs, used, paragraph, Shape::Circle);
      return Some((used, circle));
    }
    None
  }

  fn cylinder_from<'a>(pair: &Pair<'a, Rule>, config: &Config, index: &mut Index, cursor: &Point) -> Option<(Rect, Node<'a>)> {
    let closed = ClosedAttributes::from(pair, config, &config.cylinder);
    let mut attrs = Self::closed_attrs(closed);
    Self::copy_same_attributes(index, &mut attrs, ShapeName::Cylinder);

    if let Attributes::Closed {
      id,
      title,
      width,
      height,
      location,
      ..
    } = &attrs
    {
      let (paragraph, size) = Self::paragraph_sized(title.as_deref(), width, height, config, &config.cylinder);
      let mut used = Rect::from_point_and_size(*cursor, size);

      Self::adjust_topleft(&config.continuation, &mut used);
      index.position_rect(location, &mut used);

      index.insert_shape(ShapeName::Cylinder, *id, used);

      let cylinder = Node::Closed(attrs, used, paragraph, Shape::Cylinder);
      return Some((used, cylinder));
    }
    None
  }

  fn ellipse_from<'a>(pair: &Pair<'a, Rule>, config: &Config, index: &mut Index, cursor: &Point) -> Option<(Rect, Node<'a>)> {
    let closed = ClosedAttributes::from(pair, config, &config.ellipse);
    let mut attrs = Self::closed_attrs(closed);
    Self::copy_same_attributes(index, &mut attrs, ShapeName::Ellipse);

    if let Attributes::Closed {
      id,
      title,
      width,
      height,
      location,
      ..
    } = &attrs
    {
      let (paragraph, size) = Self::paragraph_sized(title.as_deref(), width, height, config, &config.ellipse);
      let mut used = Rect::from_point_and_size(*cursor, size);

      Self::adjust_topleft(&config.continuation, &mut used);
      index.position_rect(location, &mut used);
      index.insert_shape(ShapeName::Ellipse, *id, used);

      let ellipse = Node::Closed(attrs, used, paragraph, Shape::Ellipse);
      return Some((used, ellipse));
    }
    None
  }

  fn file_from<'a>(pair: &Pair<'a, Rule>, config: &Config, index: &mut Index, cursor: &Point) -> Option<(Rect, Node<'a>)> {
    let closed = ClosedAttributes::from(pair, config, &config.rectangle);
    let mut attrs = Self::closed_attrs(closed);
    Self::copy_same_attributes(index, &mut attrs, ShapeName::File);

    if let Attributes::Closed {
      id,
      title,
      width,
      height,
      location,
      ..
    } = &attrs
    {
      let (paragraph, size) = Self::paragraph_sized(title.as_deref(), width, height, config, &config.file);
      let mut used = Rect::from_point_and_size(*cursor, size);

      Self::adjust_topleft(&config.continuation, &mut used);
      index.position_rect(location, &mut used);

      index.insert_shape(ShapeName::File, *id, used);

      let file = Node::Closed(attrs, used, paragraph, Shape::File);
      return Some((used, file));
    }
    None
  }

  fn oval_from<'a>(pair: &Pair<'a, Rule>, config: &Config, index: &mut Index, cursor: &Point) -> Option<(Rect, Node<'a>)> {
    let closed = ClosedAttributes::from(pair, config, &config.oval);
    let mut attrs = Self::closed_attrs(closed);
    Self::copy_same_attributes(index, &mut attrs, ShapeName::Oval);

    if let Attributes::Closed {
      id,
      title,
      width,
      height,
      location,
      ..
    } = &attrs
    {
      let (paragraph, size) = Self::paragraph_sized(title.as_deref(), width, height, config, &config.oval);
      let mut used = Rect::from_point_and_size(*cursor, size);

      Self::position_rect_on_edge(&config.continuation.start, location, &mut used);
      index.position_rect(location, &mut used);
      index.insert_shape(ShapeName::Oval, *id, used);

      let oval = Node::Closed(attrs, used, paragraph, Shape::Oval);
      return Some((used, oval));
    }
    None
  }

  fn create_rect(width: Option<f32>, height: Option<f32>, config: &ShapeConfig) -> Rect {
    let width = width.unwrap_or(config.width);
    let height = height.unwrap_or(config.height);
    Rect::from_xywh(0., 0., width, height)
  }

  fn box_from<'a>(pair: &Pair<'a, Rule>, config: &Config, index: &mut Index<'a>, cursor: &Point) -> Option<(Rect, Node<'a>)> {
    let closed = ClosedAttributes::from(pair, config, &config.rectangle);
    let mut attrs = Self::closed_attrs(closed);
    Self::copy_same_attributes(index, &mut attrs, ShapeName::Box);

    if let Attributes::Closed {
      title,
      width,
      height,
      padding,
      space,
      location,
      ..
    } = &attrs
    {
      let rect = Self::create_rect(*width, *height, &config.rectangle);
      let rect = Self::adjust_rect(&rect, config.continuation.direction, -*space);

      let (paragraph, size) = Self::paragraph_sized_(title.as_deref(), rect.size(), config);
      let mut inner = Rect::from_point_and_size(*cursor, size);
      inner.bottom += padding; // for text

      Self::adjust_topleft(&config.continuation, &mut inner);
      index.position_rect(location, &mut inner);

      let outer = Self::adjust_rect(&inner, config.continuation.direction, *space);
      index.add(ShapeName::Box,attrs.clone(), outer);

      // TODO explain the outer bounds concept with regards to the continuation cursor
      let bounds = Self::adjust_rect(&outer, config.continuation.direction, *padding);
      let rectangle = Node::Closed(attrs, inner, paragraph, Shape::Rectangle);
      return Some((bounds, rectangle));
    }
    None
  }

  fn closed_attrs(closed: ClosedAttributes) -> Attributes {
    Attributes::Closed {
      id: closed.id,
      index: closed.index,
      same: closed.same,
      width: closed.width,
      height: closed.height,
      padding: closed.padding,
      radius: closed.radius,
      space: closed.space,
      title: closed.title,
      location: closed.location,
      endings: closed.endings,
      stroke: closed.stroke,
      fill: closed.fill,
      text: closed.text,
      thickness: closed.thickness,
      effect: closed.effect,
    }
  }

  fn adjust_rect(rect: &Rect, direction: EdgeDirection, change: f32) -> Rect {
    let mut rect = *rect;
    match direction {
      EdgeDirection::Horizontal => rect.right += change,
      EdgeDirection::Vertical => rect.bottom += change
    }
    rect
  }

  fn arrow_from<'a>(pair: Pair<'a, Rule>, config: &Config, index: &mut Index<'a>, cursor: &Point) -> Option<(Rect, Node<'a>)> {
    let mut open = OpenAttributes::from(&pair, config);
    index.copy_open_attributes(&mut open, ShapeName::Arrow);

    let (mut attrs, _) = Attributes::open_attributes(&pair, config, Rule::open_attributes);
    Self::copy_same_attributes(index, &mut attrs, ShapeName::Arrow);

    if let Attributes::Open {
      source,
      movement,
      target,
      length,
      ref caption,
      endings,
      ..
    } = &attrs
    {
      let displacement = Self::movement_or_default(movement, target, length, &config.continuation.end);
      let points = index.points_from(cursor, source, &displacement, target, open.route);
      let rect = Bounds::bounds_from_points(&points);
      let used = Self::used_with_caption(&caption, rect);

      index.add(ShapeName::Arrow, attrs.clone(), rect);

      let mut endings = endings.clone();
      if endings == Endings::default() {
        endings.end = Ending::Arrow;
      }

      let shape = Shape::Arrow(points, caption.clone(), endings.clone());
      let node = Node::Open(attrs, rect, shape);

      return Some((used, node));
    }
    None
  }

  /// Captions can be place outside the rect for the shape
  fn used_with_caption(caption: &&Option<Caption>, rect: Rect) -> Rect {
    let mut used = rect;
    if let Some(caption) = &caption {
      let rect = caption.place_in_rect(&used);
      Bounds::bounds_from_rect(&mut used, rect);
    }
    used
  }

  fn line_from<'a>(pair: Pair<'a, Rule>, config: &Config, index: &mut Index<'a>, cursor: &Point) -> Option<(Rect, Node<'a>)> {
    let mut open = OpenAttributes::from(&pair, config);
    index.copy_open_attributes(&mut open, ShapeName::Line);

    let (mut attrs, _) = Attributes::open_attributes(&pair, config, Rule::open_attributes);
    Self::copy_same_attributes(index, &mut attrs, ShapeName::Line);

    match &attrs {
      Attributes::Closed {
        ..
      } => panic!("Wrong type"),
      Attributes::Open {
        source,
        target,
        movement,
        caption,
        length,
        ..
      } => {
        let displacement = Self::movement_or_default(movement, target, length, &config.continuation.end);
        let points = index.points_from(cursor, source, &displacement, target, open.route);

        let rect = Bounds::bounds_from_points(&points);
        let used = Self::used_with_caption(&caption, rect);

        index.add(ShapeName::Line, attrs.clone(), rect);

        let shape = Shape::Line(points, caption.clone(), open.endings);
        let node = Node::Open(attrs, rect, shape);
        Some((used, node))
      }
    }
  }

  fn movement_or_default(movement: &Option<Displacement>, target: &Option<ObjectEdge>, length: &f32, edge: &Edge) -> Option<Displacement> {
    match movement {
      Some(movement) => movement.clone().into(),
      None if target.is_none() => Displacement::new(*length, Unit::Px, edge.clone()).into(),
      _ => None
    }
  }

  fn sline_from<'a>(pair: Pair<'a, Rule>, config: &Config, index: &mut Index<'a>, cursor: &Point) -> Option<(Rect, Node<'a>)> {
    let (mut attrs, _) = Attributes::open_attributes(&pair, config, Rule::open_attributes);
    Self::copy_same_attributes(index, &mut attrs, ShapeName::Line);

    match &attrs {
      Attributes::Closed {
        ..
      } => panic!("Wrong type"),
      Attributes::Open {
        source,
        target,
        movement,
        caption,
        length,
        ref endings,
        stroke,
        ..
      } => {
        let mut movements = vec!();
        let mut points = vec!();
        if let Some(object) = source {
          movements.push(Movement::ObjectStart { object: object.clone() })
        } else {
          points.push(*cursor);
        }
        if let Some(movement) = movement {
          movements.push(Movement::Relative { displacement: movement.clone() })
        }
        if let Some(object) = target {
          movements.push(Movement::ObjectStart { object: object.clone() })
        }

        let start = index.point_index(source.as_ref(), &[]).unwrap_or(*cursor);
        let end = index.point_index(target.as_ref(), &[])
          .unwrap_or(Self::displace_from_start(start, movement, &config.continuation, *length));

        let mut rect = Rect::from_point_and_size(start, (0, 0));
        Bounds::bounds_from_point(&mut rect, &end);
        debug!("sline_from {:?} {:?}", pair.as_str(), stroke);

        index.add(ShapeName::Line, attrs.clone(), rect);

        let shape = Shape::Sline(vec!(start, end), caption.clone(), endings.clone());
        let node = Node::Open(attrs, rect, shape);
        Some((rect, node))
      }
    }
  }

  pub(crate) fn path_from<'a>(pair: Pair<'a, Rule>, config: &Config, index: &mut Index<'a>, cursor: &Point) -> Option<(Rect, Node<'a>)> {
    let open = OpenAttributes::from(&pair, config);
    let (attrs, _) = Attributes::open_attributes(&pair, config, Rule::open_attributes);

    let points = index.points_from_movements(cursor, &open.movements);
    let used = Bounds::bounds_from_points(&points);
    index.insert_shape(ShapeName::Path, open.id, used);

    let shape = Shape::Path(points, open.caption.clone());
    let node = Node::Open(attrs, used, shape);
    Some((used, node))
  }

  fn copy_same_attributes(index: &mut Index, attrs: &mut Attributes, shape: ShapeName) {
    let other = match attrs {
      Attributes::Closed { .. } => index.last_closed(shape.clone()),
      Attributes::Open { .. } => index.last_open(shape.clone())
    }.map(|(_, attrs)| attrs);
    attrs.copy_attributes(other);
  }

  fn text_from<'a>(pair: &Pair<'a, Rule>, config: &Config, index: &mut Index, cursor: &Point) -> Option<(Rect, Node<'a>)> {
    let id = Conversion::identified_in(pair);
    let title = Conversion::string_in(pair, Rule::inner).unwrap();
    let attributes = Rules::find_rule(pair, Rule::text_attributes).unwrap();
    let location = Conversion::location_for(pair, &config.unit);

    let fit = Rules::dig_rule(&attributes, Rule::fit);
    let paragraph = match fit {
      Some(_) => {
        let bounds = config.measure_string(title);
        Paragraph { text: title.into(), widths: vec![bounds.width()], height: bounds.height(), size: bounds.size() }
      }
      None => {
        let width = Conversion::width_into(&attributes, &config.unit).unwrap_or(config.text.width);
        let (widths, height) = config.measure_strings(title, width - 2. * TEXT_PADDING);
        let size = Size::new(width, height);
        Paragraph { text: title.into(), widths, height, size }
      }
    };

    let mut used = Rect::from_xywh(cursor.x, cursor.y, paragraph.size.width, paragraph.size.height);
    used.bottom += BLOCK_PADDING;

    Self::adjust_topleft(&config.continuation, &mut used);
    index.position_rect(&location, &mut used);

    index.insert_shape(ShapeName::Text,id, used);

    let shape = Shape::Text(paragraph, location.clone());
    let attrs = Attributes::Closed {
      id,
      index: 0,
      same: false,
      width: Some(used.width()),
      height: Some(used.height()),
      padding: 0.,
      radius: 0.,
      space: 0.,
      title: None,
      location,
      endings: None,
      stroke: Color::BLACK,
      fill: Color::TRANSPARENT,
      text: Color::BLACK,
      thickness: 1.,
      effect: Effect::Solid,
    };
    let text = Node::Closed(attrs, used, None, shape);
    Some((used, text))
  }

  fn dot_from<'a>(pair: &Pair<'a, Rule>, config: &Config, index: &mut Index, cursor: &Point) -> Option<(Rect, Node<'a>)> {
    let (mut attrs, attributes) = Attributes::open_attributes(pair, config, Rule::dot_attributes);
    Self::copy_same_attributes(index, &mut attrs, ShapeName::Dot);

    match &attrs {
      Attributes::Closed {
        ..
      } => panic!("Wrong type"),
      Attributes::Open {
        id,
        caption,
        source,
        ..
      } => {
        let radius = Conversion::radius_into(&attributes, &config.unit).unwrap_or(config.dot.pixels());

        let point = match source {
          Some(object) => {
            index.point_index(Some(object), &[]).unwrap()
          }
          None => *cursor
        };

        let mut bounds = Rect::from_xywh(point.x, point.y, 0., 0.);
        if let Some(caption) = &caption {
          let rect = Renderer::dot_offset_of(&point, &radius, caption);
          Bounds::bounds_from_rect(&mut bounds, rect);
        }

        index.insert_shape(ShapeName::Dot, *id, bounds);

        let shape = Shape::Dot(point, radius, caption.clone());
        let node = Node::Open(attrs, bounds, shape);
        Some((bounds, node))
      }
    }
  }

  fn flow_from<'a>(pair: Pair<'a, Rule>, cursor: &Point, config: &mut Config) -> Option<(Rect, Node<'a>)> {
    let length = Conversion::length_from(pair, &config.unit);
    let mut used = Rect::from_xywh(cursor.x, cursor.y, 0., 0.);
    if config.continuation.end.horizontal() {
      used.right += length.pixels();
    } else {
      used.bottom += length.pixels();
    }
    let node = Node::Move(used);
    Some((used, node))
  }

  fn move_from<'a>(pair: &Pair<'a, Rule>, config: &Config, index: &Index, cursor: &Point) -> Option<(Rect, Node<'a>)> {
    Conversion::movements_for(pair, &config.unit).map(|movements| {
      let used = if movements.is_empty() {
        let mut used = Rect::from_xywh(cursor.x, cursor.y, HEIGHT.pixels(), HEIGHT.pixels());
        Self::adjust_topleft(&config.continuation, &mut used);
        used
      } else {
        let points = index.points_from_movements(cursor, &movements);
        Rect::from_point_and_size(*points.last().unwrap(), (0., 0.))
      };
      (used, Node::Move(used))
    })
  }

  fn config_shape(config: &mut Config, pair: Pair<Rule>) {
    let mut inner = pair.into_inner();
    let name = inner.next().unwrap().as_str();
    let shape = match name {
      "box" => &mut config.rectangle,
      "circle" => &mut config.circle,
      "group" => &mut config.group,
      &_ => panic!("Not implemented for {:?}", name)
    };

    let unit = &config.unit;
    inner.for_each(|pair| {
      match pair.as_rule() {
        Rule::stroke => shape.stroke = Conversion::color_from(pair).unwrap_or(shape.stroke),
        Rule::padding => shape.padding = Conversion::length_from(pair, unit).pixels(),
        Rule::effect => shape.effect = Conversion::effect_from(pair),
        Rule::height => shape.height = Conversion::length_from(pair, unit).pixels(),
        Rule::width => shape.width = Conversion::length_from(pair, unit).pixels(),
        Rule::radius => shape.radius = Conversion::length_from(pair, unit).pixels(),
        Rule::space => shape.space = Conversion::length_from(pair, unit).pixels(),
        _ => {
          warn!("Ignored {:?}", pair);
        }
      }
    });
  }

  fn displace_from_start(start: Point, movement: &Option<Displacement>, flow: &Continuation, default: f32) -> Point {
    movement.as_ref().map(|movement| start.add(movement.offset())).unwrap_or_else(|| {
      let movement = Displacement::new(default, Unit::Px, flow.end.clone());
      start.add(movement.offset())
    })
  }

  fn paragraph_sized(title: Option<&str>, width: &Option<f32>, height: &Option<f32>, config: &Config, shape: &ShapeConfig) -> (Option<Paragraph>, Size) {
    let width = width.unwrap_or(shape.width);
    let height = height.unwrap_or(shape.height);

    let paragraph = title.map(|title| {
      let (widths, height) = config.measure_strings(title, width - 2. * TEXT_PADDING);
      let size = Size::new(width, height);
      Paragraph { text: title.into(), widths, height, size }
    });

    let height = paragraph.as_ref().map(|paragraph| height.max(paragraph.height)).unwrap_or(height);
    (paragraph, Size::new(width, height))
  }

  fn paragraph_sized_(title: Option<&str>, size: Size, config: &Config) -> (Option<Paragraph>, Size) {
    let width = size.width;
    let height = size.height;

    let paragraph = title.map(|title| {
      let (widths, height) = config.measure_strings(title, width - 2. * TEXT_PADDING);
      let size = Size::new(width, height);
      Paragraph { text: title.into(), widths, height, size }
    });

    let height = paragraph.as_ref().map(|paragraph| height.max(paragraph.height)).unwrap_or(height);
    (paragraph, Size::new(width, height))
  }

  fn position_rect_on_edge(start: &Edge, location: &Option<(Edge, Vec<Displacement>, ObjectEdge)>, used: &mut Rect) {
    let start = match location {
      Some((edge, _, _)) => edge,
      None => start
    };
    start.offset(used);
  }

  fn adjust_topleft(continuation: &Continuation, used: &mut Rect) {
    continuation.start.offset(used);
  }

  #[allow(dead_code)]
  fn find_node(&self, id: &str) -> Option<&Node<'_>> {
    Self::find_nodes(&self.nodes, id)
  }

  fn find_nodes<'a>(nodes: &'a [Node], node_id: &str) -> Option<&'a Node<'a>> {
    nodes.iter().find(|node| {
      match node {
        Node::Group(Attributes::Closed { id, .. }, _, nodes) => {
          if let Some(id) = id {
            if id == &node_id {
              return true;
            }
          }
          Self::find_nodes(nodes, node_id).is_some()
        }
        _ => false,
      }
    })
  }

  pub fn render_to_file(&mut self, filepath: &str) -> anyhow::Result<()> {
    let mut canvas = Canvas::try_new(self.size, None)?;
    self.write_to_file(filepath, &mut canvas)
  }

  pub fn shrink_to_file<P: AsRef<Path>>(&mut self, path: P, background: Option<Color>) -> anyhow::Result<()> {
    let rect = self.nodes.iter().find_map(|node| match node {
      Node::Canvas(size) => Some(Rect::from_size(*size)),
      _ => None
    }).unwrap_or(self.bounds);

    let rect = rect.with_outset(self.inset);
    let size = ISize::new(rect.width() as i32, rect.height() as i32);

    let mut canvas = Canvas::try_new(size, background)?;
    self.write_to_file(path, &mut canvas)
  }

  fn write_to_file<P: AsRef<Path>>(&mut self, filepath: P, canvas: &mut Canvas) -> anyhow::Result<()> {
    if self.nodes.iter().any(|node| matches!(node, Node::Grid)) {
      Renderer::render_grid(canvas, self.inset);
    }

    let (dx, dy) = (-self.bounds.left + self.inset.x, -self.bounds.top + self.inset.y);
    let (dx, dy) = (dx.trunc(), dy.trunc());
    canvas.translate(dx, dy);

    Renderer::render_to_canvas(canvas, &self.nodes);
    canvas.write_png(filepath)
  }
}

pub const TEXT_PADDING: f32 = 4.;

#[allow(dead_code)]
pub fn dump_nested(level: usize, pairs: Pairs<Rule>) {
  for pair in pairs.into_iter() {
    println!("{:level$} {:?}", level, pair);
    dump_nested(level + 1, pair.into_inner());
  }
}
