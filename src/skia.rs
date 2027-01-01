use std::fs;

use anyhow::{ensure, Context};
use log::warn;
use skia_safe::{Color, Data, EncodedImageFormat, Font, ISize, Paint, PaintStyle, PathBuilder, PathEffect, Point, Rect, scalar, Size, Surface, surfaces, svg};
use skia_safe::svg::canvas::Flags;
use skia_safe::textlayout::{FontCollection, Paragraph, ParagraphBuilder, ParagraphStyle, StrutStyle, TextAlign, TextStyle};

use crate::diagram::types::DASH;
use crate::fonts;

pub static A5: (i32, i32) = (798, 562);

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum Effect {
  Dashed,
  Dotted,
  #[default]
  Solid,
}

pub(crate) fn file_fold(size: Size, fold: f32) -> f32 {
  let half = size.width.min(size.height) / 2.;
  fold.min(half).max(half / 4.).round()
}

enum Target {
  Png(Surface),
  Svg(svg::Canvas),
}

impl Target {
  fn canvas(&mut self) -> &skia_safe::Canvas {
    match self {
      Target::Png(surface) => surface.canvas(),
      Target::Svg(canvas) => canvas,
    }
  }
}

pub struct Canvas {
  target: Target,
  size: ISize,
  path: PathBuilder,
  pub paint: Paint,
  pub font: Font,
  font_collection: FontCollection,
  has_emoji: bool,
}

impl Canvas {
  /// Panics when the size is empty or too large, see [`Canvas::try_new`]
  pub fn new(size: impl Into<ISize>, background: Option<Color>) -> Canvas {
    Self::try_new(size, background).unwrap()
  }

  pub fn try_new(size: impl Into<ISize>, background: Option<Color>) -> anyhow::Result<Canvas> {
    let size = size.into();
    let surface = surfaces::raster_n32_premul(size)
      .with_context(|| format!("cannot create an image of {} x {} pixels", size.width, size.height))?;
    Ok(Self::with_target(Target::Png(surface), size, background))
  }

  pub fn try_new_svg(size: impl Into<ISize>, background: Option<Color>) -> anyhow::Result<Canvas> {
    let size = size.into();
    ensure!(!size.is_empty(), "cannot create an image of {} x {} pixels", size.width, size.height);
    // Text elements only look right on computers that have the bundled fonts installed
    let canvas = svg::Canvas::new(Rect::from_isize(size), Flags::CONVERT_TEXT_TO_PATHS);
    Ok(Self::with_target(Target::Svg(canvas), size, background))
  }

  fn with_target(mut target: Target, size: ISize, background: Option<Color>) -> Canvas {
    let path = PathBuilder::new();
    let mut paint = Paint::default();
    paint.set_color(Color::BLACK);
    paint.set_anti_alias(true);
    paint.set_stroke_width(1.0);
    if let Some(color) = background {
      target.canvas().clear(color);
    }

    Canvas {
      target,
      size,
      path,
      paint,
      font: fonts::default_font(),
      font_collection: fonts::collection(),
      has_emoji: false,
    }
  }

  pub fn size(&self) -> ISize {
    self.size
  }

  pub fn clear(&mut self, color: Color) {
    self.target.canvas().clear(color);
  }

  pub fn restore(&mut self) {
    self.canvas().restore();
  }

  pub fn save(&mut self) {
    self.canvas().save();
  }

  pub fn path_effect(&mut self) {
    self.paint.set_path_effect(PathEffect::discrete(10.0, 0.5, None));
  }

  pub fn translate(&mut self, dx: f32, dy: f32) {
    self.canvas().translate((dx, dy));
  }

  pub fn scale(&mut self, sx: f32, sy: f32) {
    self.canvas().scale((sx, sy));
  }

  pub fn move_to(&mut self, x: f32, y: f32) {
    self.begin_path();
    self.path.move_to((x, y));
  }

  pub fn line_to(&mut self, x: f32, y: f32) {
    self.path.line_to((x, y));
  }

  pub fn quad_to(&mut self, cpx: f32, cpy: f32, x: f32, y: f32) {
    self.path.quad_to((cpx, cpy), (x, y));
  }

  #[allow(dead_code)]
  pub fn cubic_to(&mut self, cp1x: f32, cp1y: f32, cp2x: f32, cp2y: f32, x: f32, y: f32) {
    self.path.cubic_to((cp1x, cp1y), (cp2x, cp2y), (x, y));
  }

  #[allow(dead_code)]
  pub fn close_path(&mut self) {
    self.path.close();
  }

  pub fn begin_path(&mut self) {
    self.draw_path();
  }

