use log::warn;
use pest::iterators::{Pair, Pairs};
use pest::Parser;
use pest_derive::Parser;
use skia_safe::{Color, Font, ISize, Point, Rect, Size};
use std::f32::consts::SQRT_2;
use std::path::Path;

use crate::diagram::arc::Arc;
use crate::diagram::attributes::{ClosedAttributes, OpenAttributes};
use crate::diagram::bounds::Bounds;
use crate::diagram::check::check_statement;
use crate::diagram::conversion::Conversion;
use crate::diagram::index::{Index, ShapeName};
use crate::diagram::renderer::Renderer;
use crate::diagram::rules::Rules;
use crate::diagram::types::{Caption, Config, Continuation, Displacement, EdgeDirection, Ending, Endings, Movement, Node, Paragraph, Shape, ShapeConfig, StyledText, Unit, ARC_RADIUS, BLOCK_PADDING, HEIGHT, THICKNESS};
use crate::fonts;
use crate::skia::Canvas;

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
          Node::Open(_, _, Shape::Arc(ref arc, ..)) => cursor = arc.end,
          // The middle of the side is not where a slanted line ends.
          // A path can be the outline of a shape, so what follows goes beside it.
          Node::Open(_, _, Shape::Line(ref points, ..) | Shape::Arrow(ref points, ..) | Shape::Sline(ref points, ..)) => {
            cursor = points[points.len() - 1]
          }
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
    let mut closed = |name, shape, defaults| Some(Self::closed_from(&pair, name, shape, defaults, config, index, cursor));
    let result = match pair.as_rule() {
      Rule::circle => closed(ShapeName::Circle, Shape::Circle, &config.circle),
      Rule::cylinder => closed(ShapeName::Cylinder, Shape::Cylinder, &config.cylinder),
      Rule::diamond => closed(ShapeName::Diamond, Shape::Diamond, &config.diamond),
      Rule::ellipse => closed(ShapeName::Ellipse, Shape::Ellipse, &config.ellipse),
      Rule::file => closed(ShapeName::File, Shape::File, &config.file),
      Rule::oval => closed(ShapeName::Oval, Shape::Oval, &config.oval),
      Rule::grid => Some((Rect::new_empty(), Node::Grid)),
      Rule::canvas => Self::canvas_from(&pair, config),
      Rule::group => Some(Self::group_from(&pair, config, index, cursor)?),
      Rule::rectangle => Some(Self::box_from(&pair, config, index, cursor)),
      Rule::arc => Some(Self::arc_from(&pair, config, index, cursor)),
      Rule::arrow => Some(Self::arrow_from(&pair, config, index, cursor)),
      Rule::line => Some(Self::line_from(&pair, config, index, cursor)),
      Rule::sline => Some(Self::sline_from(&pair, config, index, cursor)),
      Rule::path => Some(Self::path_from(&pair, config, index, cursor)),
      Rule::text => Some(Self::text_from(&pair, config, index, cursor)),
      Rule::dot => Some(Self::dot_from(&pair, config, index, cursor)),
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
        Self::config_line(config, pair);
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

  fn group_from<'a>(pair: &Pair<'a, Rule>, config: &Config, index: &mut Index<'a>, cursor: &Point) -> Result<(Rect, Node<'a>), ParseError> {
    let mut attrs = ClosedAttributes::from(pair, config, &config.group);
    attrs.copy_same(index.last_closed(&ShapeName::Group));

    let mut inset = *cursor;
    inset.offset((attrs.padding, attrs.padding));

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
    let measured = Self::group_rect(&bounds, &attrs.title, attrs.padding, config);
    let mut positioned = measured.with_offset(inset - Point::new(bounds.left, bounds.top));
    Self::move_to_outline(&mut attrs, &ShapeName::Group, positioned.size());
    Self::adjust_topleft(&config.continuation, &mut positioned);
    index.position_rect(&attrs.location, &mut positioned);
    inset.offset(Point::new(positioned.left, positioned.top) - Point::new(measured.left, measured.top));

    let (nodes, bounds) = layout(&inset, index)?;
    let used = Self::group_rect(&bounds, &attrs.title, attrs.padding, config);

    index.add_closed(ShapeName::Group, &attrs, used);
    // The content determines the size, so a group cannot shrink
    let bounds = Self::adjust_rect(&used, config.continuation.direction, attrs.space);
    Ok((bounds, Node::Group(attrs, used, nodes)))
  }

  fn group_rect(bounds: &Rect, title: &[StyledText], padding: f32, config: &Config) -> Rect {
    let mut rect = bounds.with_outset((padding, padding));
    if !title.is_empty() {
      let width = rect.width() - 2. * TEXT_PADDING;
      let height: f32 = title.iter()
        .map(|text| Config::measure_strings(&text.text, &text.style.apply(&config.font), width).1)
        .sum();
      rect.bottom = bounds.bottom + height + TEXT_PADDING;
    }
    rect
  }

  fn closed_from<'a>(pair: &Pair<'a, Rule>, name: ShapeName, shape: Shape, defaults: &ShapeConfig, config: &Config, index: &mut Index<'a>, cursor: &Point) -> (Rect, Node<'a>) {
    let mut attrs = ClosedAttributes::from(pair, config, defaults);
    if name == ShapeName::Circle {
      let radius = std::mem::take(&mut attrs.radius);
      let diameter = Some(radius * 2.).filter(|diameter| *diameter > 0.);
      // With `fit` the width is for the text, and the circle goes around it
      if attrs.fit {
        attrs.height = attrs.height.or(diameter);
      } else {
        attrs.height = attrs.height.or(attrs.width).or(diameter);
        attrs.width = attrs.height;
      }
    }
    attrs.copy_same(index.last_closed(&name));

    let direction = config.continuation.direction;
    let (paragraph, mut size) = Self::paragraph_fitted(&mut attrs, &shape, config).unwrap_or_else(|| {
      let (title, size) = (&attrs.title, attrs.size(defaults));
      let size = match shape {
        // Otherwise it is not round anymore
        Shape::Circle => Size::new(size.width - attrs.space, size.height - attrs.space),
        _ => Self::adjust_rect(&Rect::from_size(size), direction, -attrs.space).size()
      };
      match shape {
        Shape::Diamond => Self::paragraph_in_diamond(title, size, config),
        _ => Self::paragraph_sized(title, size, Self::curves_height(&shape, attrs.radius), config)
      }
    });
    if name == ShapeName::Circle {
      size.width = size.height;
    }
    Self::move_to_outline(&mut attrs, &name, size);
    let mut used = Rect::from_point_and_size(*cursor, size);

    Self::adjust_topleft(&config.continuation, &mut used);
    index.position_rect(&attrs.location, &mut used);
    index.add_closed(name, &attrs, used);

    let bounds = Self::adjust_rect(&used, direction, attrs.space);
    (bounds, Node::Closed(attrs, used, paragraph, shape))
  }

  fn box_from<'a>(pair: &Pair<'a, Rule>, config: &Config, index: &mut Index<'a>, cursor: &Point) -> (Rect, Node<'a>) {
    let mut attrs = ClosedAttributes::from(pair, config, &config.rectangle);
    attrs.copy_same(index.last_closed(&ShapeName::Box));

    let direction = config.continuation.direction;
    let (paragraph, size) = Self::paragraph_fitted(&mut attrs, &Shape::Rectangle, config).unwrap_or_else(|| {
      let rect = Self::adjust_rect(&Rect::from_size(attrs.size(&config.rectangle)), direction, -attrs.space);
      Self::paragraph_sized(&attrs.title, rect.size(), 0., config)
    });
    let mut inner = Rect::from_point_and_size(*cursor, size);
    inner.bottom += attrs.padding; // for text
    Self::move_to_outline(&mut attrs, &ShapeName::Box, inner.size());

    Self::adjust_topleft(&config.continuation, &mut inner);
    index.position_rect(&attrs.location, &mut inner);

    let outer = Self::adjust_rect(&inner, direction, attrs.space);
    index.add_closed(ShapeName::Box, &attrs, outer);

    // TODO explain the outer bounds concept with regards to the continuation cursor
    let bounds = Self::adjust_rect(&outer, direction, attrs.padding);
    (bounds, Node::Closed(attrs, inner, paragraph, Shape::Rectangle))
  }

  /// The edge that a shape is placed by, like `.nw`, has to be on its outline too
  fn move_to_outline(attrs: &mut ClosedAttributes, name: &ShapeName, size: Size) {
    if let Some((edge, ..)) = &mut attrs.location {
      *edge = name.outline_edge(edge, size, attrs.radius);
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

  fn arc_from<'a>(pair: &Pair<'a, Rule>, config: &Config, index: &mut Index<'a>, cursor: &Point) -> (Rect, Node<'a>) {
    let mut attrs = OpenAttributes::from(pair, config);
    attrs.copy_same(index.last_open(&ShapeName::Arc));

    let start = index.point_index(attrs.source.as_ref(), &[]).unwrap_or(*cursor);
    let end = index.point_index(attrs.target.as_ref(), &[])
      .or_else(|| index.points_from_movements(&start, &attrs.movements).pop().filter(|_| !attrs.movements.is_empty()));

    let turn = attrs.turn.unwrap_or_default();
    let arc = match end {
      Some(end) => Arc::between(start, end, turn, attrs.radius),
      None => {
        let forward = match config.continuation.direction {
          EdgeDirection::Horizontal => Point::new(1., 0.),
          EdgeDirection::Vertical => Point::new(0., 1.),
        };
        Arc::quarter(start, forward, turn, attrs.radius.unwrap_or(ARC_RADIUS.pixels()))
      }
    };
    let rect = arc.bounds();
    index.add_line(ShapeName::Arc, &attrs, rect, arc.end);

    let shape = Shape::Arc(arc, attrs.captions.clone(), attrs.endings.clone());
    (Self::used_with_captions(&attrs.captions, rect), Node::Open(attrs, rect, shape))
  }

  fn arrow_from<'a>(pair: &Pair<'a, Rule>, config: &Config, index: &mut Index<'a>, cursor: &Point) -> (Rect, Node<'a>) {
    let (attrs, points, rect) = Self::connection_from(pair, ShapeName::Arrow, config, index, cursor);

    let mut endings = attrs.endings.clone();
    if endings == Endings::default() {
      endings.end = Ending::Arrow;
    }

    let shape = Shape::Arrow(points, attrs.captions.clone(), endings);
    (Self::used_with_captions(&attrs.captions, rect), Node::Open(attrs, rect, shape))
  }

  fn line_from<'a>(pair: &Pair<'a, Rule>, config: &Config, index: &mut Index<'a>, cursor: &Point) -> (Rect, Node<'a>) {
    let (attrs, points, rect) = Self::connection_from(pair, ShapeName::Line, config, index, cursor);

    let shape = Shape::Line(points, attrs.captions.clone(), attrs.endings.clone());
    (Self::used_with_captions(&attrs.captions, rect), Node::Open(attrs, rect, shape))
  }

  fn connection_from<'a>(pair: &Pair<'a, Rule>, name: ShapeName, config: &Config, index: &mut Index<'a>, cursor: &Point) -> (OpenAttributes<'a>, Vec<Point>, Rect) {
    let mut attrs = OpenAttributes::from(pair, config);
    attrs.copy_same(index.last_open(&name));

    let movement = attrs.total_movement()
      .or_else(|| attrs.target.is_none().then(|| Self::default_movement(&config.continuation, attrs.length)));
    let mut points = index.points_from(cursor, &attrs.source, movement, &attrs.target, attrs.route);
    if attrs.chop {
      index.chop(&mut points, attrs.source.as_ref(), attrs.target.as_ref());
    }
    let rect = Bounds::bounds_from_points(&points);
    index.add_line(name, &attrs, rect, points[points.len() - 1]);

    (attrs, points, rect)
  }

  /// Captions can be place outside the rect for the shape
  fn used_with_captions(captions: &[Caption], rect: Rect) -> Rect {
    let mut used = rect;
    for caption in Caption::place_all(captions, &rect) {
      Bounds::bounds_from_rect(&mut used, caption);
    }
    used
  }

  fn default_movement(flow: &Continuation, length: f32) -> Point {
    Displacement::new(length, Unit::Px, flow.end.clone()).offset()
  }

  fn sline_from<'a>(pair: &Pair<'a, Rule>, config: &Config, index: &mut Index<'a>, cursor: &Point) -> (Rect, Node<'a>) {
    let mut attrs = OpenAttributes::from(pair, config);
    attrs.copy_same(index.last_open(&ShapeName::Line));

    let start = index.point_index(attrs.source.as_ref(), &[]).unwrap_or(*cursor);
    let end = index.point_index(attrs.target.as_ref(), &[])
      .unwrap_or_else(|| start + attrs.total_movement().unwrap_or_else(|| Self::default_movement(&config.continuation, attrs.length)));

    let mut points = vec![start, end];
    if attrs.chop {
      index.chop(&mut points, attrs.source.as_ref(), attrs.target.as_ref());
    }
    let rect = Bounds::bounds_from_points(&points);

    index.add_line(ShapeName::Line, &attrs, rect, points[points.len() - 1]);

    let shape = Shape::Sline(points,attrs.captions.clone(), attrs.endings.clone());
    (rect, Node::Open(attrs, rect, shape))
  }

  fn path_from<'a>(pair: &Pair<'a, Rule>, config: &Config, index: &mut Index<'a>, cursor: &Point) -> (Rect, Node<'a>) {
    let attrs = OpenAttributes::from(pair, config);

    let start = attrs.source.as_ref().and_then(|source| index.point_from(source)).unwrap_or(*cursor);
    let mut points = index.points_from_movements(&start, &attrs.movements);
    points.extend(attrs.target.as_ref().and_then(|target| index.point_from(target)));
    if attrs.chop {
      let last = attrs.movements.last().and_then(|movement| match movement {
        Movement::ObjectEnd { object } => Some(object),
        _ => None
      });
      index.chop(&mut points, attrs.source.as_ref(), attrs.target.as_ref().or(last));
    }
    let used = Bounds::bounds_from_points(&points);
    index.insert_shape(ShapeName::Path, attrs.id, used);

    let shape = Shape::Path(points, attrs.captions.clone(), attrs.endings.clone());
    (used, Node::Open(attrs, used, shape))
  }

  fn text_from<'a>(pair: &Pair<'a, Rule>, config: &Config, index: &mut Index, cursor: &Point) -> (Rect, Node<'a>) {
    let id = Conversion::identified_in(pair);
    let attributes = Rules::find_rule(pair, Rule::text_attributes).unwrap();
    let location = Conversion::location_for(pair, &config.unit);

    let fit = Rules::dig_rule(&attributes, Rule::fit).is_some();
    let width = Conversion::width_into(&attributes, &config.unit).unwrap_or(config.text.width);
    let paragraphs: Vec<Paragraph> = Conversion::texts_from(&attributes).iter().flat_map(|StyledText { text, style }| {
      let font = style.apply(&config.font);
      text.split('\n').map(move |line| {
        let texts = vec![StyledText { text: line.into(), style: *style }];
        if fit {
          let width = Config::measure_in(line, &font).width();
          let height = fonts::line_height(&font);
          Paragraph { texts, widths: vec![width], height, size: Size::new(width, height) }
        } else {
          let (widths, height) = Config::measure_strings(line, &font, width - 2. * TEXT_PADDING);
          Paragraph { texts, widths, height, size: Size::new(width, height) }
        }
      })
    }).collect();

    let size = paragraphs.iter().fold(Size::default(), |size, Paragraph { size: line, .. }| {
      Size::new(size.width.max(line.width), size.height + line.height)
    });
    let mut used = Rect::from_point_and_size(*cursor, size);
    used.bottom += BLOCK_PADDING;

    Self::adjust_topleft(&config.continuation, &mut used);
    index.position_rect(&location, &mut used);

    index.insert_shape(ShapeName::Text, id, used);

    let shape = Shape::Text(paragraphs, location.clone());
    let mut attrs = ClosedAttributes {
      id,
      width: Some(used.width()),
      height: Some(used.height()),
      location,
      stroke: Color::BLACK,
      fill: Color::TRANSPARENT,
      text: Color::BLACK,
      thickness: THICKNESS,
      ..Default::default()
    };
    attributes.into_inner().for_each(|pair| match pair.as_rule() {
      Rule::stroke => attrs.stroke = Conversion::color_from(pair).unwrap_or(attrs.stroke),
      Rule::fill => attrs.fill = Conversion::fill_from(pair).unwrap_or(attrs.fill),
      _ => {}
    });
    (used, Node::Closed(attrs, used, None, shape))
  }

  fn dot_from<'a>(pair: &Pair<'a, Rule>, config: &Config, index: &mut Index<'a>, cursor: &Point) -> (Rect, Node<'a>) {
    let mut attrs = OpenAttributes::from(pair, config);
    attrs.copy_same_dot(index.last_open(&ShapeName::Dot));

    let radius = attrs.radius.unwrap_or(config.dot.pixels());
    let point = index.point_index(attrs.source.as_ref(), &[]).unwrap_or(*cursor);

    let mut bounds = Rect::from_xywh(point.x, point.y, 0., 0.);
    for rect in Renderer::dot_captions(&point, &radius, &attrs.captions) {
      Bounds::bounds_from_rect(&mut bounds, rect);
    }

    index.add_open(ShapeName::Dot, &attrs, bounds);

    let shape = Shape::Dot(point, radius, attrs.captions.clone());
    (bounds, Node::Open(attrs, bounds, shape))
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

  /// An arrow is a line too, so `set line` changes both
  fn config_line(config: &mut Config, pair: Pair<Rule>) {
    let unit = config.unit;
    let mut inner = pair.into_inner();
    let lines = match inner.next().unwrap().as_str() {
      "arrow" => vec![&mut config.arrow],
      _ => vec![&mut config.line, &mut config.arrow]
    };
    for line in lines {
      inner.clone().for_each(|pair| match pair.as_rule() {
        Rule::length => line.length = Conversion::length_from(pair, &unit).pixels(),
        Rule::stroke => line.stroke = Conversion::color_from(pair).or(line.stroke),
        Rule::thickness => line.thickness = Conversion::thickness_from(pair, &unit),
        Rule::effect => line.effect = Conversion::effect_from(pair),
        _ => warn!("Ignored {:?}", pair)
      });
    }
  }

  fn config_shape(config: &mut Config, pair: Pair<Rule>) {
    let mut inner = pair.into_inner();
    let name = inner.next().unwrap().as_str();
    let shape = match name {
      "box" => &mut config.rectangle,
      "circle" => &mut config.circle,
      "cylinder" => &mut config.cylinder,
      "diamond" => &mut config.diamond,
      "ellipse" => &mut config.ellipse,
      "file" => &mut config.file,
      "group" => &mut config.group,
      "oval" => &mut config.oval,
      &_ => panic!("Not implemented for {:?}", name)
    };

    let unit = &config.unit;
    let has = |rule| inner.clone().any(|pair| pair.as_rule() == rule);
    let (has_width, has_height) = (has(Rule::width), has(Rule::height));
    inner.for_each(|pair| {
      match pair.as_rule() {
        Rule::stroke => shape.stroke = Conversion::color_from(pair).unwrap_or(shape.stroke),
        Rule::padding => shape.padding = Conversion::length_from(pair, unit).pixels(),
        Rule::fill => shape.fill = Conversion::fill_from(pair).unwrap_or(shape.fill),
        Rule::text_color => shape.text = Conversion::color_from(pair).unwrap_or(shape.text),
        Rule::thickness => shape.thickness = Conversion::thickness_from(pair, unit),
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
    if name == "circle" {
      // The radius is not kept, because every circle after it would seem to have its own
      let radius = std::mem::take(&mut shape.radius);
      let diameter = match (has_height, has_width) {
        (true, _) => shape.height,
        (_, true) => shape.width,
        _ if radius > 0. => radius * 2.,
        _ => shape.height
      };
      (shape.width, shape.height) = (diameter, diameter);
    }
  }

  /// `reserved` is the part of the height that text cannot use
  fn paragraph_sized(title: &[StyledText], size: Size, reserved: f32, config: &Config) -> (Option<Paragraph>, Size) {
    if title.is_empty() { return (None, size) }
    let height = Self::wrapped_height(title, size.width, config);
    let size = Size::new(size.width, size.height.max(height + reserved));
    (Some(Paragraph { texts: title.to_vec(), widths: vec![], height, size }), size)
  }

  /// The higher the text, the less width it has. So this looks for the smallest height that fits,
  /// and makes the diamond higher when the text needs more than half of its height.
  fn paragraph_in_diamond(title: &[StyledText], size: Size, config: &Config) -> (Option<Paragraph>, Size) {
    if title.is_empty() { return (None, size) }
    let mut height = 0.;
    loop {
      let size = Size::new(size.width, size.height.max(height * 2.));
      let width = size.width * (1. - height / size.height);
      let needed = Self::wrapped_height(title, width, config);
      if needed <= height {
        return (Some(Paragraph { texts: title.to_vec(), widths: vec![], height, size: Size::new(width, height) }), size);
      }
      height = needed;
    }
  }

  /// The text of a cylinder is below the ellipse at the top, and a bit below the center
  fn curves_height(shape: &Shape, radius: f32) -> f32 {
    match shape {
      Shape::Cylinder => (radius * 2.5).ceil(),
      _ => 0.
    }
  }

  fn wrapped_height(title: &[StyledText], width: f32, config: &Config) -> f32 {
    Self::styled_lines(title, config)
      .map(|(line, font)| Config::measure_strings(line, &font, width - 2. * TEXT_PADDING).1)
      .sum()
  }

  fn styled_lines<'t>(title: &'t [StyledText], config: &'t Config) -> impl Iterator<Item=(&'t str, Font)> {
    title.iter().flat_map(|text| {
      let font = text.style.apply(&config.font);
      text.text.split('\n').map(move |line| (line, font.clone()))
    })
  }

  /// Sets the size that is not given explicitly, so that `same` can repeat it
  fn paragraph_fitted(attrs: &mut ClosedAttributes, shape: &Shape, config: &Config) -> Option<(Option<Paragraph>, Size)> {
    let title = Some(&attrs.title).filter(|title| attrs.fit && !title.is_empty())?;
    // The largest text that fits in a diamond has half of its width and height
    let text_part = if *shape == Shape::Diamond { 0.5 } else { 1. };
    let (width, text_height) = match attrs.width {
      Some(width) => (width, Self::wrapped_height(title, width * text_part, config)),
      None => {
        let (widest, height) = Self::styled_lines(title, config).fold((0., 0.), |(widest, height): (f32, f32), (line, font)| {
          (widest.max(fonts::measure(line, &font)), height + fonts::line_height(&font))
        });
        (widest.ceil() + FIT_SPACE.0, height)
      }
    };
    let height = text_height + FIT_SPACE.1;
    let (width, height) = match shape {
      Shape::Circle => {
        let diameter = width.hypot(height).ceil();
        (diameter, diameter)
      }
      // Pikchr treats it like a box, and then the outline runs through the first and last letter
      Shape::Ellipse => ((width * SQRT_2).ceil(), (height * SQRT_2).ceil()),
      Shape::Diamond => (width / text_part, height / text_part),
      Shape::Oval => (width.max(height), height),
      Shape::Cylinder => (width, height + Self::curves_height(shape, attrs.radius)),
      // The text stays in the center, so the fold takes space at both sides
      Shape::File => (width, height + (attrs.radius * 2.).ceil()),
      _ => (width, height)
    };

    let size = Size::new(attrs.width.unwrap_or(width), attrs.height.unwrap_or(height).max(text_height));
    let paragraph = Paragraph { texts: title.clone(), widths: vec![], height: text_height, size: Size::new(size.width * text_part, text_height) };
    attrs.width = Some(size.width);
    attrs.height = Some(size.height);
    Some((Some(paragraph), size))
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
        Node::Group(ClosedAttributes { id, .. }, _, nodes) => {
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
    let canvas = Self::canvas_for(filepath.as_ref(), self.size, None)?;
    self.write_to_file(filepath, canvas)
  }

  fn canvas_for(path: &Path, size: ISize, background: Option<Color>) -> anyhow::Result<Canvas> {
    match path.extension() {
      Some(extension) if extension.eq_ignore_ascii_case("svg") => Canvas::try_new_svg(size, background),
      _ => Canvas::try_new(size, background),
    }
  }

  /// Writes SVG when the extension is `svg`, and PNG otherwise
  pub fn shrink_to_file<P: AsRef<Path>>(&mut self, path: P, background: Option<Color>) -> anyhow::Result<()> {
    let rect = self.nodes.iter().find_map(|node| match node {
      Node::Canvas(size) => Some(Rect::from_size(*size)),
      _ => None
    }).unwrap_or(self.bounds);

    let rect = rect.with_outset(self.inset);
    let size = ISize::new(rect.width() as i32, rect.height() as i32);

    let canvas = Self::canvas_for(path.as_ref(), size, background)?;
    self.write_to_file(path, canvas)
  }

  fn write_to_file<P: AsRef<Path>>(&mut self, filepath: P, mut canvas: Canvas) -> anyhow::Result<()> {
    if self.nodes.iter().any(|node| matches!(node, Node::Grid)) {
      Renderer::render_grid(&mut canvas, self.inset);
    }

    let (dx, dy) = (-self.bounds.left + self.inset.x, -self.bounds.top + self.inset.y);
    let (dx, dy) = (dx.trunc(), dy.trunc());
    canvas.translate(dx, dy);

    Renderer::render_to_canvas(&mut canvas, &self.nodes);
    canvas.write(filepath)
  }
}

pub const TEXT_PADDING: f32 = 4.;
// Pikchr adds 0.08in to the width and 0.07in to the height, rounded here to whole pixels
const FIT_SPACE: (f32, f32) = (12., 10.);

#[allow(dead_code)]
pub fn dump_nested(level: usize, pairs: Pairs<Rule>) {
  for pair in pairs.into_iter() {
    println!("{:level$} {:?}", level, pair);
    dump_nested(level + 1, pair.into_inner());
  }
}
