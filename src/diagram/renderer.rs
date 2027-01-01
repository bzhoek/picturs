use std::ops::Sub;

use log::warn;
use skia_safe::textlayout::TextAlign;
use skia_safe::{Color, PaintStyle, Point, Rect};

use crate::fonts;
use crate::diagram::attributes::{ClosedAttributes, OpenAttributes};
use crate::diagram::parser::TEXT_PADDING;
use crate::diagram::types::Node::{Closed, Group, Open};
use crate::diagram::types::{Caption, Config, Ending, Endings, Length, Node, Paragraph, Radius, Shape, StyledText, Thickness, Unit};
use crate::skia::{Canvas, Effect};
use crate::skia::Effect::{Dotted, Solid};

// Endings grow with the thickness of the line. An arrowhead is 5.33 by 4 times the thickness in Pikchr,
// but its base needs to be on a whole pixel to look sharp.
const ARROW_LENGTH: f32 = 6.;
const ARROW_WIDTH: f32 = 4.;
const DOT_RADIUS: f32 = 1.5;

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
        Group(ClosedAttributes { radius, title, thickness, effect, stroke, fill, text, .. }, used, nodes) => {
          if fill.a() > 0 {
            canvas.fill_with(*fill);
            canvas.rectangle(&Self::align_rect(used, *thickness), *radius);
          }
          // `set font` in a group ends with the group
          let font = canvas.font.clone();
          Self::render_to_canvas(canvas, nodes);
          canvas.font = font;

          canvas.fill_with(*text);
          Self::render_title(canvas, used, title);

          if thickness > &0. {
            canvas.stroke_with(*thickness, *stroke, effect);
            canvas.rectangle(&Self::align_rect(used, *thickness), *radius);
          }
        }
        Open(attrs, used, shape) => {
          let used = Self::align_rect(used, attrs.thickness);
          Self::render_shape(canvas, &used, attrs, shape);
        }
        Closed(ClosedAttributes { radius, thickness, effect, stroke, fill, text, location, endings, .. }, used, paragraph, shape) => {
          let used = Self::align_rect(used, *thickness);

          if fill.a() > 0 {
            canvas.fill_with(*fill);
            match shape {
              // Not in `draw_closed`, because text has no outline
              Shape::Text(..) => canvas.rectangle(&used, 0.),
              _ => Self::draw_closed(canvas, &used, *radius, shape)
            }
          }
          canvas.stroke_with(*thickness, *stroke, effect);
          if canvas.is_visible() {
            Self::draw_closed(canvas, &used, *radius, shape);
          }
          if let Shape::Text(paragraphs, _) = shape {
            let mut rect = used;
            for paragraph in paragraphs {
              Self::render_text(canvas, &rect, paragraph);
              rect.top += paragraph.height;
            }
          }

          let connector = location.as_ref().filter(|(_, displacements, _)| !displacements.is_empty());
          if let (Some(endings), Some((my, displacements, _))) = (endings, connector) {
            let mut points: Vec<Point> = vec![];
            let mut point = my.edge_point(&used);
            points.push(point);
            for movement in displacements.iter() {
              point = point.sub(movement.offset());
              points.push(point);
            }
            let points = Self::align_points(&points, *thickness);
            Self::draw_connection(&points, endings, *thickness, effect, canvas);
          }

          match shape {
            Shape::Cylinder => {
              // Centers the text on the front, which is below the ellipse
              let rect = used.with_offset((0., radius.min(used.height() / 2.) * 0.75));
              Self::paint_paragraph(canvas, &rect, text, paragraph);
            }
            Shape::Diamond => {
              // Text has less space than the width, and has to wrap where the height was calculated
              let width = paragraph.as_ref().map_or(0., |paragraph| paragraph.size.width);
              let rect = used.with_inset(((used.width() - width) / 2., 0.));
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
      Shape::File => canvas.file(used, radius),
      Shape::Oval => canvas.oval(used),
      Shape::Cylinder => canvas.cylinder(used, radius),
      Shape::Diamond => canvas.diamond(used),
      _ => {}
    }
  }

  fn render_shape(canvas: &mut Canvas, used: &Rect, attrs: &OpenAttributes, shape: &Shape) {
    let OpenAttributes { thickness, effect, .. } = attrs;
    let color = &attrs.stroke.unwrap_or(Color::BLACK);
    canvas.stroke_with(*thickness, *color, &Solid);
    match shape {
      Shape::Arc(arc, captions, endings) => {
        if !arc.is_empty() {
          let arc = arc.with_offset(Self::align_point(&arc.start, *thickness) - arc.start);
          let (start_angle, sweep) = arc.shortened(Self::overlap(&endings.start, *thickness), Self::overlap(&endings.end, *thickness));
          canvas.set_effect(effect, 0.);
          canvas.arc(&arc.circle(), start_angle.to_degrees(), sweep.to_degrees());
          canvas.set_effect(&Solid, 0.);
          // Aims the arrowhead at where the curve enters it, so that both line up
          let (after_start, before_end) = arc.points_near_ends(ARROW_LENGTH * thickness);
          Self::draw_ending(&endings.start, &arc.start, &after_start, *thickness, canvas);
          Self::draw_ending(&endings.end, &arc.end, &before_end, *thickness, canvas);
        }
        Self::draw_captions(captions, Caption::place_all(captions, used), canvas);
      }
      Shape::Dot(point, radius, captions) => {
        let point = Self::align_point(point, *thickness);
        canvas.fill_with(*color);
        canvas.circle(&point, *radius);
        let mut used = Rect::from_point_and_size(point, (0., 0.));
        used.outset((*radius, *radius));
        Self::draw_captions(captions, Caption::place_all(captions, &used), canvas);
      }
      Shape::Path(points, captions, _) if attrs.closed => {
        let points: Vec<Point> = points.iter().map(|point| Self::align_point(point, *thickness)).collect();
        if attrs.fill.a() > 0 {
          canvas.fill_with(attrs.fill);
          Self::trace_polygon(canvas, &points);
          canvas.fill();
        }
        canvas.stroke_with(*thickness, *color, effect);
        Self::trace_polygon(canvas, &points);
        canvas.stroke();
        canvas.set_effect(&Solid, 0.);
        Self::draw_captions(captions, Caption::place_all(captions, used), canvas);
      }
      Shape::Arrow(points, captions, endings) | Shape::Line(points, captions, endings) | Shape::Sline(points, captions, endings) | Shape::Path(points, captions, endings) => {
        let aligned = Self::align_points(points, *thickness);
        Self::draw_connection(&aligned, endings, *thickness, effect, canvas);
        Self::draw_captions(captions, Caption::place_along(captions, used, points), canvas);
      }
      _ => warn!("Cannot render: {:?}", shape),
    }
  }

  fn trace_polygon(canvas: &mut Canvas, points: &[Point]) {
    let [first, others @ ..] = points else { return };
    canvas.move_to(first.x, first.y);
    for point in others {
      canvas.line_to(point.x, point.y);
    }
    canvas.close_path();
  }

  /// The title of a group is at the bottom, so its first line depends on the height of all lines
  fn render_title(canvas: &mut Canvas, used: &Rect, title: &[StyledText]) {
    let inset = used.with_inset((TEXT_PADDING, TEXT_PADDING));
    let height: f32 = title.iter()
      .map(|text| Config::measure_strings(&text.text, &text.style.apply(&canvas.font), inset.width()).1)
      .sum();
    let mut top = inset.bottom - height;
    for StyledText { text, style } in title {
      let (_, height) = canvas.with_style(style, |canvas| canvas.draw_paragraph(text, (inset.left, top), inset.width()));
      top += height;
    }
  }

  fn render_text(canvas: &mut Canvas, used: &Rect, paragraph: &Paragraph) {
    canvas.paint.set_style(PaintStyle::Fill);
    for StyledText { text, style } in &paragraph.texts {
      canvas.with_style(style, |canvas| {
        if paragraph.widths.len() > 1 {
          Self::render_paragraph(canvas, used, text);
        } else {
          canvas.text(text, (used.left, used.top + fonts::line_height(&canvas.font)));
        }
      });
    }
  }

  fn draw_connection(points: &[Point], endings: &Endings, thickness: Thickness, effect: &Effect, canvas: &mut Canvas) {
    let [first, next, ..] = points else { return };
    let [.., before, last] = points else { return };

    canvas.paint.set_style(PaintStyle::Stroke);
    let start = Self::shorten(next, first, Self::overlap(&endings.start, thickness));
    let end = Self::shorten(before, last, Self::overlap(&endings.end, thickness));
    canvas.move_to(start.x, start.y);
    for point in &points[1..points.len() - 1] {
      canvas.line_to(point.x, point.y);
    }
    canvas.line_to(end.x, end.y);
    canvas.set_effect(effect, 0.);
    canvas.stroke();
    canvas.set_effect(&Solid, 0.);

    Self::draw_ending(&endings.end, last, before, thickness, canvas);
    Self::draw_ending(&endings.start, first, next, thickness, canvas);
  }

  /// How far the line has to stay away from its end, otherwise it blunts the tip of the arrow
  fn overlap(ending: &Ending, thickness: Thickness) -> f32 {
    match ending {
      Ending::Arrow => ARROW_LENGTH * thickness / 2.,
      _ => 0.,
    }
  }

  fn shorten(from: &Point, to: &Point, length: f32) -> Point {
    let line = *to - *from;
    if line.length() <= length {
      return *from;
    }
    *to - line * (length / line.length())
  }

  fn draw_ending(ending: &Ending, last: &Point, before: &Point, thickness: Thickness, canvas: &mut Canvas) {
    match ending {
      Ending::Dot => Self::draw_dot(canvas, last, DOT_RADIUS * thickness),
      Ending::Arrow => {
        let direction = last.sub(*before);
        Self::draw_arrow_head(canvas, last, direction, thickness);
      }
      _ => {}
    }
  }

  fn align_points(points: &[Point], thickness: Thickness) -> Vec<Point> {
    let mut aligned: Vec<Point> = points.iter().map(|point| Self::align_point(point, thickness)).collect();
    if let [first, .., last] = points {
      let end = aligned.len() - 1;
      let (start_aligned, end_aligned) = (Self::align_end(first, &aligned[0], &aligned[1]), Self::align_end(last, &aligned[end], &aligned[end - 1]));
      aligned[0] = start_aligned;
      aligned[end] = end_aligned;
    }
    aligned
  }

  /// The middle of a pixel makes the sides of an odd line sharp, but its ends need a whole pixel
  fn align_end(point: &Point, aligned: &Point, neighbour: &Point) -> Point {
    match *aligned - *neighbour {
      Point { y: 0., .. } => Point::new(point.x.floor(), aligned.y),
      Point { x: 0., .. } => Point::new(aligned.x, point.y.floor()),
      _ => *aligned,
    }
  }

  fn align_point(point: &Point, thickness: f32) -> Point {
    let mut aligned = Point::new(point.x.floor(), point.y.floor());
    if thickness.trunc() % 2. != 0. {
      aligned.offset((0.5, 0.5));
    }
    aligned
  }

  fn align_rect(rect: &Rect, thickness: f32) -> Rect {
    // Aligns the corners instead of rounding the size, so that shapes next to each other share an edge
    let topleft = Self::align_point(&(rect.left, rect.top).into(), thickness);
    let bottomright = Self::align_point(&(rect.right, rect.bottom).into(), thickness);
    Rect::new(topleft.x, topleft.y, bottomright.x, bottomright.y)
  }

  pub fn dot_captions(point: &Point, radius: &Radius, captions: &[Caption]) -> Vec<Rect> {
    let mut used = Rect::from_point_and_size(*point, (0., 0.));
    used.outset((radius * 2., radius * 2.));
    Caption::place_all(captions, &used)
  }

  fn draw_captions(captions: &[Caption], rects: Vec<Rect>, canvas: &mut Canvas) {
    let placed: Vec<(&Caption, Rect)> = captions.iter().zip(rects).collect();

    // All backgrounds go first, because they are larger than the text and would cover the line above
    for (_, rect) in placed.iter().filter(|(caption, _)| caption.opaque) {
      let mut rect = Self::align_rect(rect, canvas.paint.stroke_width());
      rect.outset(Caption::padding());
      let color = canvas.paint.color();
      canvas.paint.set_color(Color::LIGHT_GRAY);
      canvas.paint.set_style(PaintStyle::StrokeAndFill);
      canvas.rectangle(&rect, 0.);
      canvas.paint.set_color(color);
    }

    for (caption, rect) in placed {
      let topleft = Point::new(rect.left, rect.bottom - caption.bounds.bottom);
      canvas.paint.set_style(PaintStyle::Fill);
      canvas.with_style(&caption.style, |canvas| canvas.text(&caption.text, topleft));
    }
  }

  fn paint_paragraph(canvas: &mut Canvas, used: &Rect, text_color: &Color, paragraph: &Option<Paragraph>) {
    if let Some(paragraph) = paragraph {
      canvas.paint.set_color(*text_color);
      canvas.paint.set_style(PaintStyle::Fill);
      let width = used.width() - TEXT_PADDING * 2.;
      let mut paragraphs: Vec<_> = paragraph.texts.iter()
        .map(|StyledText { text, style }| canvas.with_style(style, |canvas| canvas.paragraph(text, width, TextAlign::Center)))
        .collect();

      let height: f32 = paragraphs.iter().map(|paragraph| paragraph.height()).sum();
      let mut top_left = Point::from((used.left, used.top));
      top_left.offset((TEXT_PADDING, (used.height() - height) / 2.));
      let mut top_left = Self::align_point(&top_left, 1.);
      for paragraph in &mut paragraphs {
        canvas.paint_paragraph(paragraph, top_left);
        top_left.y += paragraph.height();
      }
    }
  }

  fn draw_arrow_head(canvas: &mut Canvas, tip: &Point, direction: Point, thickness: Thickness) {
    let distance = direction.length();
    if distance == 0. || thickness == 0. {
      return;
    }
    let forward = direction * (1. / distance);
    let base = *tip - forward * (ARROW_LENGTH * thickness).min(distance);
    let side = Point::new(-forward.y, forward.x) * (ARROW_WIDTH * thickness / 2.);
    let (left, right) = (base - side, base + side);
    canvas.move_to(left.x, left.y);
    canvas.line_to(tip.x, tip.y);
    canvas.line_to(right.x, right.y);
    canvas.fill();
  }

  fn render_paragraph(canvas: &mut Canvas, rect: &Rect, title: &str) {
    let origin = (rect.left, rect.top);
    canvas.draw_paragraph(title, origin, rect.width());
  }

  fn draw_dot(canvas: &mut Canvas, point: &Point, radius: Radius) {
    canvas.paint.set_style(PaintStyle::Fill);
    canvas.paint.set_color(Color::BLACK);
    canvas.circle(point, radius);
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

    let aligned = Renderer::align_point(&(-0.5, -35.5).into(), 2.);
    assert_eq!(aligned, (-1, -36).into());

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