  pub fn stroke(&mut self) {
    self.paint.set_style(PaintStyle::Stroke);
    self.draw_path();
  }

  pub fn fill(&mut self) {
    self.paint.set_style(PaintStyle::Fill);
    self.draw_path();
  }

  /// Fills or strokes, depending on whether `fill_with` or `stroke_with` came last
  fn draw_path(&mut self) {
    let path = self.path.detach();
    // SVG gets an element for every path, also for empty ones
    if !path.is_empty() && self.is_visible() {
      self.target.canvas().draw_path(&path, &self.paint);
    }
  }

  /// Skia draws a line of width 0 as thin as possible, instead of not at all
  pub(crate) fn is_visible(&self) -> bool {
    self.paint.style() != PaintStyle::Stroke || self.paint.stroke_width() > 0.
  }

  pub fn stroke_with(&mut self, width: f32, color: Color, effect: &Effect) {
    self.paint.set_style(PaintStyle::Stroke);
    self.paint.set_stroke_width(width);
    self.paint.set_color(color);
    // Shapes with an odd width start in the middle of a pixel, but dashes have to end on a whole one
    self.set_effect(effect, if width % 2. == 1. { 0.5 } else { 0. });
  }

  /// `phase` is the length to skip from the first dash
  pub(crate) fn set_effect(&mut self, effect: &Effect, phase: f32) {
    let width = self.paint.stroke_width();
    let effect = match effect {
      Effect::Dashed => PathEffect::dash(&[DASH, DASH], phase),
      Effect::Dotted => PathEffect::dash(&[width.max(2.), DASH], phase),
      Effect::Solid => None
    };
    self.paint.set_path_effect(effect);
  }

  pub fn fill_with(&mut self, color: Color) {
    self.paint.set_style(PaintStyle::Fill);
    self.paint.set_color(color);
    self.paint.set_path_effect(None);
  }

  pub fn text(&mut self, text: &str, origin: impl Into<Point>) {
    let paint = self.text_paint();
    let mut origin = origin.into();
    for (font, string) in fonts::runs(text, &self.font) {
      self.has_emoji |= fonts::has_emoji(&font, &font.str_to_glyphs_vec(&string));
      self.target.canvas().draw_str(&string, origin, &font, &paint);
      origin.x += font.measure_str(&string, None).0;
    }
  }

  /// Dashes are for the outline of a shape, they make letters too thin
  fn text_paint(&self) -> Paint {
    let mut paint = self.paint.clone();
    paint.set_path_effect(None);
    paint
  }

  pub fn with_style<T>(&mut self, style: &fonts::Style, draw: impl FnOnce(&mut Self) -> T) -> T {
    let styled = style.apply(&self.font);
    let font = std::mem::replace(&mut self.font, styled);
    let result = draw(self);
    self.font = font;
    result
  }

  pub fn paragraph(&self, text: &str, width: f32, align: TextAlign) -> Paragraph {
    let mut textstyle = TextStyle::new();
    textstyle.set_font_size(self.font.size());
    textstyle.set_font_families(&[self.font.typeface().family_name()]);
    textstyle.set_font_style(self.font.typeface().font_style());
    textstyle.set_foreground_paint(&self.text_paint());

    // Without a forced strut, lines with characters from another font get a different height
    let mut strutstyle = StrutStyle::new();
    strutstyle.set_font_families(&[self.font.typeface().family_name()]);
    strutstyle.set_font_size(self.font.size());
    strutstyle.set_height(fonts::line_height(&self.font) / self.font.size());
    strutstyle.set_height_override(true);
    strutstyle.set_half_leading(true);
    strutstyle.set_strut_enabled(true);
    strutstyle.set_force_strut_height(true);

    let mut paragraph_style = ParagraphStyle::new();
    paragraph_style.set_text_align(align);
    paragraph_style.set_strut_style(strutstyle);

    let mut paragraph_builder = ParagraphBuilder::new(&paragraph_style, &self.font_collection);
    paragraph_builder.push_style(&textstyle);
    paragraph_builder.add_text(text);

    let mut paragraph = paragraph_builder.build();
    paragraph.layout(width);
    paragraph
  }

  pub fn paint_paragraph(&mut self, paragraph: &mut Paragraph, origin: impl Into<Point>) {
    paragraph.visit(|_, run| {
      if let Some(run) = run {
        self.has_emoji |= fonts::has_emoji(run.font(), run.glyphs());
      }
    });
    paragraph.paint(self.target.canvas(), origin);
  }

