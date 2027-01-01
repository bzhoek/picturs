mod layout;

use std::collections::HashMap;
use std::ops::Mul;

use pest::error::LineColLocation;
use pest::Parser;
use skia_safe::image::CachingHint;
use skia_safe::{AlphaType, Color, ColorType, Data, Image, ImageInfo, Point,Rect, Size, Vector};

use crate::diagram::attributes::ClosedAttributes;
use crate::diagram::conversion::Conversion;
use crate::diagram::create_diagram;
use crate::diagram::index::{Index, ShapeName};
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
  Diagram::closed_from(&rectangle, ShapeName::Box, Shape::Rectangle, &config.rectangle, &config, &mut index, &cursor);

  let line = Conversion::pair_for(Rule::line, r#"line from 1/8 pic1.w 1.5in left "Timer" ljust opaque ->"#);
  Diagram::line_from(&line, &config, &mut index, &cursor);

  let same = Conversion::pair_for(Rule::line, r#"line from 2/8 pic1.w same "Keyboard""#);
  Diagram::line_from(&same, &config, &mut index, &cursor);
}

#[test]
fn should_parse_font() {
  for (string, family, size) in [
    ("set font \"Liberation Mono\" 15pt", "Liberation Mono", 30.),
    ("set font \"Liberation Mono\"", "Liberation Mono", 16.),
    ("set font 8pt", "Liberation Sans", 16.),
    ("set font 16px", "Liberation Sans", 16.),
    ("set font 16", "Liberation Sans", 16.),
    ("set font 0.25in", "Liberation Sans", 36.),
    ("set unit in set font 0.25", "Liberation Sans", 36.),
  ] {
    let diagram = create_diagram(string);
    let Some(Node::Font(font)) = diagram.nodes.first() else { panic!("Expected font: {string}") };
    assert_eq!((family, size), (font.typeface().family_name().as_str(), font.size()), "{string}");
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
  for shape in ["box", "circle", "cylinder", "diamond", "ellipse", "file", "oval", "text"] {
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
    Node::Closed(ClosedAttributes { id, .. }, used, ..) if *id == Some(name) => Some(used),
    Node::Group(ClosedAttributes { id, .. }, used, _) if *id == Some(name) => Some(used),
    Node::Group(_, _, children) => find_closed(children, name),
    _ => None
  })
}

fn find_points<'a>(nodes: &'a [Node]) -> Vec<&'a Vec<Point>> {
  nodes.iter().flat_map(|node| match node {
    Node::Open(_, _, Shape::Line(points, ..) | Shape::Arrow(points, ..) | Shape::Sline(points, ..) | Shape::Path(points, ..)) => vec![points],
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
fn set_changes_the_defaults_of_one_shape() {
  let shapes = ["box", "circle", "cylinder", "diamond", "ellipse", "file", "oval"];
  let drawn = |string: &str| create_diagram(string).nodes.iter().map(|node| {
    let Node::Closed(attrs, used, ..) = node else { panic!("Expected Closed") };
    (*used, attrs.radius, attrs.padding, attrs.stroke, attrs.effect, attrs.fill, attrs.text, attrs.thickness)
  }).collect::<Vec<_>>();
  let all = shapes.join(" ");
  for shape in shapes {
    for attributes in ["wd 2cm ht 3cm", "rad 10", "pd 4", "sp 8", "color red dashed", "fill red", "text #123456", "thick", "invisible fill blue"] {
      if attributes.starts_with("rad") && ["diamond", "ellipse", "oval"].contains(&shape) {
        continue;
      }
      let written = all.replace(shape, &format!("{shape} {attributes}"));
      let configured = format!("set {shape} {attributes} {all}");
      assert_eq!(drawn(&written), drawn(&configured), "{configured}");
      assert_ne!(drawn(&all), drawn(&configured), "{configured}");
    }
  }
}

#[test]
fn set_changes_lines() {
  for (configured, written) in [
    ("set line color red thick dashed line", "line color red thick dashed"),
    ("set line color red arrow", "arrow color red"),
    ("set line color red sline", "sline color red"),
    ("set line thin arc", "arc thin"),
    ("set line dotted path 1cm right", "path 1cm right dotted"),
    ("set line ln 1cm arrow", "arrow ln 1cm"),
    ("set arrow color red line", "line"),
    ("set arrow color red ln 1cm arrow", "arrow color red ln 1cm"),
    ("set line color red set arrow thick arrow", "arrow color red thick"),
    ("set line color red dashed line color blue solid", "line color blue"),
    ("set line color red thick dot", "dot"),
    ("set box fill red text blue box fill green", "box fill green text blue"),
    ("set line thickness 3px line", "line thick"),
    ("set box thickness 1.5pt box", "box thick"),
    ("set unit mm set arrow thickness 1 arrow", "arrow thickest"),
  ] {
    assert_eq!(create_diagram(written).nodes, create_diagram(configured).nodes, "{configured}");
  }
}

#[test]
fn attributes_override_set() {
  let size_of = |string: &str| *find_closed(&create_diagram(string).nodes, "a").unwrap();
  assert_eq!(size_of("oval.a wd 3cm ht 1cm"), size_of("set oval wd 2cm ht 1cm oval.a wd 3cm"));
  assert_eq!(size_of("file.a wd 3cm"), size_of("set unit cm set file wd 3 file.a"));
}

#[test]
fn solid_overrides_configured_effect() {
  let diagram = create_diagram("set box dashed box solid");
  let Node::Closed(ClosedAttributes { effect, .. }, ..) = &diagram.nodes[0] else { panic!("Expected Closed") };
  assert_eq!(Effect::Solid, *effect);
}

#[test]
fn effect_of_open_shapes() {
  for shape in ["line", "arrow", "sline", "arc", "path 1cm right"] {
    for (string, expected) in [("", Effect::Solid), ("dashed", Effect::Dashed), ("dotted", Effect::Dotted), ("dashed solid", Effect::Solid)] {
      let string = format!("{shape} {string}");
      let diagram = create_diagram(&string);
      let [Node::Open(attrs, ..)] = &diagram.nodes[..] else { panic!("Expected one open shape: {string}") };
      assert_eq!(expected, attrs.effect, "{string}");
    }
  }
}

#[test]
fn last_repeated_attribute_wins() {
  for (repeated, last) in [
    ("line color red color blue", "line color blue"),
    ("line ln 10 ln 20", "line ln 20"),
    ("arrow <- <->", "arrow <->"),
    ("box color red color blue", "box color blue"),
  ] {
    assert_eq!(create_diagram(last).nodes, create_diagram(repeated).nodes, "{repeated}");
  }
}

#[test]
fn colors_of_text() {
  for (string, color, background) in [
    ("text \"a\"", 0xFF000000, 0x00000000),
    ("text \"a\" color red fill red", 0xFFE03131, 0xFFFFC9C9),
    ("text color #102030 \"a\" fill #405060 fit", 0xFF102030, 0xFF405060),
    ("text \"a\" color blue color #102030", 0xFF102030, 0x00000000),
  ] {
    let diagram = create_diagram(string);
    let [Node::Closed(ClosedAttributes { stroke, fill, .. }, ..)] = &diagram.nodes[..] else { panic!("Expected text: {string}") };
    assert_eq!([color, background].map(Color::new), [*stroke, *fill], "{string}");
  }

  let svg = svg_of("text \"a\" color #102030 fill #405060", "text-colors.svg");
  assert!(svg.contains("fill=\"#102030\"") && svg.contains("fill=\"#405060\""), "{svg}");
  assert!(!svg.contains("stroke="), "{svg}");
}

#[test]
fn hex_colors() {
  let diagram = create_diagram("box \"a\" color #102030 fill #405060 text #a0B0c0 # comment\nbox");
  let Node::Closed(ClosedAttributes { stroke, fill, text, .. }, ..) = &diagram.nodes[0] else { panic!("Expected Closed") };
  assert_eq!([0xFF102030, 0xFF405060, 0xFFA0B0C0].map(Color::new), [*stroke, *fill, *text]);
  assert_eq!(2, diagram.nodes.len());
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
fn errors_have_line_and_column() {
  for (string, position, message) in [
    ("box\nbix", (2, 1), "expected"),
    ("box\n  box color rad", (2, 13), "unknown color 'rad'"),
    ("box fill nope", (1, 10), "unknown color 'nope'"),
    ("box text nope", (1, 10), "unknown color 'nope'"),
    ("line color nope", (1, 12), "unknown color 'nope'"),
    ("set box color nope", (1, 15), "unknown color 'nope'"),
    ("set oval fill nope", (1, 15), "unknown color 'nope'"),
    ("diamond rad 4", (1, 9), "a diamond has no radius"),
    ("ellipse \"a\" radius 4pt", (1, 13), "an ellipse has no radius"),
    ("group { oval.a wd 10 rd 4 }", (1, 22), "an oval has no radius"),
    ("set box rad 4 set oval ht 20 rad 4", (1, 30), "an oval has no radius"),
    ("set diamond rad 4", (1, 13), "a diamond has no radius"),
    ("path 1cm right 1cm down fill red", (1, 25),"fill needs a path with close"),
    ("path 1cm right close", (1, 16), "close needs at least 3 points"),
    ("path 1cm right 1cm down close ->", (1, 31), "a path with close has no ends"),
    ("path 1cm right 1cm down close fill nope", (1, 36), "unknown color 'nope'"),
    ("set line color nope", (1, 16), "unknown color 'nope'"),
    ("group color nope { box }", (1, 13), "unknown color 'nope'"),
    ("box 1cm right from nope.e", (1, 20), "no earlier shape 'nope'"),
    ("box at last circle", (1, 8), "no earlier shape 'last circle'"),
    ("box at nope.s", (1, 8), "no earlier shape 'nope'"),
    ("box at last.s", (1, 8), "no earlier shape 'last'"),
    ("arrow from last", (1, 12), "no earlier shape 'last'"),
    ("line box 1cm right from line", (1, 25), "no earlier shape 'line'"),
    ("line box 1cm right 2nd line", (1, 20), "no earlier shape '2nd line'"),
    ("box line from box.e 1cm right", (1, 15), "no earlier shape 'box'"),
    ("box circle 1cm right from 2nd box.e", (1, 27), "no earlier shape '2nd box'"),
    ("box circle 1cm right first oval", (1, 22), "no earlier shape 'first oval'"),
    ("box line from 0th box", (1, 15), "no earlier shape '0th box'"),
    ("box line from last circle.e", (1, 15), "no earlier shape 'last circle'"),
    ("box dot at 2nd last box", (1, 12), "no earlier shape '2nd last box'"),
    ("box circle 1cm right last 2nd box", (1, 28), "expected"),
    ("box path from nope.e 1cm right", (1, 15), "no earlier shape 'nope'"),
    ("box path to 99999999999999999999th box", (1, 13), "no earlier shape '99999999999999999999th box'"),
    ("line from nope.e", (1, 11), "no earlier shape 'nope'"),
    ("arrow end nope.e", (1, 11), "no earlier shape 'nope'"),
    ("sline from nope.e", (1, 12), "no earlier shape 'nope'"),
    ("path to nope.e", (1, 9), "no earlier shape 'nope'"),
    ("move to nope.e", (1, 9), "no earlier shape 'nope'"),
    ("dot at nope.e", (1, 8), "no earlier shape 'nope'"),
    ("text \"a\" 1cm right from nope", (1, 25), "no earlier shape 'nope'"),
    ("line from later.e box.later", (1, 11), "no earlier shape 'later'"),
    ("group {\n group {\n line from nope.e } }", (3, 12), "no earlier shape 'nope'"),
    ("box.a line from 1/0 a.e", (1, 19), "cannot divide by zero"),
    ("box.a path to 1/0 a.e", (1, 17), "cannot divide by zero"),
    ("box\ntext", (2, 1), "text needs a string"),
  ] {
    let mut diagram = Diagram::inset((100, 100), (0., 0.));
    let error = diagram.parse_string(string).expect_err(string);
    let (LineColLocation::Pos(start) | LineColLocation::Span(start, _)) = error.line_col;
    assert_eq!(position, start, "{string}");
    assert!(error.to_string().contains(message), "{string}: {error}");
    assert!(diagram.nodes.is_empty(), "{string}");
  }
}

#[test]
fn image_errors() {
  let mut diagram = create_diagram("canvas 9999999x9999999");
  assert!(diagram.shrink_to_file("unused.png", None).is_err());

  let mut diagram = create_diagram("box");
  let error = diagram.shrink_to_file("/nonexistent/a.png", None).unwrap_err();
  assert_eq!("cannot write /nonexistent/a.png", error.to_string());
}

fn svg_of(string: &str, name: &str) -> String {
  let path = std::env::temp_dir().join(format!("picturs-{}-{name}", std::process::id()));
  create_diagram(string).shrink_to_file(&path, Some(Color::WHITE)).unwrap();
  let svg = std::fs::read_to_string(&path).unwrap();
  std::fs::remove_file(&path).unwrap();
  svg
}

#[test]
fn svg_output() {
  let svg = svg_of("box \"Box\" color red fill lgray arrow circle dashed", "shapes.SVG");
  assert!(svg.starts_with("<?xml"), "{svg}");
  assert!(svg.trim_end().ends_with("</svg>"), "{svg}");
  assert!(svg.contains("stroke=\"#E03131\""), "{svg}");
  assert!(svg.contains("width=\"108\" height=\"72\""), "{svg}");
  assert!(!svg.contains("<text"), "text must be outlines: {svg}");
  assert!(!svg.contains("d=\"\""), "empty path: {svg}");
}

/// The number of pixels that are not the background or the most used color
fn blurry_pixels(string: &str, name: &str) -> usize {
  let path = std::env::temp_dir().join(format!("picturs-{}-{name}", std::process::id()));
  create_diagram(string).shrink_to_file(&path, Some(Color::WHITE)).unwrap();
  let image = Image::from_encoded(Data::new_copy(&std::fs::read(&path).unwrap())).unwrap();
  std::fs::remove_file(&path).unwrap();
  let info = ImageInfo::new(image.dimensions(), ColorType::RGBA8888, AlphaType::Premul, None);
  let mut bytes = vec![0; info.compute_min_byte_size()];
  assert!(image.read_pixels(&info, &mut bytes, info.min_row_bytes(), (0, 0), CachingHint::Disallow));
  let mut counts: HashMap<&[u8], usize> = HashMap::new();
  bytes.chunks(4).for_each(|pixel| *counts.entry(pixel).or_default() += 1);
  let mut counts: Vec<_> = counts.into_values().collect();
  counts.sort_by(|a, b| b.cmp(a));
  counts[2..].iter().sum()
}

#[test]
fn straight_edges_are_sharp() {
  let mut strings = vec!["grid box invisible".to_string()];
  for thickness in ["thin", "", "thick", "thicker", "thickest"] {
    for string in [
      "box", "box wd 1.23cm ht 4.56mm", "box 1.23cm right box 7.8mm down", "group color black pd 3.3 { box color black }",
      "box -- 1.23cm right from a.e", "line", "down line", "line 1.23cm right", "line 4.56mm down", "path 1.23cm right 4.56mm down",
      "box dashed", "box dotted", "line dashed", "line dotted", "down line dashed", "path 1.23cm right 4.56mm down dashed",
    ] {
      let string = string.replacen("box", &format!("box {thickness}"), 1)
        .replacen("line", &format!("line {thickness}"), 1)
        .replacen("path", &format!("path {thickness}"), 1)
        .replacen("group", &format!("group {thickness}"), 1);
      strings.push(if string.contains("a.e") { format!("box.a {string}") } else { string });
    }
  }
  let blurry: Vec<_> = strings.iter()
    .map(|string| (string, blurry_pixels(string, "sharp.png")))
    .filter(|(_, count)| *count > 4) // a dash can end inside a corner
    .collect();
  assert!(blurry.is_empty(), "{blurry:#?}");
}

#[test]
fn invisible_has_no_border() {
  for shape in ["box", "circle", "cylinder", "diamond", "ellipse", "file", "oval"] {
    let svg = svg_of(&format!("{shape} invisible fill lgray"), &format!("invisible-{shape}.svg"));
    assert!(svg.contains("fill=\"#E9ECEF\""), "{svg}");
    assert!(!svg.contains("stroke="), "{svg}");
  }

  for shape in ["line", "arrow", "sline", "path 1cm right"] {
    let svg = svg_of(&format!("{shape} invisible"), "invisible-line.svg");
    assert!(!svg.contains("stroke="), "{svg}");
  }
}

#[test]
fn svg_errors() {
  assert!(Canvas::try_new_svg((0, 10), None).is_err());

  let mut diagram = create_diagram("box");
  let error = diagram.shrink_to_file("/nonexistent/a.svg", None).unwrap_err();
  assert_eq!("cannot write /nonexistent/a.svg", error.to_string());
}

#[test]
fn block_comments() {
  for string in [
    "/* first */ box \"a\" color red line", "box \"a\" color red line /* last */", "/**/box/***/\"a\"/* * / */color/*x*/red line",
    "box \"a\" /* over\ntwo lines */ color red\nline", "box \"a\" color red # one /* two\nline", "box \"a\" color red // one */ two\nline",
  ] {
    assert_eq!(create_diagram("box \"a\" color red line").nodes, create_diagram(string).nodes, "{string}");
  }
  assert_eq!(create_diagram("set unit cm set font 9pt box wd 3").nodes, create_diagram("set /**/ unit cm set /**/ font 9pt box wd 3").nodes);
  assert_ne!(create_diagram("box \"a /* b */\"").nodes, create_diagram("box \"a\"").nodes);
  assert!(Diagram::inset((32, 32), (0, 0)).parse_string("box /* no end").is_err());
}

#[test]
fn comment_on_last_line() {
  assert_eq!(create_diagram("box").nodes, create_diagram("box # comment").nodes);
}

#[test]
fn offset_from_rect() {
  let rect = Rect::from_xywh(40., 40., 40., 40.);
  let movements = vec![
    Displacement::new(2., Unit::In, Edge::from("e")),
    Displacement::new(1., Unit::In, Edge::from("s")),
  ];
  let result = Index::offset_from_rect(&rect, &Edge::from("nw"), &movements);
  let expected = Rect { left: 328., top: 184., right: 368., bottom: 224. };
  assert_eq!(result, expected);
}


