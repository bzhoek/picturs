//! Expected coordinates are in pixels and follow from the cursor starting at (0.5, 0.5)
//! and a default shape of 108 x 72.

use skia_safe::textlayout::TextAlign;
use skia_safe::{Point, Rect};

use super::{find_closed, find_points};
use crate::diagram::create_diagram;
use crate::diagram::parser::TEXT_PADDING;
use crate::skia::Canvas;
use crate::diagram::types::{Caption, Edge, Node, Shape};

const BOXED: [&str; 3] = ["box", "cylinder", "ellipse"];
const CLOSED: [&str; 6] = ["box", "circle", "cylinder", "ellipse", "file", "oval"];

fn ltrb(left: f32, top: f32, right: f32, bottom: f32) -> Rect {
  Rect::new(left, top, right, bottom)
}

fn rect_of(string: &str, name: &str) -> Rect {
  *find_closed(&create_diagram(string).nodes, name).unwrap_or_else(|| panic!("no {name} in {string}"))
}

fn points_of(string: &str) -> Vec<(f32, f32)> {
  find_points(&create_diagram(string).nodes)[0].iter().map(|point| (point.x, point.y)).collect()
}

#[test]
fn default_size() {
  for shape in BOXED {
    assert_eq!(ltrb(0.5, -35.5, 108.5, 36.5), rect_of(&format!("{shape}.a"), "a"), "{shape}");
  }
  assert_eq!(ltrb(0.5, -35.5, 144.5, 36.5), rect_of("oval.a", "a"));
  assert_eq!(ltrb(0.5, -35.5, 72.5, 36.5), rect_of("circle.a", "a"));
  assert_eq!(ltrb(0.5, -53.5, 72.5, 54.5), rect_of("file.a", "a"));
}

#[test]
fn explicit_size() {
  for shape in ["box", "cylinder", "ellipse", "file", "oval"] {
    assert_eq!(ltrb(0.5, -29.5, 100.5, 30.5), rect_of(&format!("{shape}.a wd 100 ht 60"), "a"), "{shape}");
  }
  assert_eq!(ltrb(0.5, -29.5, 60.5, 30.5), rect_of("circle.a wd 100 ht 60", "a"), "height is the diameter");
}

#[test]
fn next_shape_continues_at_edge() {
  for (direction, first, second) in [
    ("right", ltrb(0.5, -35.5, 108.5, 36.5), ltrb(108.5, -35.5, 216.5, 36.5)),
    ("down", ltrb(-53.5, 0.5, 54.5, 72.5), ltrb(-53.5, 72.5, 54.5, 144.5)),
    ("left", ltrb(0.5, 0.5, 108.5, 72.5), ltrb(0.5, 72.5, 108.5, 144.5)),
    ("continue from down-left", ltrb(0.5, 0.5, 108.5, 72.5), ltrb(0.5, 72.5, 108.5, 144.5)),
    ("top", ltrb(0.5, 0.5, 108.5, 72.5), ltrb(108.5, 0.5, 216.5, 72.5)),
    ("continue from right-top", ltrb(0.5, 0.5, 108.5, 72.5), ltrb(108.5, 0.5, 216.5, 72.5)),
  ] {
    for shape in BOXED {
      let string = format!("{direction} {shape}.a {shape}.b");
      assert_eq!(first, rect_of(&string, "a"), "{string}");
      assert_eq!(second, rect_of(&string, "b"), "{string}");
    }
  }
}

#[test]
fn location_from_edge() {
  for shape in CLOSED {
    for (location, edge, point) in [
      ("10 right from a.e", "w", (118.5, 0.5)),
      ("10 down from a.s", "n", (54.5, 46.5)),
      ("10 left from a.w", "e", (-9.5, 0.5)),
      ("10px up from a.n","s", (54.5, -45.5)),
      ("10 right last box","w", (118.5, 0.5)),
      ("10 right", "w", (118.5, 0.5)),
      (".c at last box", "c", (54.5, 0.5)),
    ] {
      let string = format!("box.a {shape}.b {location}");
      let actual = Edge::from(edge).edge_point(&rect_of(&string, "b"));
      assert_eq!(Point::from(point), actual, "{string}");
    }
  }
}

#[test]
fn location_from_corner() {
  let inset = 20. * (1. - std::f32::consts::FRAC_1_SQRT_2);
  for (shape, location, topleft) in [
    ("box.b", ".nw 10 right from a.ne", (118.5, -35.5)),
    ("box.b", ".nw 10 right 20 down from a.ne", (118.5, -15.5)),
    ("file.b", ".nw 10 right from a.ne", (118.5, -35.5)),
    ("file.b", ".ne at from a.ne", (47.5, -46.5)),
    ("cylinder.b rad 10", ".nw 10 right from a.ne", (118.5, -45.5)),
    ("box.b rad 20", ".nw 10 right from a.ne", (118.5 - inset, -35.5 - inset)),
    ("group.b rad 20", ".nw 10 right from a.ne { box }", (118.5 - inset, -35.5 - inset)),
  ] {
    let string = format!("box.a {shape} {location}");
    let rect = rect_of(&string, "b");
    assert!((Point::from(topleft) - Point::new(rect.left, rect.top)).length() < 0.01, "{string}: {rect:?}");
  }
}

#[test]
fn location_from_type_of_shape() {
  for shape in CLOSED.iter().chain(&["diamond", "text", "group"]) {
    let attributes = match *shape {
      "text" => "\"a\"",
      "group" => "{ box }",
      _ => "",
    };
    for (by_type, by_id) in [("10 right last {}", "10 right from a.e"), ("10 down from {}.s", "10 down from a.s")] {
      let string = |location: &str| format!("{shape}.a {attributes} move 50 right oval.b {}", location.replace("{}", shape));
      assert_eq!(rect_of(&string(by_id), "b"), rect_of(&string(by_type), "b"), "{}", string(by_type));
    }
  }
}

#[test]
fn location_from_nth_shape() {
  for (by_position, by_id) in [
    ("10 down first box", "10 down from a.s"),
    ("10 down 1st box", "10 down from a.s"),
    ("10 down from 2nd \t box", "10 down from c.s"),
    ("10 down 3rd box.se", "10 down from d.se"),
    ("10 right 1st circle", "10 right from b.e"),
    (".nw 10 right 20 down 1/4 2nd box.s", ".nw 10 right 20 down from 1/4 c.s"),
    ("10 down from last box", "10 down from d.s"),
    ("10 down 1st last box", "10 down from d.s"),
    ("10 down 2nd last box", "10 down from c.s"),
    ("10 down from 3rd \t last  box.se", "10 down from a.se"),
    (".n at first box.s", ".n at from a.s"),
    (".n at from first box.s", ".n at from a.s"),
  ] {
    let string = |location: &str| format!("box.a circle.b box.c group {{ box.d }} oval.e {location}");
    assert_eq!(rect_of(&string(by_id), "e"), rect_of(&string(by_position), "e"), "{by_position}");
  }
}