  pub fn draw_paragraph(&mut self, text: &str, origin: impl Into<Point>, width: f32) -> (Vec<scalar>, scalar) {
    let (font_height, _font_metrics) = self.font.metrics();
    let advance = font_height / 4.;
    let line_height = fonts::line_height(&self.font);

    let origin = origin.into();
    let (mut x, mut y) = (0.0, line_height);
    let mut widths: Vec<scalar> = vec![];

    for word in text.split_whitespace() {
      let word_width = fonts::measure(word, &self.font);
      if x + word_width > width {
        y += line_height;
        widths.push(x.ceil());
        x = 0.;
      }
      self.text(word, (origin.x + x, origin.y + y));
      x += word_width + advance;
    }
    widths.push(x.ceil());
    (widths, y)
  }

  pub fn rectangle(&mut self, rect: &Rect, radius: f32) {
    self.target.canvas().draw_round_rect(rect, radius, radius, &self.paint);
  }

  pub fn circle(&mut self, point: &Point, radius: f32) {
    self.target.canvas().draw_circle(*point, radius, &self.paint);
  }

  pub fn ellipse(&mut self, rect: &Rect) {
    self.target.canvas().draw_oval(rect, &self.paint);
  }

  /// Strokes a part of the circle in `rect`, with angles in degrees
  pub fn arc(&mut self, rect: &Rect, start: f32, sweep: f32) {
    self.begin_path();
    self.path.arc_to(rect, start, sweep, true);
    self.stroke();
  }

  pub fn file(&mut self, rect: &Rect, fold: f32) {
    let fold = file_fold(rect.size(), fold);
    self.move_to(rect.left, rect.top);
    self.line_to(rect.left, rect.bottom);
    self.line_to(rect.right, rect.bottom);
    self.line_to(rect.right, rect.top + fold);
    self.line_to(rect.right - fold, rect.top);
    self.path.close();
    self.path.move_to((rect.right - fold, rect.top));
    self.line_to(rect.right - fold, rect.top + fold);
    self.line_to(rect.right, rect.top + fold);
    self.draw_path();
  }

  /// The ellipse at the top is twice as high as `radius`
  pub fn cylinder(&mut self, rect: &Rect, radius: f32) {
    let height = radius.min(rect.height() / 2.);
    let top = Rect::from_xywh(rect.left, rect.top, rect.width(), height * 2.);
    let bottom = Rect::from_xywh(rect.left, rect.bottom - top.height(), rect.width(), top.height());

    self.begin_path();
    self.path.arc_to(top, 180., 359., true);
    // Runs in the same direction as the top, otherwise filling leaves a hole where they overlap
    self.path.move_to((top.right, top.top + height));
    self.path.line_to((rect.right, bottom.top + height));
    self.path.arc_to(bottom, 0., 180., false);
    self.path.line_to((rect.left, top.top + height));
    self.draw_path();
  }

  pub fn diamond(&mut self, rect: &Rect) {
    let center = rect.center();
    self.move_to(center.x, rect.top);
    self.line_to(rect.right, center.y);
    self.line_to(center.x, rect.bottom);
    self.line_to(rect.left, center.y);
    self.path.close();
    self.draw_path();
  }

  pub fn oval(&mut self, rect: &Rect) {
    let left = Rect::from_xywh(rect.left, rect.top, rect.height(), rect.height());
    let right = Rect::from_xywh(rect.right - rect.height(), rect.top, rect.height(), rect.height());
    self.begin_path();
    self.path.arc_to(left, -90., -180., true);
    self.path.line_to((right.left, right.bottom));
    self.path.arc_to(right, 90., -180., false);
    self.path.close();
    self.draw_path();
  }

  /// The encoded image, in the format this canvas was created for
  pub fn into_data(self) -> anyhow::Result<Data> {
    match self.target {
      Target::Png(mut surface) => {
        surface.image_snapshot()
          .encode(None, EncodedImageFormat::PNG, None)
          .context("cannot encode the image as PNG")
      }
      Target::Svg(canvas) => {
        if self.has_emoji {
          warn!("Emoji are missing from the image, SVG output does not support them");
        }
        Ok(canvas.end())
      }
    }
  }

  pub fn write<P: AsRef<std::path::Path>>(self, path: P) -> anyhow::Result<()> {
    let data = self.into_data()?;
    let path = path.as_ref();
    fs::write(path, data.as_bytes()).with_context(|| format!("cannot write {}", path.display()))
  }

  fn canvas(&mut self) -> &skia_safe::Canvas {
    self.target.canvas()
  }

  pub fn get_font_descent(&self) -> scalar {
    let (_font_height, font_metrics) = self.font.metrics();
    font_metrics.descent
  }
}

