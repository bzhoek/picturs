use std::ops::Mul;

use skia_safe::{Point, Rect, Vector};

use crate::diagram::attributes::Attributes;
use crate::diagram::conversion::Conversion;
use crate::diagram::create_diagram;
use crate::diagram::index::Index;
use crate::diagram::parser::{Diagram, Rule};
use crate::diagram::types::{Config, Displacement, Edge, Node, Shape, Unit};

// static TQBF: &str = "the quick brown fox jumps over the lazy dog";

#[test]
fn should_copy_same_attributes_from_line() {
  let mut index = Index::default();
  let config = Config::default();
  let cursor = Point::new(0., 0.);
  let rectangle = Conversion::pair_for(Rule::rectangle, r#"box.pic1 ht 2in wd 1in "Primary Interrupt Controller""#);
  Diagram::box_from(&rectangle, &config, &mut index, &cursor);

  let line = Conversion::pair_for(Rule::line, r#"line from 1/8 pic1.w 1.5in left "Timer" ljust opaque ->"#);
  Diagram::line_from(line, &config, &mut index, &cursor);

  let same = Conversion::pair_for(Rule::line, r#"line from 2/8 pic1.w same "Keyboard""#);
  Diagram::line_from(same, &config, &mut index, &cursor);
}

#[test]
fn should_parse_font() {
  let string = r#"set font "Liberation Mono" 15pt"#;
  let diagram = create_diagram(string);
  let node = diagram.nodes.first().unwrap();
  match node {
    Node::Font(font) => {
      assert_eq!("Liberation Mono",font.typeface().family_name());
      assert_eq!(15., font.size());
    }
    _ => panic!("Expected Font")
  }
}

#[test]
fn parse_multiple_directions() {
  let string =
    r#"
      box.left "Left"
      box "Right" .nw 1cm right 2cm down from left.ne
      "#;

  create_diagram(string);

  let _point = Point::new(32., 32.);
  let offset = Vector::new(-1., 0.);
  let result = offset.mul(3.);
  assert_eq!(result, Point::new(-3., 0.));
}

#[test]
fn line_starts_at_closed_shape_in_shifted_group() {
  for shape in ["box", "circle", "cylinder", "ellipse", "file", "oval", "text"] {
    let string = format!(r#"
      box "First"
      group {{
        down
        {shape}.target "Target"
        box "Last"
      }}
      line from target.s 1cm down
      "#);
    let diagram = create_diagram(&string);

    let Node::Group(_, _, children) = &diagram.nodes[1] else { panic!("Expected Group") };
    let used = children.iter().find_map(|node| match node {
      Node::Closed(_, Attributes::Closed { id: Some("target"), .. }, used, ..) => Some(used),
      _ => None
    }).unwrap();
    let Node::Open(_, _, Shape::Line(points, ..)) = &diagram.nodes[2] else { panic!("Expected Line") };

    assert_eq!(Edge::from("s").edge_point(used), points[0], "{shape}");
  }
}

#[test]
fn offset_from_rect() {
  let rect = Rect::from_xywh(40., 40., 40., 40.);
  let movements = vec![
    Displacement::new(2., Unit::Cm, Edge::from("e")),
    Displacement::new(1., Unit::Cm, Edge::from("s")),
  ];
  let result = Index::offset_from_rect(&rect, &Edge::from("nw"), &movements);
  let expected = Rect { left: 118.0, top: 79.0, right: 158.0, bottom: 119.0 };
  assert_eq!(result, expected);
}