#[test]
fn connection_to_nth_shape() {
  let shapes = "box.a circle.b 1cm right box.c 1cm down";
  for (by_position, by_id) in [
    ("line from first box.s to 2nd box.n", "line from a.s to c.n"),
    ("line from 1st circle to 1/4 2nd box.n", "line from b to 1/4 c.n"),
    ("sline from first box.e end 1st circle.w", "sline from a.e end b.w"),
    ("arrow from 1st circle.s to 2nd box.ne", "arrow from b.s to c.ne"),
    ("arrow from last box.e to 2nd last box.e", "arrow from c.e to a.e"),
    ("line from 1/4 last box.n to last circle", "line from 1/4 c.n to b"),
    ("path from first box.s to last circle.s to last box.n", "path from a.s to b.s to c.n"),
  ] {
    assert_eq!(points_of(&format!("{shapes} {by_id}")), points_of(&format!("{shapes} {by_position}")), "{by_position}");
  }
}

#[test]
fn diameter_of_circle() {
  for (string, diameter) in [
    ("circle.a", 72.),
    ("circle.a wd 100", 100.),
    ("circle.a ht 100", 100.),
    ("circle.a ht 60 wd 100", 60.),
    ("circle.a wd 2u", 144.),
    ("circle wd 100 circle.a same", 100.),
    ("circle ht 60 circle.a wd 100 same", 100.),
    ("set circle wd 100 circle.a", 100.),
    ("set circle ht 60 circle.a", 60.),
    ("set circle wd 100 ht 60 circle.a", 60.),
    ("set circle ht 60 set circle wd 100 circle.a", 100.),
    ("set circle ht 60 set circle dashed circle.a", 60.),
    ("set circle ht 60 circle.a wd 100", 100.),
    ("circle.a rad 50", 100.),
    ("circle.a rad 50 ht 60", 60.),
    ("circle.a wd 60 rad 50", 60.),
    ("circle rad 50 circle.a same", 100.),
    ("circle ht 60 circle.a rad 50 same", 100.),
    ("circle.a \"a\" rad 50 fit", 100.),
    ("set circle rad 50 circle.a", 100.),
    ("set circle rad 50 wd 60 circle.a", 60.),
    ("set circle rad 50 set circle dashed circle.a", 100.),
    ("set circle rad 50 circle.a ht 60", 60.),
    ("circle wd 60 set circle rad 50 circle.a same", 60.),
    ("circle.a wd 200 \"aaa bbb ccc ddd\"", 200.),
  ] {
    let size = rect_of(string, "a").size();
    assert_eq!((diameter, diameter), (size.width, size.height), "{string}");
  }
}

#[test]
fn location_at_shape() {
  for (at, equal) in [
    ("at a", "at from a"),
    ("at a.s", "at from a.s"),
    (".nw at a.se", ".nw at from a.se"),
    (".n at 1/4 a.s", ".n at from 1/4 a.s"),
    ("at box", "at last box"),
    ("at circle.n", "at last circle.n"),
  ] {
    let string = |location: &str| format!("box.a circle.b oval.c {location}");
    assert_eq!(rect_of(&string(equal), "c"), rect_of(&string(at), "c"), "{at}");
  }
  assert_eq!(ltrb(0.5, 0.5, 108.5, 72.5), rect_of("box.a box.b at a.s", "b"));
}

#[test]
fn location_from_open_shape() {
  for shape in ["line", "arrow", "dot", "path", "arc"] {
    let attributes = match shape {
      "dot" => "at a.s",
      "path" => "from a.s 20 down",
      _ => "from a.s to b.s",
    };
    for (by_position, by_id) in [
      ("10 down last {}", "10 down from c.s"),
      ("10 right from first {}.ne", "10 right from c.ne"),
      (".nw at 1st {}.se", ".nw at from c.se"),
    ] {
      let string = |location: &str| format!("box.a circle.b 50 right {shape}.c {attributes} text \"x\" box.d {}", location.replace("{}", shape));
      assert_eq!(rect_of(&string(by_id), "d"), rect_of(&string(by_position), "d"), "{}", string(by_position));
    }
  }
}

#[test]
fn last_shape_of_any_type() {
  let shapes = "box.a circle.b 50 right";
  for (by_last, by_id) in [
    ("line from last.e to first box.e", "line from b.e to a.e"),
    ("line from last to a", "line from b to a"),
    ("path from a.s to 1/4 last.s", "path from a.s to 1/4 b.s"),
    ("move to last.s line", "move to b.s line"),
  ] {
    assert_eq!(points_of(&format!("{shapes} {by_id}")), points_of(&format!("{shapes} {by_last}")), "{by_last}");
  }
  for (by_last, by_id) in [
    ("10 down last", "10 down"),
    ("10 down from last", "10 down"),
    ("10 down last.sw", "10 down from b.sw"),
    (".nw at last.se", ".nw at from b.se"),
    (".n at 1/4 last.s", ".n at from 1/4 b.s"),
  ] {
    assert_eq!(rect_of(&format!("{shapes} oval.c {by_id}"), "c"), rect_of(&format!("{shapes} oval.c {by_last}"), "c"), "{by_last}");
  }
}

#[test]
fn ids_named_like_open_shapes() {
  for id in ["line", "arrow", "dot", "path"] {
    let string = |id: &str| format!("box.{id} line 50 right dot path 10 down arrow box.b 10 down from {id}.s");
    assert_eq!(rect_of(&string("a"), "b"), rect_of(&string(id), "b"), "{id}");
  }
}

#[test]
fn path_between_shapes() {
  let shapes = "box.a box.b 92 right";
  for (path, points) in [
    ("path 10 down to a.s", vec![(308.5, 0.5), (308.5, 10.5), (54.5, 36.5)]),
    ("path from a.s to b.s", vec![(54.5, 36.5), (254.5, 36.5)]),
    ("path to b.s from a.s", vec![(54.5, 36.5), (254.5, 36.5)]),
    ("path from a.s 10 down to b.s 10 down", vec![(54.5, 36.5), (54.5, 46.5), (254.5, 36.5), (254.5, 46.5)]),
    ("path from 1/4 a.s 10 down", vec![(27.5, 36.5), (27.5, 46.5)]),
    ("path from a.s to 1/4 b.s to b.s", vec![(54.5, 36.5), (227.5, 36.5), (254.5, 36.5)]),
    ("path to 1/4 last box.s end 3/4 a.s", vec![(308.5, 0.5), (227.5, 36.5), (81.5, 36.5)]),
    ("move to 1/4 a.s line 10 down", vec![(27.5, 36.5), (27.5, 46.5)]),
    ("path from a.s 10 down end b.s", vec![(54.5, 36.5), (54.5, 46.5), (254.5, 36.5)]),
    ("path from a.s end b.s 10 down", vec![(54.5, 36.5), (54.5, 46.5), (254.5, 36.5)]),
  ] {
    assert_eq!(points, points_of(&format!("{shapes} {path}")), "{path}");
  }
}

#[test]
fn first_and_last_are_still_ids() {
  for id in ["first", "last"] {
    let string = format!("box.a box.{id} 1cm right line from {id}\nbox");
    assert_eq!(points_of("box.a box.b 1cm right line from b\nbox"), points_of(&string), "{id}");
  }
}

