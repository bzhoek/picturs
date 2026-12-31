use std::f32::consts::PI;
use std::ops::Sub;

use log::warn;
use skia_safe::textlayout::TextAlign;
use skia_safe::{Color, PaintStyle, Point, Rect};

use crate::diagram::attributes::{ClosedAttributes, OpenAttributes};
use crate::diagram::parser::TEXT_PADDING;
use crate::diagram::types::Node::{Closed, Group, Open};
use crate::diagram::types::{Caption, Ending, Endings, Length, Node, Paragraph, Radius, Shape, Unit};
use crate::skia::Canvas;
use crate::skia::Effect::{Dotted, Solid};

const ARROW_SIZE: f32 = 15.;

pub struct Renderer {}

impl Renderer {
  pub fn render_grid(canvas: &mut Canvas, inset: Point) {
    let step = Length::new(0.25, Unit::In).pixels();

    canvas.save();
    canvas.translate(-(step - inset.x) + 0.5, -(step - inset.y) + 0.5);
    canvas.stroke_with(1.0, Color::GRAY, &Dotted);

    let size = canvas.size();
    let (width, height) = (size.width + step as i32, size.height + step as i32);

    for x in (0..width).step_by(step as usize) {
      canvas.move_to(x as f32, 0.);
      canvas.line_to(x as f32, height as f32);
    }

    for y in (0..height).step_by(step as usize) {
      canvas.move_to(0., y as f32);
      canvas.line_to(width as f32, y as f32);
    }

    canvas.stroke();
    canvas.restore();
  }

  pub fn render_to_canvas(canvas: &mut Canvas, nodes: &[Node]) {
    for node in nodes.iter() {
      canvas.paint.set_stroke_width(1.0);

      match node {
        Group(ClosedAttributes { radius, title, thickness, effect, stroke, .. }, used, nodes) => {
          Self::render_to_canvas(canvas, nodes);

          if let Some(title) = title {
            canvas.fill_with(Color::BLACK);
            let inset = used.with_inset((TEXT_PADDING, TEXT_PADDING));
            let origin = (inset.left, inset.bottom - canvas.font.metrics().0);
            canvas.draw_paragraph(title, origin, inset.width());
          }

          if thickness > &0. {
            canvas.stroke_with(*thickness, *stroke, effect);
            canvas.rectangle(used, *radius);
          }
        }
        Open(OpenAttributes { thickness, stroke, .. }, used, shape) => {
          let used = Self::align_rect(used, *thickness);
          Self::render_shape(canvas, &used, &stroke.unwrap_or(Color::BLACK), shape, thickness);
        }
        Closed(ClosedAttributes { radius, thickness, effect, stroke, fill, text, location, endings, .. }, used, paragraph, shape) => {
          let used = Self::align_rect(used, *thickness);

          if fill.a() > 0 {
            canvas.fill_with(*fill);
            Self::draw_closed(canvas, &used, *radius, shape);
          }
          canvas.stroke_with(*thickness, *stroke, effect);
          if canvas.is_visible() {
            Self::draw_closed(canvas, &used, *radius, shape);
          }
          if let Shape::Text(paragraph, _) = shape {
            Self::render_text(canvas, &used, paragraph);
          }

          let connector = location.as_ref().filter(|(_, displacements, _)| !displacements.is_empty());
          if let (Some(_endings), Some((my, displacements, _))) = (endings, connector) {
            let mut points: Vec<Point> = vec![];
            let mut point = my.edge_point(&used);
            canvas.move_to(point.x, point.y);
            points.push(point);
            for movement in displacements.iter() {
              point = point.sub(movement.offset());
              points.push(point);
              canvas.line_to(point.x, point.y);
            }

            let start = points.first().unwrap();
            let end = points.get(1).unwrap();
            Self::draw_ending(&_endings.start, start, end, canvas);
            let start = points.get(points.len() - 2).unwrap();
            let end = points.last().unwrap();
            Self::draw_ending(&_endings.end, end, start, canvas);
            canvas.stroke();
          }

          match shape {
            Shape::Cylinder => {
              let rect = Rect::from_xywh(used.left, used.top + used.height() / 3., used.width(), used.height() * 0.666);
              Self::paint_paragraph(canvas, &rect, text, paragraph);
            }
            _ => Self::paint_paragraph(canvas, &used, text, paragraph)
          }
        }
        Node::Font(font) => canvas.font = font.clone(),
        Node::Move(_used) => {}
        Node::Canvas(_) => {}
        Node::Grid => {}
      }
    }
  }

  fn draw_closed(canvas: &mut Canvas, used: &Rect, radius: f32, shape: &Shape) {
    match shape {
      Shape::Rectangle => canvas.rectangle(used, radius),
      Shape::Circle => canvas.circle(&used.center(), used.width() / 2.),
      Shape::Ellipse => canvas.ellipse(used),
      Shape::File => canvas.file(used),
      Shape::Oval => canvas.oval(used),
      Shape::Cylinder => canvas.cylinder(used),
      _ => {}
    }
  }

