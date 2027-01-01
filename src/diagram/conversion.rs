#![allow(dead_code)]

use log::warn;
use pest::iterators::{Pair, Pairs};
use pest::Parser;
use skia_safe::{Color, Font, Size};

use crate::diagram::index::ShapeName;
use crate::diagram::parser::{DiagramParser, Rule};
use crate::diagram::rules::Rules;
use crate::diagram::types::{Caption, Config, Displacement, Edge, EdgeDirection, Ending, Endings, Continuation, Length, Movement, ObjectEdge, StyledText, Thickness, Unit, THICKNESS};
use crate::fonts::{self, Style};
use crate::skia::Effect;

#[cfg(test)]
mod tests;


pub(crate) struct Conversion;

impl Conversion {
  pub(crate) fn pair_for(rule: Rule, string: &str) -> Pair<'_, Rule> {
    Self::pairs_for(rule, string).next().unwrap()
  }

  pub(crate) fn pairs_for(rule: Rule, string: &str) -> Pairs<'_, Rule> {
    DiagramParser::parse(rule, string).unwrap()
  }

  fn next_to_f32(iter: &mut Pairs<Rule>) -> Option<f32> {
    iter.next().and_then(|p| p.as_str().parse::<f32>().ok())
  }

  fn next_to_string<'a>(iter: &mut Pairs<'a, Rule>) -> Option<&'a str> {
    iter.next().map(|p| p.as_str())
  }

  fn inner_string<'a>(iter: &mut Pairs<'a, Rule>) -> Option<&'a str> {
    let mut pairs = iter.next().unwrap().into_inner();
    pairs.next();
    pairs.next().map(|p| p.as_str())
  }

  // The stroke colors of Excalidraw. It has no magenta, so that is a lighter shade of its purple.
  pub(crate) fn color_named(name: &str) -> Option<Color> {
    match name {
      "black" => Color::new(0xFF1E1E1E),
      "white" => Color::WHITE,
      "red" => Color::new(0xFFE03131),
      "green" => Color::new(0xFF2F9E44),
      "yellow" => Color::new(0xFFF08C00),
      "blue" => Color::new(0xFF1971C2),
      "cyan" => Color::new(0xFF0C8599),
      "teal" => Color::new(0xFF099268),
      "violet" => Color::new(0xFF6741D9),
      "magenta" => Color::new(0xFFBE4BDB),
      "brown" => Color::new(0xFF846358),
      "orange" => Color::new(0xFFE8590C),
      "pink" => Color::new(0xFFC2255C),
      "purple" => Color::new(0xFF9C36B5),
      "gray" | "grey" | "dgray" | "dgrey" => Color::new(0xFF343A40),
      "lgray" | "lgrey" => Color::LIGHT_GRAY,
      _ => return None
    }.into()
  }

  // The background colors of Excalidraw, light enough for black text.
  // It has no magenta, so that is a darker shade of its purple.
  // The other missing names are the same as for strokes.
  fn fill_named(name: &str) -> Option<Color> {
    match name {
      "red" => Color::new(0xFFFFC9C9),
      "green" => Color::new(0xFFB2F2BB),
      "yellow" => Color::new(0xFFFFEC99),
      "blue" => Color::new(0xFFA5D8FF),
      "cyan" => Color::new(0xFF99E9F2),
      "teal" => Color::new(0xFF96F2D7),
      "violet" => Color::new(0xFFD0BFFF),
      "magenta" => Color::new(0xFFDA77F2),
      "brown" => Color::new(0xFFEADDD7),
      "orange" => Color::new(0xFFFFD8A8),
      "pink" => Color::new(0xFFFCC2D7),
      "purple" => Color::new(0xFFEEBEFA),
      "gray" | "grey" | "lgray" | "lgrey" => Color::new(0xFFE9ECEF),
      _ => return Self::color_named(name)
    }.into()
  }

  pub(crate) fn fill_from(pair: Pair<Rule>) -> Option<Color> {
    Self::named_or_rgb(pair, Self::fill_named)
  }

  pub(crate) fn color_from(pair: Pair<Rule>) -> Option<Color> {
    Self::named_or_rgb(pair, Self::color_named)
  }

  fn named_or_rgb(pair: Pair<Rule>, named: fn(&str) -> Option<Color>) -> Option<Color> {
    let pair = pair.into_inner().next()?;
    match pair.as_rule() {
      Rule::id => named(pair.as_str()),
      Rule::rgb => {
        let rgb = u32::from_str_radix(&pair.as_str()[1..], 16).unwrap();
        Some(Color::new(0xFF000000 | rgb))
      }
      _ => panic!("Unexpected rule for color {:?}", pair.as_rule())
    }
  }

  pub(crate) fn str_for<'a>(pair: &Pair<'a, Rule>, rule: Rule) -> Option<&'a str> {
    Rules::find_rule(pair, rule)
      .map(|p| p.as_str())
  }

  pub(crate) fn string_in<'a>(pair: &Pair<'a, Rule>, rule: Rule) -> Option<&'a str> {
    Rules::dig_rule(pair, rule)
      .map(|p| p.as_str())
  }

  pub(crate) fn string_for(pair: &Pair<Rule>, rule: Rule) -> Option<String> {
    Rules::find_rule(pair, rule)
      .map(Self::string_from)
  }

  /// A style belongs to the string before it
  pub(crate) fn texts_from(attributes: &Pair<Rule>) -> Vec<StyledText> {
    let mut texts: Vec<StyledText> = vec![];
    attributes.clone().into_inner().for_each(|pair| match pair.as_rule() {
      Rule::string => texts.push(StyledText { text: Self::string_from(pair), style: Style::default() }),
      Rule::text_style => texts.last_mut().expect("string before style").style.add(pair.as_str()),
      _ => {}
    });
    texts
  }

  pub(crate) fn string_from(pair: Pair<Rule>) -> String {
    let str = pair.clone().into_inner()
      .next().unwrap().as_str();
    str.replace("\\n", "\n")
  }

  pub(crate) fn identified_in<'a>(pair: &Pair<'a, Rule>) -> Option<&'a str> {
    Rules::dig_rule(pair, Rule::identified)
      .map(|p| p.into_inner().next().unwrap().as_str())
  }

  pub(crate) fn font_from(pair: Pair<Rule>, unit: &Unit) -> Font {
    let mut family = fonts::SANS.to_owned();
    let mut size = fonts::DEFAULT_SIZE;

    let pairs = pair.into_inner();
    pairs.for_each(|pair| match pair.as_rule() {
      Rule::string => {
        family = Self::string_from(pair);
      }
      Rule::size => {
        size = Conversion::length_from(pair, unit).pixels();
      }
      _ => warn!("Unexpected rule for font {:?}", pair.as_rule())
    });

    fonts::font(&family, size)
  }

  pub(crate) fn caption_from(pair: Pair<Rule>, config: &Config) -> Caption {
    let StyledText { text, style } = Self::texts_from(&pair).remove(0);
    let mut alignment: Option<(Edge, Edge)> = None;
    let mut opaque = false;

    let pairs = pair.into_inner();
    pairs.for_each(|pair| match pair.as_rule() {
      Rule::string | Rule::text_style => {}
      Rule::alignment => {
        let string = pair.as_str();
        alignment = match string {
          "ljust" => (Edge::left(), Edge::left()),
          "top" => (Edge::above(), Edge::above()),
          "center" => (Edge::center(), Edge::center()),
          "bottom" => (Edge::below(), Edge::below()),
          _ => (string.into(), Edge::from(string).mirror())
        }.into();
      }
      Rule::opaque => { opaque = true }
      _ => panic!("Unexpected rule for caption {:?}", pair.as_rule())
    });

    let (rect_edge, caption_edge) = alignment.unwrap_or((Edge::center(), Edge::below()));
    let font = style.apply(&config.font);
    let bounds = Config::measure_in(&text, &font);
    let line_height = fonts::line_height(&font);
    Caption { text, style, rect_edge, caption_edge, bounds, line_height, opaque }
  }

  /// Without alignment the first caption goes above the center and the others below it, unless another is above already
  pub(crate) fn captions_from(pairs: Vec<Pair<Rule>>, config: &Config) -> Vec<Caption> {
    let is_aligned = |pair: &Pair<Rule>| Rules::find_rule(pair, Rule::alignment).is_some();
    let aligned: Vec<bool> = pairs.iter().map(is_aligned).collect();
    let mut captions: Vec<Caption> = pairs.into_iter().map(|pair| Self::caption_from(pair, config)).collect();

    let mut above_is_taken = captions.iter().zip(&aligned).any(|(caption, aligned)| *aligned && caption.caption_edge.y > 0.);
    for (caption, _) in captions.iter_mut().zip(aligned).filter(|(_, aligned)| !aligned) {
      if above_is_taken {
        caption.caption_edge = Edge::above();
      }
      above_is_taken = true;
    }
    captions
  }

  pub(crate) fn movement_from(pair: Pair<Rule>, unit: &Unit) -> Movement {
    match pair.as_rule() {
      Rule::rel_movement => {
        Self::rel_movement_from(pair, unit)
      }
      Rule::abs_movement => {
        Self::abs_movement_from(pair)
      }
      _ => panic!("Unexpected {:?}", pair)
    }
  }

  pub(crate) fn rel_movement_from(pair: Pair<Rule>, unit: &Unit) -> Movement {
    let displacement = Self::displacement_from(pair, unit);
    Movement::Relative { displacement }
  }

  pub(crate) fn abs_movement_from(pair: Pair<Rule>) -> Movement {
    Movement::ObjectEnd { object: Self::fraction_edge_from(pair) }
  }

  pub(crate) fn length_in(pair: &Pair<Rule>, rule: Rule, unit: &Unit) -> Option<Length> {
    Rules::dig_rule(pair, rule)
      .map(|pair| Self::length_from(pair, unit))
  }

  pub(crate) fn length_from(pair: Pair<Rule>, unit: &Unit) -> Length {
    let mut width = pair.into_inner();
    let length = Self::next_to_f32(&mut width).unwrap();
    let unit = Self::next_to_string(&mut width).map(|str| str.into()).unwrap_or(*unit);
    Length::new(length, unit)
  }

  pub(crate) fn sized_from(pair: Pair<Rule>, unit: &Unit) -> Size {
    let mut sized = pair.into_inner();
    let width = Self::next_to_f32(&mut sized).expect("width as f32");
    let height = Self::next_to_f32(&mut sized).expect("height as f32");
    let unit = Self::next_to_string(&mut sized).map(|str| str.into()).unwrap_or(*unit);
    Size::new(Length::pixels_for(width, unit), Length::pixels_for(height, unit))
  }

  pub(crate) fn width_into(attributes: &Pair<Rule>, unit: &Unit) -> Option<f32> {
    Conversion::length_in(attributes, Rule::width, unit)
      .map(|length| length.pixels())
  }

  pub(crate) fn length_from_(pair: Pair<Rule>, unit: &Unit, size: f32) -> Length {
    let mut pairs = pair.into_inner();
    let factor = Self::next_to_f32(&mut pairs).unwrap();
    match Self::next_to_string(&mut pairs).map(|str| str.into()) {
      Some(Unit::Unit) => {
        Length::new(factor * size, Unit::Px)
      }
      Some(unit) => {
        Length::new(factor, unit)
      }
      None => Length::new(factor, *unit)
    }
  }

  fn object_edge_from_degrees(pair: Pair<Rule>) -> ObjectEdge {
    let mut inner = pair.into_inner();

    let id = Self::next_to_string(&mut inner).unwrap();
    let edge = inner.next().map(Self::edge_from).unwrap_or(Edge::center());

    ObjectEdge::new(id, edge)
  }

  pub(crate) fn continuation_in(pair: &Pair<Rule>) -> Option<Continuation> {
    Rules::dig_rule(pair, Rule::continuation)
      .map(|pair| Continuation::new(pair.as_str()))
  }

  pub(crate) fn fraction_edge_for(pair: &Pair<Rule>, rule: Rule) -> Option<ObjectEdge> {
    Rules::find_rule(pair, rule)
      .map(Self::fraction_edge_from)
  }

  pub(crate) fn fraction_edge_from(pair: Pair<Rule>) -> ObjectEdge {
    let mut fraction: Option<f32> = None;
    let mut object: Option<ObjectEdge> = None;

    pair.into_inner().for_each(|pair| match pair.as_rule() {
      Rule::fraction => {
        let mut inner = pair.into_inner();
        let x = Self::next_to_f32(&mut inner).unwrap();
        let y = Self::next_to_f32(&mut inner).unwrap();
        fraction = Some(x / y);
      }
      Rule::object_edge => {
        object = Some(Self::object_edge_from_degrees(pair));
      }
      _ => panic!("Unexpected rule {:?}", pair.as_rule())
    });

    let mut object = object.unwrap();
    if let Some(fraction) = fraction {
      match object.edge.direction {
        EdgeDirection::Horizontal => { object.edge.y = fraction - 0.5 }
        EdgeDirection::Vertical => { object.edge.x = fraction - 0.5 }
      }
    }
    object
  }

  pub(crate) fn displacement_from(pair: Pair<Rule>, unit: &Unit) -> Displacement {
    let length = Rules::find_rule(&pair, Rule::offset)
      .map(|pair| Self::length_from(pair, unit)).unwrap();
    let direction = Self::str_for(&pair, Rule::direction).unwrap();
    Displacement { length, edge: direction.into() }
  }

  pub(crate) fn movements_for(pair: &Pair<Rule>, unit: &Unit) -> Option<Vec<Movement>> {
    Rules::find_rule(pair, Rule::movements)
      .map(|pair| {
        pair.into_inner()
          .map(|inner| Self::movement_from(inner, unit))
          .collect::<Vec<_>>()
      })
  }

  pub(crate) fn edge_from(pair: Pair<Rule>) -> Edge {
    let next = pair.into_inner().next().unwrap();
    let str = next.as_str();

    let degrees = match next.as_rule() {
      Rule::compass => {
        match str {
          "n" => 360,
          "ne" => 45,
          "e" => 90,
          "se" => 135,
          "s" => 180,
          "sw" => 225,
          "w" => 270,
          "nw" => 315,
          "c" => return Edge::center(),
          _ => panic!("unexpected compass direction {}", str)
        }
      }
      Rule::degrees => str.parse().unwrap(),
      Rule::hours => Self::hours(str),
      _ => panic!("unexpected rule")
    };
    Edge::from(degrees as f32)
  }

  pub(crate) fn hours(str: &str) -> i32 {
    let colon = str.find(':').unwrap();
    let hour = str[0..colon].parse::<i32>().unwrap();
    let minutes = &str[(colon + 1)..];
    let minutes = if minutes.is_empty() {
      0.
    } else {
      minutes.parse::<f32>().unwrap() * 30. / 60.
    };
    hour * 30 + minutes as i32
  }

  pub(crate) fn location_for(pair: &Pair<Rule>, unit: &Unit) -> Option<(Edge, Vec<Displacement>, ObjectEdge)> {
    Rules::find_rule(pair, Rule::location)
      .map(|p| Self::location_from(p, unit))
  }

  pub(crate) fn location_from(pair: Pair<Rule>, unit: &Unit) -> (Edge, Vec<Displacement>, ObjectEdge) {
    let mut object: Option<ObjectEdge> = None;
    let mut directions: Vec<Displacement> = vec![];
    let mut edge: Option<Edge> = None;
    let mut has_edge = false;

    for pair in pair.into_inner() {
      match pair.as_rule() {
        rule if rule.is_location_object() => {
          has_edge = Rules::dig_rule(&pair, Rule::edge_point).is_some();
          object = Some(Self::fraction_edge_from(pair));
        }
        Rule::edge_point => { edge = Some(Self::edge_from(pair)); }
        Rule::rel_movement => {
          let movement = Self::displacement_from(pair, unit);
          directions.push(movement);
        }
        _ => {}
      }
    };

    if let Some(movement) = directions.first() {
      if let Some(object) = object.as_mut() {
        let is_id = object.id != "last" && !object.id.contains(char::is_whitespace) && ShapeName::some(&object.id).is_none();
        if !has_edge && !is_id {
          object.edge = movement.edge.clone()
        }
      }
      if object.is_none() {
        object = Some(ObjectEdge::new("#last", movement.edge.clone()))
      }
      if edge.is_none() {
        edge = Some(movement.edge.flip())
      }
    }

    (edge.unwrap_or_default(), directions, object.unwrap())
  }

  pub(crate) fn endings_from(pair: Pair<Rule>) -> Endings {
    let mut start = Ending::None;
    let mut end = Ending::None;

    pair.into_inner().for_each(|pair| match pair.as_rule() {
      Rule::left_end => start = Ending::from(pair.as_str()),
      Rule::right_end => end = Ending::from(pair.as_str()),
      _ => panic!(" {:?}", pair.as_rule())
    });

    Endings { start, end }
  }

  // Close to Pikchr, but in whole pixels because others make the edges blurry
  pub(crate) fn thickness_from(pair: Pair<Rule>, unit: &Unit) -> Thickness {
    if pair.clone().into_inner().next().is_some() {
      let thickness = Self::length_from_(pair, unit, THICKNESS).pixels();
      return if thickness > 0. { thickness.round().max(1.) } else { 0. };
    }
    match pair.as_str() {
      "invisible" | "invis" | "nostroke" => 0.0,
      "thin" => 1.0,
      "normal" => THICKNESS,
      "thick" => 3.0,
      "thicker" => 4.0,
      "thickest" => 6.0,
      _ => panic!("unknown thickness {:?}", pair.as_str()),
    }
  }

  pub(crate) fn effect_for(pair: &Pair<Rule>) -> Effect {
    Rules::find_rule(pair, Rule::effect)
      .map(Self::effect_from)
      .unwrap_or(Effect::Solid)
  }

  pub(crate) fn effect_from(pair: Pair<Rule>) -> Effect {
    match pair.as_str() {
      "dashed" => Effect::Dashed,
      "dotted" => Effect::Dotted,
      "solid" => Effect::Solid,
      _ => panic!("Unknown effect {:?}", pair.as_str()),
    }
  }
}