#[test]
fn location_keeps_edge_of_last_shape() {
  for (location, equal) in [
    ("10 right last box.ne", "10 right from a.ne"),
    ("10 right from box.ne", "10 right from a.ne"),
    (".nw 10 right 20 down last box.s", ".nw 10 right 20 down from a.s"),
    ("10 down last 1/4 box.s", "10 down from 1/4 a.s"),
    ("10 right last box.c", "10 right from a.c"),
    ("10 right last box", "10 right from a.e"),
    ("10 down from box", "10 down from a.s"),
  ] {
    let string = format!("box.a circle.b {location}");
    assert_eq!(rect_of(&format!("box.a circle.b {equal}"), "b"), rect_of(&string, "b"), "{string}");
  }
}

#[test]
fn corners_are_on_outline() {
  let corner = 36. * std::f32::consts::FRAC_1_SQRT_2;
  let inset = 20. * (1. - std::f32::consts::FRAC_1_SQRT_2);
  for (shape, edge, point) in [
    ("box.a rad 20", "n", (54., -36.)),
    ("box.a rad 20", "ne", (108. - inset, -36. + inset)),
    ("box.a rad 20", "sw", (inset, 36. - inset)),
    ("box.a rad 100", "ne", (72. + corner, -corner)),
    ("box.a rad 20 invisible", "c", (54., 0.)),
    ("group.a rad 20 { box }", "ne", (108. - inset, -36. + inset)),
    ("cylinder.a rad 10", "n", (54., -36.)),
    ("cylinder.a rad 10", "e", (108., 0.)),
    ("cylinder.a rad 10", "ne", (108., -26.)),
    ("cylinder.a rad 10", "sw", (0., 26.)),
    ("cylinder.a rad 100", "ne", (108., 0.)),
    ("file.a", "n", (36., -54.)),
    ("file.a", "ne", (61., -43.)),
    ("file.a", "nw", (0., -54.)),
    ("file.a", "se", (72., 54.)),
    ("circle.a", "n", (36., -36.)),
    ("circle.a", "e", (72., 0.)),
    ("circle.a", "c", (36., 0.)),
    ("circle.a", "ne", (36. + corner, -corner)),
    ("circle.a", "sw", (36. - corner, corner)),
    ("circle.a", "45", (36. + corner, -corner)),
    ("ellipse.a", "se", (54. + corner * 1.5, corner)),
    ("oval.a", "n", (72., -36.)),
    ("oval.a", "e", (144., 0.)),
    ("oval.a", "c", (72., 0.)),
    ("oval.a", "ne", (108. + corner, -corner)),
    ("oval.a", "sw", (36. - corner, corner)),
    ("oval.a wd 72", "ne", (36. + corner, -corner)),
    ("box.a", "ne", (108., -36.)),
  ] {
    let string = format!("{shape} line from a.{edge} 10 down");
    let start = Point::from(points_of(&string)[0]);
    assert!((Point::from(point) + Point::new(0.5, 0.5) - start).length() < 0.01, "{string}: {start:?}");
  }

  // A quarter along the top of an oval is still on the straight part
  assert_eq!((36.5, -35.5), points_of("oval.a line from 1/4 a.n 10 up")[0]);

  let rect = rect_of("box.a circle.b .nw at from a.se", "b");
  let inset = 36. - corner;
  assert!((Point::new(108.5 - inset, 36.5 - inset) - Point::new(rect.left, rect.top)).length() < 0.01, "{rect:?}");
}

#[test]
fn location_of_group() {
  for (location, group) in [
    ("10 right from a.e", ltrb(118.5, -43.5, 242.5, 44.5)),
    ("10 down from a.s", ltrb(-7.5, 46.5, 116.5, 134.5)),
    (".nw 10 right from a.ne", ltrb(118.5, -35.5, 242.5, 52.5)),
    ("10 down", ltrb(-7.5, 46.5, 116.5, 134.5)),
  ] {
    let string = format!("box.a group.g pd 8 {location} {{ box.b }}");
    assert_eq!(group, rect_of(&string, "g"), "{string}");
    assert_eq!(group.with_inset((8., 8.)), rect_of(&string, "b"), "{string}");
  }
}

#[test]
fn offset_of_first_shape_is_ignored() {
  for shape in BOXED {
    assert_eq!(ltrb(-53.5, 0.5, 54.5, 72.5), rect_of(&format!("down {shape}.a 10 right"), "a"), "{shape}");
  }
}

#[test]
fn factor_of_default_size() {
  for (shape, size) in [
    ("box", (216., 216.)),
    ("cylinder", (216., 216.)),
    ("ellipse", (216., 216.)),
    ("file", (144., 324.)),
    ("oval", (288., 216.)),
  ] {
    let rect = rect_of(&format!("{shape}.a wd 2u ht 3u"), "a");
    assert_eq!(size, (rect.width(), rect.height()), "{shape}");
  }
}

#[test]
fn number_without_unit_before_keyword() {
  for (string, equal) in [
    ("box.a box.b 10 up from a.n", "box.a box.b 10px up from a.n"),
    ("box rad 4 invisible", "box rad 4px invisible"),
    ("box rad 4 invis", "box rad 4px invis"),
  ] {
    assert_eq!(create_diagram(equal).nodes, create_diagram(string).nodes, "{string}");
  }
}

#[test]
fn text_grows_height_from_center() {
  for shape in ["box", "ellipse", "oval"] {
    let rect = rect_of(&format!("{shape}.a wd 40\"aaa bbb ccc ddd\""), "a");
    assert_eq!((40., 80.), (rect.width(), rect.height()), "{shape}");
    assert_eq!(0.5, rect.center_y(), "{shape}");
  }
  let rect = rect_of("circle.a wd 40 \"aaa bbb ccc ddd\"", "a");
  assert_eq!((80., 80.), (rect.width(), rect.height()));
}