  fn render_shape(canvas: &mut Canvas, used: &Rect, color: &Color, shape: &Shape, thickness: &f32) {
    canvas.stroke_with(*thickness, *color, &Solid);
    match shape {
      Shape::Arc(arc, caption, endings) => {
        if !arc.is_empty() {
          canvas.arc(&arc.circle(), arc.start_angle.to_degrees(), arc.sweep.to_degrees());
          // Aims the arrowhead at where the curve enters it, so that both line up
          let (after_start, before_end) = arc.points_near_ends(ARROW_SIZE);
          Self::draw_ending(&endings.start, &arc.start, &after_start, canvas);
          Self::draw_ending(&endings.end, &arc.end, &before_end, canvas);
        }
        Self::draw_caption_in(caption, used, canvas);
      }
      Shape::Path(points, caption) => {
        let mut iter = points.iter();
        let start = iter.next().unwrap();
        canvas.move_to(start.x, start.y);
        for point in iter {
          canvas.line_to(point.x, point.y);
        }
        canvas.stroke();

        Self::draw_caption_in(caption, used, canvas);
      }
      Shape::Sline(points, caption, endings) => {
        let mut iter = points.iter();
        let start = iter.next().unwrap();
        let start = Self::align_point(start, *thickness);

        if *thickness > 0. {
          canvas.move_to(start.x, start.y);
          for point in iter {
            let point = Self::align_point(point, *thickness);
            canvas.line_to(point.x, point.y);
          }
          canvas.stroke();
        }

        Self::render_endings(points, endings, canvas);
        Self::draw_caption_in(caption, used, canvas);
      }
      Shape::Dot(point, radius, caption) => {
        canvas.fill_with(*color);
        canvas.circle(point, *radius);
        let mut used = Rect::from_point_and_size(*point, (0., 0.));
        used.outset((*radius, *radius));
        Self::draw_caption_in(caption, &used, canvas);
      }
      Shape::Arrow(points, caption, endings) => {
        Self::render_line(canvas, used, points, caption, endings);
      }
      Shape::Line(points, caption, endings) =>
        Self::render_line(canvas, used, points, caption, endings),
      _ => warn!("Cannot render: {:?}", shape),
    }
  }

  fn render_text(canvas: &mut Canvas, used: &Rect, paragraph: &Paragraph) {
    canvas.paint.set_style(PaintStyle::Fill);
    if paragraph.widths.len() > 1 {
      Self::render_paragraph(canvas, used, &paragraph.text);
    } else {
      canvas.text(&paragraph.text, (used.left, used.top + canvas.font.metrics().0));
    }
  }

  fn render_line(canvas: &mut Canvas, used: &Rect, points: &[Point], caption: &Option<Caption>, endings: &Endings) {
    canvas.paint.set_style(PaintStyle::Stroke);
    let mut iter = points.iter();
    let start = Self::align_point(iter.next().unwrap(), 1.);
    canvas.move_to(start.x, start.y);

    for point in iter {
      let point = Self::align_point(point, 1.);
      canvas.line_to(point.x, point.y);
    }

    canvas.stroke();

    Self::render_endings(points, endings, canvas);
    Self::draw_caption_in(caption, used, canvas);
  }

  fn render_endings(points: &[Point], endings: &Endings, canvas: &mut Canvas) {
    let mut iter = points.iter().rev();
    let last = iter.next().unwrap();
    let prev = iter.next().unwrap();
    Self::draw_ending(&endings.end, last, prev, canvas);
    let mut iter = points.iter();
    let first = iter.next().unwrap();
    let next = iter.next().unwrap();
    Self::draw_ending(&endings.start, first, next, canvas);
  }

  fn draw_ending(ending: &Ending, last: &Point, before: &Point, canvas: &mut Canvas) {
    match ending {
      Ending::Dot => Self::draw_dot(canvas, last),
      Ending::Arrow => {
        let direction = last.sub(*before);
        Self::draw_arrow_head(canvas, last, direction);
      }
      _ => {}
    }
  }

  fn align_point(point: &Point, thickness: f32) -> Point {
    let mut aligned = Point::new(point.x.trunc(), point.y.trunc());
    if thickness.trunc() % 2. != 0. {
      aligned.offset((0.5, 0.5));
    }
    aligned
  }

  fn align_rect(rect: &Rect, thickness: f32) -> Rect {
    let aligned = Self::align_point(&(rect.left, rect.top).into(), thickness);
    Rect::from_point_and_size(aligned, (rect.width().round(), rect.height().round()))
  }

  pub fn dot_offset_of(point: &Point, radius: &Radius, caption: &Caption) -> Rect {
    let mut used = Rect::from_point_and_size(*point, (0., 0.));
    used.outset((radius * 2., radius * 2.));
    caption.place_in_rect(&used)
  }

