#[cfg(test)]
mod tests {
  use skia_safe::{Color, PaintStyle, Point, Rect};

  use crate::support::{assert_canvas, test_canvas};
  use picturs::diagram::types::{Config, Edge};
  use picturs::fonts::default_font;
  use picturs::skia::Effect::{Dashed, Solid};
  use skia_safe::textlayout::TextAlign;

  static TQBF: &str = "the quick brown fox jumps over the lazy dog";

  #[test]
  fn typeface() {
    let (height, _metrics) = default_font().metrics();
    assert!((height - 19.55).abs() < 0.01, "{height}");
  }

  #[test]
  fn measure_str() {
    let config = Config::default();
    let bounds = config.measure_string(TQBF);
    assert_eq!(Rect::new(0., -15.4, 330.7, 3.6), bounds);
  }

  #[test]
  fn measure_whitespace_str() {
    let config = Config::default();
    let bounds = config.measure_string(" TQBF ");
    assert_eq!(Rect::new(0., -15.4, 54.8, 3.6), bounds);
  }

  #[test]
  fn center_str() {
    let config = Config::default();
    let rect = Rect::from_xywh(40., 40., 10., 20.);
    let bounds = config.measure_string("Title");
    let edge = Edge::from("c");
    let offset = edge.topleft_offset(&bounds);
    let center = rect.center();
    let topleft = center + offset;

    assert_eq!(Point::from((28.95, 40.5)), topleft);
  }

  #[test]
  fn draw_paragraph() {
    let mut canvas = test_canvas((1024, 1024));

    assert!(canvas.paint.is_anti_alias());
    canvas.paint.set_style(PaintStyle::Stroke);
    // canvas.paint.set_stroke_width(0.);
    canvas.rectangle(&Rect::from_xywh(0.5, 0.5, 320., 240.), 0.);

    canvas.paint.set_style(PaintStyle::Fill);
    let (widths, height) = canvas.draw_paragraph(TQBF, (40, 40), 320.);
    assert_canvas!(canvas);

    assert_eq!(widths, vec!(304.0, 34.0));
    assert!((height - 39.1).abs() < 0.01, "{height}");
  }

  #[test]
  fn text_ignores_dashes() {
    let draw = |effect| {
      let mut canvas = test_canvas((200, 100));
      canvas.stroke_with(1., Color::BLACK, effect);
      canvas.fill_with(Color::BLACK);
      canvas.text("Caption", (10., 20.));
      canvas.draw_paragraph("Title", (10., 30.), 100.);
      let mut paragraph = canvas.paragraph("Box", 100., TextAlign::Left);
      canvas.paint_paragraph(&mut paragraph, (10., 60.));
      canvas.into_data().unwrap()
    };
    assert_eq!(draw(&Solid).as_bytes(), draw(&Dashed).as_bytes());
  }

  #[test]
  fn draw_demo() {
    let mut canvas = test_canvas((1024, 1024));

    canvas.stroke_with(2.0, Color::BLACK, &Solid);
    let rect = Rect::from_xywh(8.0, 8.0, 1008.0, 1008.0);
    canvas.paint.set_style(PaintStyle::Stroke);
    canvas.rectangle(&rect, 0.);

    canvas.scale(1.0, 1.0);
    canvas.move_to(36.0, 48.0);
    canvas.quad_to(660.0, 880.0, 1200.0, 360.0);
    canvas.translate(10.0, 10.0);
    canvas.stroke_with(4.0, Color::BLACK, &Solid);
    canvas.text("Hello, world", (32., 320.));
    canvas.stroke();
    canvas.save();

    let rect1 = Rect::from_xywh(16.0, 16.0, 400.0, 400.0);
    let rect2 = Rect::from_xywh(416.0, 16.0, 400.0, 400.0);
    canvas.paint.set_style(PaintStyle::Stroke);
    canvas.rectangle(&rect1, 0.);
    canvas.rectangle(&rect2, 0.);

    canvas.move_to(530.0, 90.0);
    canvas.line_to(610.0, 20.0);
    canvas.line_to(740.0, 130.0);
    canvas.line_to(560.0, 130.0);
    canvas.line_to(690.0, 20.0);
    canvas.line_to(770.0, 90.0);
    canvas.fill();
    assert_canvas!(canvas);
  }

  #[test]
  fn draw_quad() {
    let mut canvas = test_canvas((1024, 1024));

    canvas.move_to(40.0, 40.0);
    canvas.quad_to(440.0, 440.0, 840.0, 40.0);
    canvas.stroke();
    canvas.save();

    assert_canvas!(canvas);
  }

  #[test]
  fn draw_cubic() {
    let mut canvas = test_canvas((1024, 1024));

    canvas.move_to(36.0, 48.0);
    canvas.cubic_to(36.0, 400.0, 1000.0, 400.0, 1000.0, 48.0);
    canvas.stroke();
    canvas.save();

    assert_canvas!(canvas);
  }
}