#[test]
fn line_breaks_grow_height() {
  for (text, height) in [
    (r#""a" "b" "c""#, 72.),
    (r#""a" "b" "c" "d" "e""#, 100.),
    (r#""a\nb\nc\nd\ne""#, 100.),
    (r#""a" "" "c" "" "e""#, 100.),
    (r#""a" "b" "aaa bbb ccc ddd" wd 40"#, 120.),
  ] {
    for shape in ["box", "ellipse", "oval"] {
      let string = format!("{shape}.a {text}");
      let rect = rect_of(&string, "a");
      assert_eq!((height, 0.5), (rect.height(), rect.center_y()), "{string}");
    }
  }
}

#[test]
fn cylinder_grows_around_curves() {
  for (text, height) in [
    (r#""a" "b""#, 72.),
    (r#""a" "b" "c""#, 87.),
    (r#""a" "b" "c" "d""#, 107.),
    (r#""aaa bbb ccc ddd" wd 40"#, 107.),
    (r#""a" "b" "c" rad 4"#, 72.),
    (r#""a" "b" "c" ht 200"#, 200.),
  ] {
    let string = format!("cylinder.a {text}");
    let rect = rect_of(&string, "a");
    assert_eq!((height, 0.5), (rect.height(), rect.center_y()), "{string}");
  }
}

#[test]
fn diamond_size() {
  for (string, size) in [
    ("diamond.a", (144., 108.)),
    ("diamond.a \"aaa\"", (144., 108.)),
    ("diamond.a \"a\" \"b\"", (144., 108.)),
    ("diamond.a \"a\" \"b\" \"c\"", (144., 120.)),
    ("diamond.a \"aaa bbb ccc ddd\" wd 80", (80., 160.)),
    ("diamond.a \"aaa\" fit", (78., 60.)),
    ("diamond.a \"aaa bbb ccc ddd\" wd 80 fit", (80., 180.)),
    ("diamond wd 100 ht 60 diamond.a same", (100., 60.)),
    ("diamond.a wd 2u ht 3u", (288., 324.)),
  ] {
    let rect = rect_of(string, "a");
    assert_eq!((size, 0.5), ((rect.width(), rect.height()), rect.center_y()), "{string}");
  }
}

#[test]
fn diamond_edges_are_on_outline() {
  for (edge, point) in [
    ("n", (72.5, -53.5)), ("e", (144.5, 0.5)), ("s", (72.5, 54.5)), ("w", (0.5, 0.5)), ("c", (72.5, 0.5)),
    ("ne", (108.5, -26.5)), ("se", (108.5, 27.5)), ("sw", (36.5, 27.5)), ("nw", (36.5, -26.5)),
    ("45", (108.5, -26.5)), ("3:", (144.5, 0.5)),
  ] {
    let string = format!("diamond.a line from a.{edge} 10 down");
    let start = Point::from(points_of(&string)[0]);
    assert!((Point::from(point) - start).length() < 0.01, "{string}: {start:?}");
  }

  for (location, topleft) in [
    ("10 right from a.ne", (118.5, -62.5)),
    (".nw at last diamond.se", (108.5, 27.5)),
    (".nw at from a.se", (108.5, 27.5)),
  ] {
    let string = format!("diamond.a box.b {location}");
    let rect = rect_of(&string, "b");
    assert_eq!(topleft, (rect.left, rect.top), "{string}");
  }

  let rect = rect_of("box.a diamond.b .nw at from a.se", "b");
  assert_eq!((72.5, 9.5), (rect.left, rect.top), "its outline touches the corner");
}

#[test]
fn text_size() {
  for (string, width, height) in [
    ("text.a \"a\"", 108., 28.),
    ("text.a \"aaa bbb ccc ddd\" wd 40", 40., 88.),
    ("set font \"Liberation Sans\" 32px text.a \"a\"", 108., 48.),
  ] {
    let rect = rect_of(string, "a");
    assert_eq!((0.5, 0.5), (rect.left, rect.center_y()), "{string}");
    assert_eq!((width, height), (rect.width(), rect.height()), "{string}");
  }
}

#[test]
fn fit_takes_size_of_text() {
  // "aaa" is 27 wide
  for (string, size) in [
    ("box.a \"aaa\" fit", (39., 30.)),
    ("box.a fit \"aaa\"", (39., 30.)),
    ("box.a \"aaa\" \"a\" fit", (39., 50.)),
    ("box.a \"aaa\" fit sp 8 pd 8", (39., 38.)),
    ("ellipse.a \"aaa\" fit", (56., 43.)),
    ("oval.a \"aaa\" fit", (39., 30.)),
    ("oval.a \"a\" fit", (30., 30.)),
    ("circle.a \"aaa\" fit", (50., 50.)),
    ("cylinder.a \"aaa\" fit", (39., 57.)),
    ("file.a \"aaa\" fit", (39., 74.)),
    ("box.a \"aaa bbb ccc ddd\" wd 40 fit", (40., 90.)),
    ("box.a \"aaa\" wd 100 fit", (100., 30.)),
    ("box.a \"aaa\" ht 100 fit", (39., 100.)),
    ("box.a fit", (108., 72.)),
    ("box \"aaa\" fit box.a same \"b\"", (39., 30.)),
    ("box wd 100 ht 60 box.a same \"aaa\" fit", (39., 30.)),
  ] {
    let nodes = create_diagram(string).nodes;
    let rect = find_closed(&nodes, "a").unwrap();
    assert_eq!(size, (rect.width(), rect.height()), "{string}");
  }
  assert_eq!(39.5 + 8., rect_of("box \"aaa\" fit sp 8 box.b", "b").left);
}

#[test]
fn fitted_text_does_not_wrap() {
  let canvas = Canvas::new((1, 1), None);
  let words = "AVATAR To. fi Wavy LT lorem ipsum dolor sit amet, consectetur adipiscing elit 日本語 ".repeat(8);
  for length in 1..60 {
    let title: String = words.chars().take(length * 10).collect();
    let string = format!("box.a \"{title}\" fit");
    let rect = rect_of(&string, "a");
    let paragraph = canvas.paragraph(&title, rect.width() - 2. * TEXT_PADDING, TextAlign::Center);
    assert_eq!(1, paragraph.line_number(), "{title}");
    assert_eq!(30., rect.height(), "{title}");
  }
}

#[test]
fn styled_text_does_not_wrap_when_fitted() {
  for (styles, line_height) in [
    ("bold", 20.), ("italic", 20.), ("bold italic", 20.), ("mono", 20.), ("mono bold", 20.),
    ("big", 25.), ("big big", 32.), ("small", 16.), ("small small", 13.), ("big big bold", 32.),
  ] {
    let mut canvas = Canvas::new((1, 1), None);
    let title = "AVATAR To. fi Wavy LT lorem ipsum dolor sit amet";
    let mut style = crate::fonts::Style::default();
    styles.split(' ').for_each(|name| style.add(name));

    let rect = rect_of(&format!("box.a \"{title}\" {styles} fit"), "a");
    let paragraph = canvas.with_style(&style, |canvas| canvas.paragraph(title, rect.width() - 2. * TEXT_PADDING, TextAlign::Center));
    assert_eq!(1, paragraph.line_number(), "{styles}");
    assert_eq!((line_height + 10., line_height), (rect.height(), paragraph.height().round()), "{styles}");
  }
}

#[test]
fn every_string_has_its_own_style() {
  assert_eq!(20. + 32. + 13. + 10., rect_of("box.a \"a\" bold \"b\" big big \"c\" small small fit", "a").height());
  assert_eq!(rect_of("box.a \"a\" \"b\" fit", "a"), rect_of("box.a \"a\\nb\" fit", "a"));
  assert_eq!(20., Canvas::new((1, 1), None).paragraph("", 100., TextAlign::Center).height());
}

#[test]
fn text_has_a_line_for_every_string() {
  let height = |string: &str| rect_of(string, "a").height();
  let one = height("text.a \"one\"");
  assert_eq!(one + 20., height("text.a \"one\" \"two\""));
  assert_eq!(one + 20., height("text.a \"one\\ntwo\" fit"));
  assert_eq!(one + 25. + 13., height("text.a \"one\" bold \"two\" big \"three\" small small fit"));
  assert_eq!(rect_of("text.a \"longest\" fit", "a").width(), rect_of("text.a \"a\" \"longest\" \"b\" fit", "a").width());
}

#[test]
fn ids_can_have_underscores() {
  for id in ["my_box", "a_", "a__1", "last_box", "first_box", "box_2"] {
    for string in [
      "box.ID box.other box.b at ID", "box.ID box.other box.b 1cm right from ID.e", "box.ID box.other box.b .w 1cm right from 1/4 ID.ne",
      "box.ID box.other dot.b at ID.s", "box.ID box.other line.b from ID.s to 1/4 other.n", "box.ID box.other path.b from ID.n 1cm up to other.n",
      "group.ID { box } box.other arrow.b from other to ID.s", "box.ID box.b 1cm down from ID",
    ] {
      let with_id = create_diagram(&string.replace("ID", id)).bounds;
      assert_eq!(create_diagram(&string.replace("ID", "a")).bounds, with_id, "{string} {id}");
    }
  }
}

#[test]
fn chop_ends_at_the_outline() {
  for shape in ["box", "circle", "cylinder", "diamond", "ellipse", "file", "oval", "box rad 10", "group { box }"] {
    let (name, rest) = shape.split_once(' ').unwrap_or((shape, ""));
    let shapes = format!("{name}.a {rest} {name}.b 2cm right from a.e {rest}");
    // Straight to the side, so the same as an explicit edge
    let edges = points_of(&format!("{shapes} line from a.e to b.w"));
    for (edge, chopped) in edges.iter().zip(points_of(&format!("{shapes} line from a to b chop"))) {
      assert!((edge.0 - chopped.0).hypot(edge.1 - chopped.1) < 0.02, "{shape} {edge:?} {chopped:?}");
    }

    for (x, y) in [(300., 100.), (-300., 250.), (40., -400.), (-200., -90.)] {
      let movement = |length: f32, positive, negative| format!("{}px {}", length.abs(), if length > 0. { positive } else { negative });
      let string = format!("{name}.a {rest} line from a {} {} chop", movement(x, "right", "left"), movement(y, "down", "up"));
      let center = rect_of(&string, "a").center();
      let (start, end) = (points_of(&string)[0], points_of(&string)[1]);
      let (dx, dy) = (start.0 - center.x, start.1 - center.y);
      assert!((dx * y - dy * x).abs() / x.hypot(y) < 0.1, "{string} bends");
      assert_eq!((center.x + x, center.y + y), end, "{string}");
      assert!(dx.hypot(dy) > 25., "{string}");
    }
  }
}

#[test]
fn chop_of_exact_shapes() {
  let start = |string: &str| points_of(string)[0];
  // The centers are at (54.5, 0.5) and (36.5, 0.5)
  assert_eq!((90.5, 36.5), start("box.a line from a 200px right 200px down chop"));
  assert_eq!((58.1, 29.3), start("circle.a line from a 300px right 400px down chop"));
  // Half of the diamond is 72 by 54 around (72.5, 0.5), and 1 / (1 / 72 + 1 / 54) is 30.86
  assert_eq!((103.36, 31.36), start("diamond.a line from a 200px right 200px down chop"));
}

#[test]
fn chop_leaves_other_ends_alone() {
  let boxes = "box.a box.b 2cm right 2cm down from a.se";
  for line in ["line from a.n to b.s", "arrow from a.e to b.1:", "sline from a.c 10px right", "line 3cm up", "path from a.n 1cm up to b.n"] {
    assert_eq!(points_of(&format!("{boxes} {line}")), points_of(&format!("{boxes} {line} chop")), "{line}");
  }
  for end in ["to b", "end b"] {
    let points = points_of(&format!("{boxes} path from a 3cm down {end} chop"));
    assert_eq!((54.5, 36.5), points[0], "{end}");
    assert!((rect_of(boxes, "b").left - points[2].0).abs() < 0.02, "{end}");
  }
}

#[test]
fn same_repeats_size() {
  for shape in ["box", "cylinder", "diamond", "ellipse", "file", "oval"] {
    let string = format!("{shape} wd 100 ht 60 {shape}.b same");
    assert_eq!(ltrb(100.5, -29.5, 200.5, 30.5), rect_of(&string, "b"), "{string}");
  }
  assert_eq!(ltrb(60.5, -29.5, 120.5, 30.5), rect_of("circle ht 60 circle.b same", "b"));
}

#[test]
fn space_shrinks_box_in_direction() {
  let string = "box.a sp 8 box.b";
  assert_eq!(ltrb(0.5, -35.5, 100.5, 36.5), rect_of(string, "a"));
  assert_eq!(108.5, rect_of(string, "b").left);

  let string = "down box.a sp 8 box.b";
  assert_eq!(ltrb(-53.5, 0.5, 54.5, 64.5), rect_of(string, "a"));
  assert_eq!(72.5, rect_of(string, "b").top);
}

#[test]
fn space_shrinks_every_shape() {
  for shape in ["cylinder", "diamond", "ellipse", "file", "oval", "circle"] {
    for (flow, along, across) in [("", 8., 0.), ("down", 0., 8.)] {
      // A circle stays round
      let (dx, dy) = if shape == "circle" { (8., 8.) } else { (along, across) };
      let plain = format!("{flow} {shape}.a {shape}.b");
      let (a, b) = (rect_of(&plain, "a"), rect_of(&plain, "b"));
      for string in [format!("{flow} {shape}.a sp 8 {shape}.b"), format!("{flow} set {shape} sp 8 {shape}.a {shape}.b")] {
        let spaced = rect_of(&string, "a");
        assert_eq!((a.width() - dx, a.height() - dy), (spaced.width(), spaced.height()), "{string}");
        let next = rect_of(&string, "b");
        assert_eq!(if flow.is_empty() { b.left } else { b.top }, if flow.is_empty() { next.left } else { next.top }, "{string}");
      }
    }
  }
}

#[test]
fn space_comes_after_content() {
  for shape in ["group.a {} { box }", "circle.a \"aaa\" fit {}", "oval.a \"aaa\" fit {}"] {
    let (plain, spaced) = (shape.replace("{} ", "").replace(" {}", ""), shape.replace("{}", "sp 8"));
    assert_eq!(rect_of(&plain, "a"), rect_of(&spaced, "a"), "{spaced}");
    assert_eq!(rect_of(&plain, "a").right + 8., rect_of(&format!("{spaced} box.b"), "b").left, "{spaced}");
  }
}

#[test]
fn edges_are_on_the_shape_with_space() {
  assert_eq!((64.5, 0.5), points_of("circle.a sp 8 line from a.e")[0]);
  assert_eq!((50.5, -35.5), points_of("ellipse.a sp 8 line from a.n")[0]);
  assert_eq!((100.5, 0.5), points_of("box.a sp 8 line from a.e")[0]);
  assert_eq!((50.5, -35.5), points_of("box.a sp 8 line from a.n")[0]);
  assert_eq!((54.5, 64.5), points_of("down box.a \"a\" sp 8 line from a.s").first().map(|(x, y)| (x + 54., *y)).unwrap());
  assert_eq!(110.5, rect_of("box.a sp 8 box.b 10 right from a.e", "b").left);
  assert_eq!(110.5, rect_of("box.a sp 8 box.b 10 right", "b").left);
}

#[test]
fn padding_expands_every_shape() {
  for shape in ["box", "cylinder", "diamond", "ellipse", "file", "oval", "circle"] {
    for flow in ["", "down"] {
      let plain = rect_of(&format!("{flow} {shape}.a"), "a");
      for string in [format!("{flow} {shape}.a pd 8 {shape}.b"), format!("{flow} set {shape} pd 8 {shape}.a {shape}.b")] {
        let (a, b) = (rect_of(&string, "a"), rect_of(&string, "b"));
        let wider = if shape == "circle" { 8. } else { 0. };
        assert_eq!((plain.width() + wider, plain.height() + 8.), (a.width(), a.height()), "{string}");
        assert_eq!(8., if flow.is_empty() { b.left - a.right } else { b.top - a.bottom }, "{string}");
      }
    }
  }
}

#[test]
fn padding_moves_next_box() {
  let string = "box.a pd 8 box.b";
  assert_eq!(ltrb(0.5, -39.5, 108.5, 40.5), rect_of(string, "a"));
  assert_eq!(ltrb(116.5, -35.5, 224.5, 36.5), rect_of(string, "b"));
}

#[test]
fn group_surrounds_children() {
  assert_eq!(ltrb(0.5, -35.5, 216.5, 36.5), rect_of("group.g { box box }", "g"));
  assert_eq!(ltrb(0.5, -71.5, 108.5, 72.5), rect_of("group.g { down box box }", "g"));

  let string = "group.g pd 8 { box.a } box.b";
  assert_eq!(ltrb(0.5, -43.5, 124.5, 44.5), rect_of(string, "g"));
  assert_eq!(ltrb(8.5, -35.5, 116.5, 36.5), rect_of(string, "a"));
  assert_eq!(ltrb(124.5, -35.5, 232.5, 36.5), rect_of(string, "b"));

  let string = "box.a group.g 10 right from a.e { box.b }";
  assert_eq!(ltrb(118.5, -35.5, 226.5, 36.5), rect_of(string, "g"));
  assert_eq!(rect_of(string, "g"), rect_of(string, "b"));
}

#[test]
fn open_shape_points() {
  for (string, points) in [
    ("line", vec![(0.5, 0.5), (72.5, 0.5)]),
    ("down arrow", vec![(0.5, 0.5), (0.5, 72.5)]),
    ("set line ln 10 line", vec![(0.5, 0.5), (10.5, 0.5)]),
    ("line ln 20", vec![(0.5, 0.5), (20.5, 0.5)]),
    ("box line 10 down", vec![(108.5, 0.5), (108.5, 10.5)]),
    ("box.a line from a.s 10 left", vec![(54.5, 36.5), (44.5, 36.5)]),
    ("box.a line from 1/4 a.s 10 down", vec![(27.5, 36.5), (27.5, 46.5)]),
    ("box.a box.b 20 right from a.e line from a.e end b.w", vec![(108.5, 0.5), (128.5, 0.5)]),
    ("box.a box.b 20 right from a.e sline from a.s end b.s", vec![(54.5, 36.5), (182.5, 36.5)]),
    ("box.a box.b 10 down 100 right from a.e arrow from a.e end b.n route", vec![(108.5, 0.5), (208.5, 0.5), (208.5, 10.5)]),
  ] {
    assert_eq!(points, points_of(string), "{string}");
  }
}

#[test]
fn route_goes_around_connected_shapes() {
  let boxes = "box.a box.b 100 right 36 up from a.e";
  for (connection, points) in [
    // Halfway between the boxes, and then over b
    ("a.e to b.n", vec![(108.5, 0.5), (158.5, 0.5), (158.5, -95.5), (262.5, -95.5), (262.5, -71.5)]),
    ("a.e 20 right to b.n", vec![(108.5, 0.5), (158.5, 0.5), (158.5, -95.5), (262.5, -95.5), (262.5, -71.5)]),
    // Not along the sides of the boxes
    ("a.n to b.n", vec![(54.5, -35.5), (54.5, -95.5), (262.5, -95.5), (262.5, -71.5)]),
    ("b.w 50 left to a.e", vec![(208.5, -35.5), (158.5, -35.5), (158.5, 0.5), (108.5, 0.5)]),
    ("a.e to a.n", vec![(108.5, 0.5), (132.5, 0.5), (132.5, -59.5), (54.5, -59.5), (54.5, -35.5)]),
  ] {
    let string = format!("{boxes} line route from {connection}");
    assert_eq!(points, points_of(&string), "{string}");
  }
}

#[test]
fn route_never_crosses_connected_shapes() {
  let edges = ["n", "e", "s", "w", "ne", "se", "sw", "nw", "1:", "4:", "10:"];
  for shape in ["box", "circle", "diamond", "oval", "file", "cylinder"] {
    for place in ["1in right", "1in left", "1in down", "1in up", "1in right 1in up", "2in left 2in down", "1in right 10 up", "10 right 1in down", "4in left 30 up"] {
      let shapes = format!("{shape}.a {shape}.b .c {place} {place} from a.c");
      let (a, b) = (rect_of(&shapes, "a"), rect_of(&shapes, "b"));
      if Rect::intersects(&a, b) {
        continue;
      }
      for (from, to) in edges.iter().flat_map(|from| edges.iter().map(move |to| (from, to))) {
        let string = format!("{shapes} line route from a.{from} to b.{to}");
        let points = points_of(&string);
        for line in points.windows(2) {
          assert!(line[0].0 == line[1].0 || line[0].1 == line[1].1, "{string} is slanted {points:?}");
          // The corners around a round shape are free, its inner half never is
          for rect in [a, b] {
            let inner = rect.with_inset((rect.width() / 3.9, rect.height() / 3.9));
            let crosses = line[0].0.min(line[1].0) < inner.right && line[0].0.max(line[1].0) > inner.left
              && line[0].1.min(line[1].1) < inner.bottom && line[0].1.max(line[1].1) > inner.top;
            assert!(!crosses, "{string} crosses {points:?}");
          }
        }
      }
    }
  }
}

#[test]
fn route_stays_when_it_has_to_cross() {
  for (string, points) in [
    ("box.a box.b 10 down 100 right from a.e line route from a.e to b", vec![(108.5, 0.5), (208.5, 0.5), (208.5, 46.5)]),
    ("group.g pd 50 { box.a } line route from a.e to g.n", vec![(158.5, 0.5), (104.5, 0.5), (104.5, -85.5)]),
  ] {
    assert_eq!(points, points_of(string), "{string}");
  }
}

#[test]
fn to_is_end_of_connection() {
  let boxes = "box.a box.b 10 down 100 right from a.e";
  for connection in ["line", "arrow", "sline"] {
    for attributes in ["from a.e {} b.w", "{} b.n", "from a.s 10 down {} b.s", "from a.e {} 1/4 b.n", "from a.e {} b.n route"] {
      let string = |keyword| format!("{boxes} {connection} {}", attributes.replace("{}", keyword));
      assert_eq!(points_of(&string("end")), points_of(&string("to")), "{}", string("to"));
    }
  }
  let string = |keyword| format!("{boxes} line from a.e {keyword} b.w line same");
  let rects = |string: &str| create_diagram(string).nodes.iter().map(|node| match node {
    Node::Closed(_, rect, ..) | Node::Open(_, rect, _) => *rect,
    _ => panic!("Expected shapes"),
  }).collect::<Vec<_>>();
  assert_eq!(rects(&string("end")), rects(&string("to")), "same does not repeat the end");
}

#[test]
fn arc_points() {
  for (string, start, end, center) in [
    ("arc", (0.5, 0.5), (36.5, -35.5), (0.5, -35.5)),
    ("arc cw", (0.5, 0.5), (36.5, 36.5), (0.5, 36.5)),
    ("down arc", (0.5, 0.5), (36.5, 36.5), (36.5, 0.5)),
    ("down arc cw", (0.5, 0.5), (-35.5, 36.5), (-35.5, 0.5)),
    ("arc rad 10 cw", (0.5, 0.5), (10.5, 10.5), (0.5, 10.5)),
    ("box.a arc from a.n rad 10", (54.5, -35.5), (64.5, -45.5), (54.5, -45.5)),
    ("arc 20 right cw", (0.5, 0.5), (20.5, 0.5), (10.5, 10.5)),
    ("arc 20 right 20 down", (0.5, 0.5), (20.5, 20.5), (20.5, 0.5)),
    ("arc 20 right rad 1", (0.5, 0.5), (20.5, 0.5), (10.5, 0.5)),
    ("box.a box.b 28 right from a.e arc from a.n end b.n cw", (54.5, -35.5), (190.5, -35.5), (122.5, 32.5)),
    ("box.a box.b 28 right from a.e arc from a.n to b.n cw", (54.5, -35.5), (190.5, -35.5), (122.5, 32.5)),
    ("box.a arc from a.n end a.n",(54.5, -35.5), (54.5, -35.5), (54.5, -35.5)),
    ("arc cw rad 10 arc same", (10.5, 10.5), (20.5, 20.5), (10.5, 20.5)),
    ("arc 10 right 10 down arc same", (10.5, 10.5), (20.5, 20.5), (20.5, 10.5)),
  ] {
    let diagram = create_diagram(string);
    let Some(Node::Open(_, _, Shape::Arc(arc, ..))) = diagram.nodes.last() else { panic!("Expected arc: {string}") };
    for (expected, actual) in [(start, arc.start), (end, arc.end), (center, arc.center)] {
      assert!((Point::from(expected) - actual).length() < 0.01, "{string}: {expected:?} {actual:?}");
    }
  }
}

#[test]
fn next_shape_starts_at_end_of_arc() {
  assert_eq!(ltrb(36.5, -71.5, 144.5, 0.5), rect_of("arc box.b", "b"));
  assert_eq!(ltrb(36.5, 0.5, 144.5, 72.5), rect_of("arc cw box.b", "b"));
  assert_eq!(ltrb(0.5, 36.5, 108.5, 108.5),rect_of("arc.a cw box.b .nw at last arc.sw", "b"));
}

#[test]
fn next_shape_continues_at_end_of_line() {
  let boxes = "box.a box.b 100px right 200px down from a.se";
  let (a, b) = (rect_of(boxes, "a"), rect_of(boxes, "b"));
  for shape in ["line", "arrow", "sline"] {
    for (string, end) in [
      (format!("{boxes} {shape} from a.e end b.w dot.c"), (b.left, b.center_y())),
      (format!("{boxes} {shape} from b.w end a.e dot.c"), (a.right, a.center_y())),
      (format!("{boxes} {shape} from a.s end b.n \"caption\" below dot.c"), (b.center_x(), b.top)),
      (format!("{boxes} down {shape} from a.s end b.n dot.c"), (b.center_x(), b.top)),
      (format!("{boxes} {shape} from a.s 30px left dot.c"), (a.center_x() - 30., a.bottom)),
      (format!("{boxes} {shape} from a.s 30px down dot.c"), (a.center_x(), a.bottom + 30.)),
    ] {
      let Some(Node::Open(_, _, Shape::Dot(point, ..))) = create_diagram(&string).nodes.pop() else { panic!("Expected dot") };
      assert_eq!(Point::from(end), point, "{string}");
    }
  }
}

#[test]
fn distance_counts_from_end_of_line() {
  let left = |string: &str| {
    let rect = rect_of(string, "c");
    (rect.left, rect.center_y())
  };
  let boxes = "box.a box.b 100px right 200px down from a.se";
  let (a, b) = (rect_of(boxes, "a"), rect_of(boxes, "b"));
  for shape in ["line", "arrow", "sline", "arc"] {
    let lines = format!("{boxes} {shape}.l from a.e to b.n");
    assert_eq!((b.center_x() + 30., b.top), left(&format!("{lines} box.c 30px right")), "{shape}");
    assert_eq!((b.center_x() + 30., b.top + 20.), left(&format!("{lines} box.c .w 30px right 20px down")), "{shape}");

    let below = rect_of(&format!("{lines} box.c 30px down"), "c");
    assert_eq!((b.center_x(), b.top + 30.), (below.center_x(), below.top), "{shape}");

    let backwards = format!("{boxes} {shape} from b.n to a.e box.c 30px right");
    assert_eq!((a.right + 30., a.center_y()), left(&backwards), "{shape}");
  }
  for shape in ["line", "arrow"] {
    // The middle of the side of the rectangle around the line
    let side = (b.center_x() + 30., (a.center_y() + b.top) / 2.);
    for object in ["l.e", "last line.e", "last arrow.e"].iter().filter(|object| !object.starts_with("last") || object.contains(shape)) {
      assert_eq!(side, left(&format!("{boxes} {shape}.l from a.e to b.n box.c 30px right from {object}")), "{shape} {object}");
    }
  }
}

#[test]
fn next_shape_goes_beside_a_path() {
  for path in ["path 10px right 20px down", "path 10px right 20px down close"] {
    let rect = rect_of(&format!("{path} box.a"), "a");
    assert_eq!((10.5, 10.5), (rect.left, rect.center_y()), "{path}");
  }
}

#[test]
fn movements_of_a_line_add_up() {
  for shape in ["line", "arrow", "sline"] {
    for (attributes, points) in [
      ("10 right 20 down", vec![(0.5, 0.5), (10.5, 20.5)]),
      ("10 right 20 down 5 left", vec![(0.5, 0.5), (5.5, 20.5)]),
      ("10 right", vec![(0.5, 0.5), (10.5, 0.5)]),
      ("10 right 20 down \"a\" color red", vec![(0.5, 0.5), (10.5, 20.5)]),
    ] {
      assert_eq!(points, points_of(&format!("{shape} {attributes}")), "{shape} {attributes}");
    }
    let string = format!("box.a {shape} from a.s 10 right 20 down");
    assert_eq!(vec![(54.5, 36.5), (64.5, 56.5)], points_of(&string), "{string}");

    let string = format!("box.a {shape} 10 right 20 down {shape} from a.s same");
    let expected = [(54.5, 36.5), (64.5, 56.5)].map(Point::from).to_vec();
    assert_eq!(&expected, find_points(&create_diagram(&string).nodes)[1], "{string}");
  }
  assert_eq!(ltrb(10.5, -15.5, 118.5, 56.5), rect_of("arrow 10 right 20 down box.a", "a"));
  assert_eq!(ltrb(-43.5, 20.5, 64.5, 92.5), rect_of("down line 10 right 20 down \"caption\" box.a", "a"));
  assert_eq!(vec![(54.5, 36.5), (64.5, 56.5), (54.5, -35.5)], points_of("box.a line from a.s 10 right 20 down to a.n"));
  assert_eq!(vec![(0.5, 0.5), (0.5, 20.5), (10.5, 20.5)], points_of("path 20 down 10 right"));
}

#[test]
fn captions_are_placed_together() {
  // Lines of text are 20 px apart, and the line goes from (0.5, 0.5) to the right
  let tops = |string: &str| {
    let diagram = create_diagram(string);
    let Node::Open(attrs, used, _) = &diagram.nodes[0] else { panic!("Expected Open") };
    let tops: Vec<_> = Caption::place_all(&attrs.captions, used).iter().map(|rect| rect.top).collect();
    tops
  };
  let (above, center, below) = (tops("line \"a\"")[0], tops("line \"a\" center")[0], tops("line \"a\" below")[0]);
  assert!(above < center && center < below);

  for (captions, expected) in [
    ("\"a\" \"b\"", vec![above, below]),
    ("\"a\" \"b\" \"c\"", vec![above, below, below + 20.]),
    ("\"a\" above \"b\" below", vec![above, below]),
    ("\"a\" below \"b\" above", vec![below, above]),
    ("\"a\" above \"b\"", vec![above, below]),
    ("\"a\" \"b\" above", vec![below, above]),
    ("\"a\" below \"b\"", vec![below, above]),
    ("\"a\" above \"b\" above \"c\" above", vec![above - 40., above - 20., above]),
    ("\"a\" center \"b\" center", vec![center - 10., center + 10.]),
    ("\"a\" left \"b\" left", vec![center - 10., center + 10.]),
  ] {
    for shape in ["line", "arrow", "sline", "path 1in right"] {
      let string = format!("{shape} {captions}");
      let actual = tops(&string);
      assert!(expected.iter().zip(&actual).all(|(expected, actual)| (expected - actual).abs() < 0.01), "{string}: {expected:?} {actual:?}");
      assert_eq!(expected.len(), actual.len());
    }
  }
}

#[test]
fn captions_are_at_the_middle_segment() {
  let placed = |string: &str| {
    let diagram = create_diagram(string);
    let Some(Node::Open(attrs, used, Shape::Path(points, ..) | Shape::Line(points, ..))) = diagram.nodes.last() else { panic!("Expected line") };
    let rects = Caption::place_along(&attrs.captions, used, points);
    for rect in &rects {
      assert!(diagram.bounds.left <= rect.left && diagram.bounds.right >= rect.right, "{string} is cut off");
      assert!(diagram.bounds.top <= rect.top && diagram.bounds.bottom >= rect.bottom, "{string} is cut off");
    }
    rects
  };

  // The middle of the vertical segment is (20.5, 100.5)
  let rects = placed("path 20 right 200 down 50 right \"a\" \"b\" \"c\"");
  assert!(rects[0].left > 20.5 && rects[1].right < 20.5 && rects[2].right < 20.5, "{rects:?}");
  assert!((rects[0].center_y() - 100.5).abs() < 1., "{rects:?}");
  assert!((rects[2].top - rects[1].top - 20.).abs() < 0.01, "{rects:?}");

  // The middle of the horizontal segment is (100.5, 20.5)
  let rects = placed("path 20 down 200 right 50 down \"a\" \"b\" \"c\" center");
  assert!(rects.iter().all(|rect| (rect.center_x() - 100.5).abs() < 1.), "{rects:?}");
  assert!(rects[0].bottom < 20.5 && rects[1].top > 20.5, "{rects:?}");
  assert!((rects[2].center_y() - 20.5).abs() < 1., "{rects:?}");

  // Exactly halfway is the corner, and then the first segment wins
  let rects = placed("path 100 right 100 down \"a\"");
  assert!((rects[0].center_x() - 50.5).abs() < 1. && rects[0].bottom < 0.5, "{rects:?}");

  // Movements in the same direction are not corners
  assert_eq!(placed("path 20 right 80 right \"a\""), placed("path 100 right \"a\""));
  for side in ["above", "below", "left", "right", "top", "bottom", "ljust"] {
    let diagram = create_diagram("path 20 right 200 down 50 right");
    let rects = placed(&format!("path 20 right 200 down 50 right \"a\" {side}"));
    let straight = format!("line 70 right 200 down \"a\" {side}");
    let with_caption = create_diagram(&straight);
    let Some(Node::Open(attrs, ..)) = with_caption.nodes.last() else { panic!("Expected line") };
    assert_eq!(Caption::place_all(&attrs.captions, &diagram.bounds), rects, "{side} is a side of the whole line");
  }
}

#[test]
fn path_and_dot() {
  let diagram = create_diagram("box.a path 10 right 20 down to a.s dot at a.n");
  let [_, Node::Open(_, _, Shape::Path(points, ..)),Node::Open(_, _, Shape::Dot(point, ..))] = &diagram.nodes[..] else {
    panic!("Expected path and dot")
  };
  assert_eq!([(108.5, 0.5), (118.5, 0.5), (118.5, 20.5), (54.5, 36.5)].map(Point::from).to_vec(), *points);
  assert_eq!(Point::new(54.5, -35.5), *point);
}

#[test]
fn same_repeats_radius_and_color_of_dot() {
  for (string, equal) in [
    ("dot color red rad 6 dot same", "dot color red rad 6 dot color red rad 6"),
    ("dot color red rad 6 dot same dot same", "dot color red rad 6 dot color red rad 6 dot color red rad 6"),
    ("dot color red rad 6 dot same color blue", "dot color red rad 6 dot color blue rad 6"),
    ("dot color red rad 6 dot same color black rad 8", "dot color red rad 6 dot color black rad 8"),
    ("dot color red \"a\" above dot same \"b\" below", "dot color red \"a\" above dot color red \"b\" below"),
    ("dot same", "dot"),
  ] {
    let dots = |string| create_diagram(string).nodes.into_iter().map(|node| match node {
      Node::Open(attrs, rect, shape) => (attrs.stroke, rect, shape),
      _ => panic!("Expected dots"),
    }).collect::<Vec<_>>();
    assert_eq!(dots(equal), dots(string), "{string}");
  }
}

#[test]
fn move_and_flow_leave_space() {
  assert_eq!(180.5, rect_of("box move box.b", "b").left);
  assert_eq!(118.5, rect_of("box flow 10 box.b", "b").left);
  assert_eq!(82.5,rect_of("down box flow 10 box.b", "b").top);
}
