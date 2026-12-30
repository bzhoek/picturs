use std::ops::Mul;

use pest::Parser;
use skia_safe::{Point, Rect, Size, Vector};

use crate::diagram::attributes::Attributes;
use crate::diagram::conversion::Conversion;
use crate::diagram::create_diagram;
use crate::diagram::index::Index;
use crate::diagram::parser::{Diagram, DiagramParser, Rule};
use crate::diagram::renderer::Renderer;
use crate::diagram::types::{Config, Displacement, Edge, Node, Shape, Unit};
use crate::skia::{Canvas, Effect};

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

    let points = find_points(&diagram.nodes);
    assert_eq!(edge_of(&diagram, "target", "s"), points[0][0], "{shape}");
  }
}

fn find_closed<'a>(nodes: &'a [Node], name: &str) -> Option<&'a Rect> {
  nodes.iter().find_map(|node| match node {
    Node::Closed(Attributes::Closed { id, .. }, used, ..) if *id == Some(name) => Some(used),
    Node::Group(Attributes::Closed { id, .. }, used, _) if *id == Some(name) => Some(used),
    Node::Group(_, _, children) => find_closed(children, name),
    _ => None
  })
}

fn find_points<'a>(nodes: &'a [Node]) -> Vec<&'a Vec<Point>> {
  nodes.iter().flat_map(|node| match node {
    Node::Open(_, _, Shape::Line(points, ..) | Shape::Arrow(points, ..) | Shape::Sline(points, ..)) => vec![points],
    Node::Group(_, _, children) => find_points(children),
    _ => vec![]
  }).collect()
}

fn edge_of(diagram: &Diagram, name: &str, edge: &str) -> Point {
  Edge::from(edge).edge_point(find_closed(&diagram.nodes, name).unwrap())
}

#[test]
fn arrow_connects_boxes_in_shifted_group() {
  let diagram = create_diagram(r#"
    box "First"
    group {
      down
      box.top "Top"
      arrow
      box.bottom "Bottom"
    }
    "#);

  let points = find_points(&diagram.nodes);
  assert_eq!(edge_of(&diagram, "top", "s"), points[0][0]);
  assert_eq!(edge_of(&diagram, "bottom", "n"), points[0][1]);
}

#[test]
fn line_starts_at_nested_group() {
  let diagram = create_diagram(r#"
    box "First"
    group {
      down
      box "Top"
      group.inner {
        down
        box "One"
        box "Two"
      }
    }
    line from inner.s 1cm down
    "#);

  let points = find_points(&diagram.nodes);
  assert_eq!(edge_of(&diagram, "inner", "s"), points[0][0]);
}

#[test]
fn line_in_group_stays_attached_to_shape_outside() {
  let diagram = create_diagram(r#"
    box.outside "Outside"
    move
    group {
      down
      box "Top"
      box.inside "Inside"
      line from outside.s end inside.w
    }
    "#);

  let points = find_points(&diagram.nodes);
  assert_eq!(edge_of(&diagram, "outside", "s"), points[0][0]);
  assert_eq!(edge_of(&diagram, "inside", "w"), points[0][1]);
}

#[test]
fn line_starts_at_dot_in_shifted_group() {
  let diagram = create_diagram(r#"
    box "First"
    group {
      down
      box.top "Top"
      dot.mark at top.s
      box "Bottom"
    }
    line from mark.c 1cm right
    "#);

  let points = find_points(&diagram.nodes);
  assert_eq!(edge_of(&diagram, "top", "s"), points[0][0]);
}

#[test]
fn long_attribute_names_equal_short_names() {
  for (long, short) in [
    ("width 1cm", "wd 1cm"),
    ("wid 1cm", "wd 1cm"),
    ("height 1cm", "ht 1cm"),
    ("radius 4", "rd 4"),
    ("rad 4", "rd 4"),
    ("padding 4", "pd 4"),
    ("space 4", "sp 4"),
    ("wd 10mm", "wd 1cm"),
    ("solid", ""),
  ] {
    let (long_box, short_box) = (format!("box {long}"), format!("box {short}"));
    assert_eq!(create_diagram(&long_box).nodes, create_diagram(&short_box).nodes, "{long}");

    let (long_set, short_set) = (format!("set box {long} box"), format!("set box {short} box"));
    assert_eq!(create_diagram(&long_set).nodes, create_diagram(&short_set).nodes, "set box {long}");
  }
}

#[test]
fn solid_overrides_configured_effect() {
  let diagram = create_diagram("set box dashed box solid");
  let Node::Closed(Attributes::Closed { effect, .. }, ..) = &diagram.nodes[0] else { panic!("Expected Closed") };
  assert_eq!(Effect::Solid, *effect);
}

#[test]
fn canvas_with_long_names() {
  let diagram = create_diagram("canvas width 100 height 50");
  assert_eq!(vec![Node::Canvas(Size::new(100., 50.))], diagram.nodes);
}

#[test]
fn move_to_object() {
  for (movement, edge, offset) in [
    ("to a.s", "s", (0., 0.)),
    ("to a.6:", "s", (0., 0.)),
    ("to a.90", "e", (0., 0.)),
    ("to a.s 10 down 20 right", "s", (20., 10.)),
  ] {
    let string = format!("box.a box move {movement} line 1cm right");
    let diagram = create_diagram(&string);
    assert_eq!(edge_of(&diagram, "a", edge) + Point::from(offset), find_points(&diagram.nodes)[0][0], "{movement}");
  }
}

#[test]
fn endings_without_displacement() {
  let diagram = create_diagram("box.a move box.b -> at last box");
  assert_eq!(find_closed(&diagram.nodes, "a"), find_closed(&diagram.nodes, "b"));
  diagram.nodes.iter().for_each(|node| assert!(matches!(node, Node::Closed(..) | Node::Move(_))));

  Renderer::render_to_canvas(&mut Canvas::new((100, 100), None), &diagram.nodes);
}

#[test]
fn location_requires_object_after_at() {
  assert!(DiagramParser::parse(Rule::picture, "box at").is_err());
  assert!(DiagramParser::parse(Rule::picture, "box at last box").is_ok());
}

#[test]
fn comment_on_last_line() {
  assert_eq!(create_diagram("box").nodes, create_diagram("box # comment").nodes);
}

#[test]
fn offset_from_rect() {
  let rect = Rect::from_xywh(40., 40., 40., 40.);
  let movements = vec![
    Displacement::new(2., Unit::Cm, Edge::from("e")),
    Displacement::new(1., Unit::Cm, Edge::from("s")),
  ];
  let result = Index::offset_from_rect(&rect, &Edge::from("nw"), &movements);
  let expected = Rect { left: 115.59055, top: 77.79527, right: 155.59055, bottom: 117.79527 };
  assert_eq!(result, expected);
}


