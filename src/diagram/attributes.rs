use crate::diagram::arc::Turn;
use crate::diagram::conversion::Conversion;
use crate::diagram::parser::Rule;
use crate::diagram::types::{Caption, Config, Displacement, Edge, Endings, LineConfig, Movement, ObjectEdge, Radius, ShapeConfig, StyledText};
use crate::skia::Effect;
use pest::iterators::Pair;
use skia_safe::{Color, Point, Size};

pub(crate) type EdgeMovement = (Edge, Vec<Displacement>, ObjectEdge);

#[derive(Clone, Debug, Default, PartialEq)]
pub struct ClosedAttributes<'a> {
  pub(crate) id: Option<&'a str>,
  pub(crate) same: bool,
  pub(crate) fit: bool,
  pub(crate) width: Option<f32>,
  pub(crate) height: Option<f32>,
  pub(crate) padding: f32,
  pub(crate) radius: Radius,
  pub(crate) space: f32,
  pub(crate) title: Vec<StyledText>,
  pub(crate) location: Option<EdgeMovement>,
  pub(crate) endings: Option<Endings>,
  pub(crate) stroke: Color,
  pub(crate) fill: Color,
  pub(crate) text: Color,
  pub(crate) thickness: f32,
  pub(crate) effect: Effect,
}

impl<'a> ClosedAttributes<'a> {
  pub(crate) fn from(pair: &Pair<'a, Rule>, config: &Config, shape: &ShapeConfig) -> Self {
    let mut attrs = ClosedAttributes {
      padding: shape.padding,
      radius: shape.radius,
      space: shape.space,
      stroke: shape.stroke,
      fill: shape.fill,
      text: shape.text,
      thickness: shape.thickness,
      effect: shape.effect,
      ..Default::default()
    };
    pair.clone().into_inner().for_each(|pair| {
      match pair.as_rule() {
        Rule::identified => attrs.id = Some(pair.into_inner().next().unwrap().as_str()),
        Rule::closed_attributes => attrs.read(&pair, config, shape),
        _ => {}
      }
    });
    attrs
  }

  fn read(&mut self, pair: &Pair<'a, Rule>, config: &Config, shape: &ShapeConfig) {
    self.title = Conversion::texts_from(pair);
    pair.clone().into_inner().for_each(|pair| {
      match pair.as_rule() {
        Rule::string | Rule::text_style => {}
        Rule::same => self.same = true,
        Rule::fit => self.fit = true,
        Rule::height => self.height = Conversion::length_from_(pair, &config.unit, shape.height).pixels().into(),
        Rule::width => self.width = Conversion::length_from_(pair, &config.unit, shape.width).pixels().into(),
        Rule::padding => self.padding = Conversion::length_from(pair, &config.unit).pixels(),
        Rule::space => self.space = Conversion::length_from(pair, &config.unit).pixels(),
        Rule::location => self.location = Some(Conversion::location_from(pair, &config.unit)),
        Rule::stroke => self.stroke = Conversion::color_from(pair).unwrap_or(self.stroke),
        Rule::fill => self.fill = Conversion::fill_from(pair).unwrap_or(self.fill),
        Rule::thickness => self.thickness = Conversion::thickness_from(pair, &config.unit),
        Rule::effect => self.effect = Conversion::effect_from(pair),
        Rule::radius => self.radius = Conversion::length_from(pair, &config.unit).pixels(),
        Rule::text_color => self.text = Conversion::color_from(pair).unwrap_or(self.text),
        Rule::endings => self.endings = Conversion::endings_from(pair).into(),
        Rule::continuation => {}
        _ => panic!("Unexpected {:?}", pair)
      }
    });
  }

  pub(crate) fn size(&self, shape: &ShapeConfig) -> Size {
    Size::new(self.width.unwrap_or(shape.width), self.height.unwrap_or(shape.height))
  }

  pub(crate) fn copy_same(&mut self, last: Option<&ClosedAttributes>) {
    let Some(last) = last.filter(|_| self.same && !self.fit) else { return };
    self.width = self.width.or(last.width);
    self.height = self.height.or(last.height);
  }
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct OpenAttributes<'a> {
  pub(crate) id: Option<&'a str>,
  pub(crate) same: bool,
  pub(crate) route: bool,
  pub(crate) chop: bool,
  pub(crate) closed: bool,
  pub(crate) fill: Color,
  pub(crate) captions: Vec<Caption>,
  pub(crate) length: f32,
  pub(crate) radius: Option<Radius>,
  pub(crate) turn: Option<Turn>,
  pub(crate) endings: Endings,
  pub(crate) source: Option<ObjectEdge>,
  pub(crate) target: Option<ObjectEdge>,
  pub(crate) movements: Vec<Movement>,
  pub(crate) stroke: Option<Color>,
  pub(crate) thickness: f32,
  pub(crate) effect: Effect,
}