  fn draw_caption_in(caption: &Option<Caption>, used: &Rect, canvas: &mut Canvas) {
    if let Some(caption) = caption {
      let rect = caption.place_in_rect(used);
      let mut topleft = Point::new(rect.left, rect.bottom);

      if caption.opaque {
        let mut rect = Self::align_rect(&rect, 1.);
        rect.outset(Caption::padding());
        let color = canvas.paint.color();
        canvas.paint.set_color(Color::LIGHT_GRAY);
        canvas.paint.set_style(PaintStyle::StrokeAndFill);
        canvas.rectangle(&rect, 0.);
        canvas.paint.set_color(color);
      }

      topleft.offset((0., -caption.bounds.bottom));
      canvas.paint.set_style(PaintStyle::Fill);
      canvas.text(&caption.text, topleft);
    }
  }

  fn paint_paragraph(canvas: &mut Canvas, used: &Rect, text_color: &Color, paragraph: &Option<Paragraph>) {
    if let Some(paragraph) = paragraph {
      canvas.paint.set_color(*text_color);
      canvas.paint.set_style(PaintStyle::Fill);
      let mut paragraph = canvas.paragraph(&paragraph.text, used.width() - TEXT_PADDING * 2., TextAlign::Center);

      let mut top_left = Point::from((used.left, used.top));
      top_left.offset((TEXT_PADDING, (used.height() - paragraph.height()) / 2.));
      let top_left = Self::align_point(&top_left, 1.);
      canvas.paint_paragraph(&mut paragraph, top_left);
    }
  }

  #[allow(dead_code)]
  fn draw_paragraph(canvas: &mut Canvas, used: &Rect, text_color: &Color, paragraph: &Option<Paragraph>) {
    if let Some(paragraph) = paragraph {
      canvas.paint.set_style(PaintStyle::Fill);
      canvas.paint.set_color(*text_color);
      let mut rect = *used;
      if paragraph.widths.len() == 1 {
        rect.top += (used.height() - paragraph.height) / 2. - canvas.get_font_descent();
        rect.left += (used.width() - paragraph.widths.first().unwrap()) / 2.;
      } else {
        rect = rect.with_inset((TEXT_PADDING, TEXT_PADDING));
      }
      let rect = Self::align_rect(&rect, 1.);
      canvas.draw_paragraph(&paragraph.text, (rect.left, rect.top), rect.width());
    }
  }

  fn draw_arrow_head(canvas: &mut Canvas, p2: &Point, direction: Point) {
    let angle = direction.y.atan2(direction.x);
    let arrow = 25. * PI / 180.;
    canvas.move_to(p2.x - ARROW_SIZE * (angle - arrow).cos(), p2.y - ARROW_SIZE * (angle - arrow).sin());
    canvas.line_to(p2.x, p2.y);
    canvas.line_to(p2.x - ARROW_SIZE * (angle + arrow).cos(), p2.y - ARROW_SIZE * (angle + arrow).sin());
    canvas.fill();
  }

  fn render_paragraph(canvas: &mut Canvas, rect: &Rect, title: &str) {
    let origin = (rect.left, rect.top);
    canvas.draw_paragraph(title, origin, rect.width());
  }

  fn draw_dot(canvas: &mut Canvas, point: &Point) {
    canvas.paint.set_style(PaintStyle::Fill);
    canvas.paint.set_color(Color::BLACK);
    canvas.circle(point, 4.);
  }
}

#[cfg(test)]
mod tests {
  use skia_safe::Rect;

  use crate::diagram::renderer::Renderer;

  #[test]
  fn align_rect() {
    let aligned = Renderer::align_rect(&Rect::from_xywh(0., 0., 1., 1.), 1.);
    assert_eq!(aligned, Rect::from_xywh(0.5, 0.5, 1., 1.));

    let aligned = Renderer::align_rect(&Rect::from_xywh(0.5, 0.5, 1., 1.), 1.);
    assert_eq!(aligned, Rect::from_xywh(0.5, 0.5, 1., 1.));
  }

  #[test]
  fn align_point() {
    let aligned = Renderer::align_point(&(0, 0).into(), 1.);
    assert_eq!(aligned, (0.5, 0.5).into());

    let aligned = Renderer::align_point(&(0.5, 0.5).into(), 1.);
    assert_eq!(aligned, (0.5, 0.5).into());

    let aligned = Renderer::align_point(&(0, 0).into(), 2.);
    assert_eq!(aligned, (0, 0).into());

    let aligned = Renderer::align_point(&(0.5, 0.5).into(), 2.);
    assert_eq!(aligned, (0, 0).into());

    let aligned = Renderer::align_point(&(0, 0).into(), 3.);
    assert_eq!(aligned, (0.5, 0.5).into());

    let aligned = Renderer::align_point(&(0.5, 0.5).into(), 3.);
    assert_eq!(aligned, (0.5, 0.5).into());

    let aligned = Renderer::align_point(&(0, 0).into(), 4.);
    assert_eq!(aligned, (0, 0).into());
  }
}
