use crate::diagram::conversion::Conversion;
use crate::diagram::parser::Rule;
use crate::diagram::types::{Edge, ObjectEdge};

mod hours {
  use crate::diagram::conversion::Conversion;
  use crate::diagram::parser::Rule;

  #[test]
  fn hours() {
    let degrees = subject("5:");
    assert_eq!(degrees, 150);
  }

  #[test]
  fn minutes() {
    let degrees = subject("5:30");
    assert_eq!(degrees, 165);
  }

  fn subject(string: &str) -> i32 {
    let pair = Conversion::pair_for(Rule::hours, string);
    Conversion::hours(pair.as_str())
  }
}

mod string {
  use super::*;

  #[test]
  fn newline() {
    let string = "\"ソフトウェア製品生産管理: \\nソフトウェア工学における\"";
    let string = subject(string);
    assert_eq!(string.as_str(), "ソフトウェア製品生産管理: \nソフトウェア工学における");
  }

  fn subject(string: &str) -> String {
    let pair = Conversion::pair_for(Rule::string, string);
    Conversion::string_from(pair)
  }
}

mod thickness {
  use super::*;

  #[test]
  fn whole_pixels() {
    for (string, expected) in [("invisible", 0.), ("thin", 1.), ("normal", 2.), ("thick", 3.), ("thicker", 4.), ("thickest", 6.),
      ("thickness 5px", 5.), ("thickness 1.5pt", 3.), ("thickness 0.02in", 3.), ("thickness 2u", 4.), ("thickness 4", 4.),
      ("thickness 0.1px", 1.), ("thickness 0", 0.)] {
      assert_eq!(expected, subject(string), "{string}");
    }
  }

  fn subject(string: &str) -> f32 {
    let pair = Conversion::pair_for(Rule::thickness, string);
    Conversion::thickness_from(pair, &Default::default())
  }
}

mod endings {
  use crate::diagram::types::{Ending, Endings};

  use super::*;

  #[test]
  fn mixed_endings() {
    let endings = subject("*->");
    assert_eq!(endings, Endings { start: Ending::Dot, end: Ending::Arrow });
  }

  fn subject(string: &str) -> Endings {
    let pair = Conversion::pair_for(Rule::endings, string);
    Conversion::endings_from(pair)
  }
}

mod colors {
  use skia_safe::Color;

  use crate::diagram::conversion::Conversion;
  use crate::diagram::parser::Rule;

  #[test]
  fn named_color() {
    let color = subject("color red");
    assert_eq!(color, Some(Color::from(0xFFE03131)));
  }

  #[test]
  fn fill() {
    for (string, color) in [
      ("fill red", 0xFFFFC9C9),
      ("fill gray", 0xFFE9ECEF),
      ("fill lgrey", 0xFFE9ECEF),
      ("fill dgray", 0xFF343A40),
      ("fill #645590", 0xFF645590),
    ] {
      let pair = Conversion::pair_for(Rule::fill, string);
      assert_eq!(Conversion::fill_from(pair), Some(Color::from(color)), "{string}");
    }
  }

  #[test]
  fn rgb_color() {
    let color = subject("color #645590");
    assert_eq!(color, Some(Color::from(0xFF645590)));
  }

  #[test]
  fn grey_is_gray() {
    for (grey, gray) in [("color grey", "color gray"), ("color dgrey", "color dgray"), ("color lgrey", "color lgray")] {
      assert!(subject(gray).is_some(), "{gray}");
      assert_eq!(subject(gray), subject(grey), "{grey}");
    }
  }

  fn subject(string: &str) -> Option<Color> {
    let pair = Conversion::pair_for(Rule::stroke, string);
    Conversion::color_from(pair)
  }
}

mod object_edge_degrees {
  use super::*;

  #[test]
  fn with_vertical_fraction() {
    let object = subject("a.e");
    assert_eq!(object, ObjectEdge::new("a", Edge::right()));

    let object = subject("a.90");
    assert_eq!(object, ObjectEdge::new("a", Edge::right()));

    let object = subject("a.s");
    assert_eq!(object, ObjectEdge::new("a", Edge::below()));

    let object = subject("a.180");
    assert_eq!(object, ObjectEdge::new("a", Edge::below()));

    let object = subject("a.w");
    assert_eq!(object, ObjectEdge::new("a", Edge::left()));
  }

  fn subject(string: &str) -> ObjectEdge {
    let pair = Conversion::pair_for(Rule::object_edge, string);
    Conversion::object_edge_from_degrees(pair)
  }
}

mod fractions {
  use super::*;

  #[test]
  fn with_horizontal_fraction() {
    let object = subject("from 1/4 a.s").unwrap();
    let mut edge = Edge::below();
    edge.x = -0.25;
    assert_eq!(object, ObjectEdge::new("a", edge));
  }

  #[test]
  fn with_vertical_fraction() {
    let object = subject("from 1/4 a.w").unwrap();
    let mut edge = Edge::left();
    edge.y = -0.25;
    assert_eq!(object, ObjectEdge::new("a", edge));
  }

  fn subject(string: &str) -> Option<ObjectEdge> {
    let pair = Conversion::pair_for(Rule::open_attributes, string);
    Conversion::fraction_edge_for(&pair, Rule::source)
  }
}