impl<'a> OpenAttributes<'a> {
  pub(crate) fn from(pair: &Pair<'a, Rule>, config: &Config) -> Self {
    let line = match pair.as_rule() {
      Rule::arrow => config.arrow.clone(),
      Rule::dot => LineConfig::default(),
      _ => config.line.clone()
    };
    let mut attrs = OpenAttributes {
      length: line.length,
      stroke: line.stroke,
      thickness: line.thickness,
      effect: line.effect,
      ..Default::default()
    };
    pair.clone().into_inner().for_each(|pair| {
      match pair.as_rule() {
        Rule::identified => attrs.id = Some(pair.into_inner().next().unwrap().as_str()),
        Rule::open_attributes | Rule::path_attributes | Rule::dot_attributes | Rule::arc_attributes => attrs.read(&pair, config),
        _ => panic!("Unexpected {:?}", pair)
      }
    });
    attrs
  }

  fn read(&mut self, pair: &Pair<'a, Rule>, config: &Config) {
    let captions = pair.clone().into_inner().filter(|pair| pair.as_rule() == Rule::caption).collect();
    self.captions = Conversion::captions_from(captions, config);

    pair.clone().into_inner().for_each(|pair| {
      match pair.as_rule() {
        Rule::endings => self.endings = Conversion::endings_from(pair),
        Rule::caption => {}
        Rule::length => self.length = Conversion::length_from(pair, &config.unit).pixels(),
        Rule::radius => self.radius = Some(Conversion::length_from(pair, &config.unit).pixels()),
        Rule::same => self.same = true,
        Rule::turn => self.turn = Some(pair.as_str().into()),
        Rule::route => self.route = true,
        Rule::chop => self.chop = true,
        Rule::close => self.closed = true,
        Rule::fill => self.fill = Conversion::fill_from(pair).unwrap_or(self.fill),
        Rule::source => self.source = Some(Conversion::fraction_edge_from(pair)),
        Rule::target => self.target = Some(Conversion::fraction_edge_from(pair)),
        Rule::stroke => self.stroke = Conversion::color_from(pair).or(self.stroke),
        Rule::thickness => self.thickness = Conversion::thickness_from(pair, &config.unit),
        Rule::effect => self.effect = Conversion::effect_from(pair),
        Rule::rel_movement | Rule::abs_movement => {
          self.movements.push(Conversion::movement_from(pair, &config.unit))
        }
        _ => panic!("Unexpected {:?}", pair)
      }
    });
  }

  /// Lines and arrows are straight, so their relative movements add up to one
  pub(crate) fn total_movement(&self) -> Option<Point> {
    self.movements.iter().filter_map(|movement| match movement {
      Movement::Relative { displacement } => Some(displacement.offset()),
      _ => None
    }).reduce(|total, offset| total + offset)
  }

  pub(crate) fn copy_same(&mut self, last: Option<&OpenAttributes>) {
    let Some(last) = last.filter(|_| self.same) else { return };
    self.endings = last.endings.clone();
    self.radius = self.radius.or(last.radius);
    self.turn = self.turn.or(last.turn);
    if self.movements.is_empty() {
      self.movements.clone_from(&last.movements);
    }
    for (caption, last) in self.captions.iter_mut().zip(&last.captions) {
      caption.rect_edge = last.rect_edge.clone();
      caption.caption_edge = last.caption_edge.clone();
      caption.opaque = last.opaque;
    }
  }

  /// Leaves the caption alone, because dots around a shape each need their own alignment
  pub(crate) fn copy_same_dot(&mut self, last: Option<&OpenAttributes>) {
    let Some(last) = last.filter(|_| self.same) else { return };
    self.radius = self.radius.or(last.radius);
    self.stroke = self.stroke.or(last.stroke);
  }
}

#[cfg(test)]
mod tests {
  use crate::diagram::attributes::OpenAttributes;
  use crate::diagram::conversion::Conversion;
  use crate::diagram::parser::Rule;
  use crate::diagram::types::EdgeDirection::Vertical;
  use crate::diagram::types::{Caption, Config, Edge, Ending, Endings, Length, ObjectEdge, Unit, THICKNESS};
  use skia_safe::Color;

  fn attrs_from(string: &str, config: Option<Config>) -> OpenAttributes<'_> {
    let config = config.unwrap_or_default();
    let mut top = Conversion::pairs_for(Rule::picture, string);
    let next = top.next().unwrap();
    OpenAttributes::from(&next, &config)
  }

  #[test]
  fn test_attributes() {
    let string = r#"
      path.ui13 <-> ln 2cm from id1.n end id2.s same stroke red thick 1in up 3in right 0.5in down 2in left 0.5in down 1in left "jQuery 😇" above
      "#;

    let attrs = attrs_from(string, None);
    assert_eq!(Some("ui13"), attrs.id);
    assert_eq!(Endings { start: Ending::Arrow, end: Ending::Arrow }, attrs.endings);
    assert_eq!(Length::new(2., Unit::Cm).pixels(), attrs.length);
    assert_eq!(Some(ObjectEdge { id: "id1".into(), edge: Edge { direction: Vertical, x: 0.0, y: -0.5 } }), attrs.source);
    assert_eq!(Some(ObjectEdge { id: "id2".into(), edge: Edge { direction: Vertical, x: 0.0, y: 0.5 } }), attrs.target);
    assert!(attrs.same);
    assert_eq!(Some(Color::from(0xFFE03131)), attrs.stroke);
    assert_eq!(THICKNESS * 1.5, attrs.thickness);
    assert_eq!(6, attrs.movements.len());
    assert!(matches!(&attrs.captions[..], [Caption { text, .. }] if text == "jQuery 😇"));
  }
}
