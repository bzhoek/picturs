use picturs::diagram::create_diagram;
use picturs::diagram::parser::Diagram;
use picturs::diagram::types::Node;
use picturs::diagram::types::Node::Group;
use picturs::skia::Canvas;
use std::fs;
use std::path::Path;
use anyhow::{bail, ensure, Context};
use skia_safe::image::CachingHint;
use skia_safe::{AlphaType, Color, ColorType, Data, IPoint, ISize, Image, ImageInfo, Rect};

pub fn test_canvas(size: impl Into<ISize>) -> Canvas {
  Canvas::new(size, Some(Color::LIGHT_GRAY))
}

macro_rules! assert_canvas {
  ($canvas:expr) => {
    fn stub() {}
    fn type_name_of<T>(_: T) -> &'static str {
        std::any::type_name::<T>()
    }

    let function_name = type_name_of(stub).rsplit("::").collect::<Vec<_>>();
    let path = std::path::Path::new(file!());
    $crate::support::assert_canvas_from_function($canvas, path, function_name);
  };
}
pub(crate) use assert_canvas;

macro_rules! assert_diagram {
  ($string:expr, $color:expr) => {
    {
      fn stub() {}
      fn type_name_of<T>(_: T) -> &'static str {
          std::any::type_name::<T>()
      }

      $crate::support::assert_diagram_from_function(file!(), type_name_of(stub), $string, $color);
    };
  };
  ($string:expr) => {
    {
      fn stub() {}
      fn type_name_of<T>(_: T) -> &'static str {
          std::any::type_name::<T>()
      }

      $crate::support::assert_diagram_from_function(file!(), type_name_of(stub), $string, Some(skia_safe::Color::LIGHT_GRAY));
    };
  };
}
pub(crate) use assert_diagram;

pub fn assert_diagram_from_function(file: &str, type_name: &str, string: &str, background: Option<Color>) {
  let path = std::path::Path::new(file);
  let function_name = type_name.rsplit("::").collect::<Vec<_>>();
  let file_prefix = derive_prefix(path, function_name);
  let diagram = create_diagram(string);
  compare_diagram(diagram, &file_prefix, background).unwrap();
}

fn derive_prefix(path: &Path, function_name: Vec<&str>) -> String {
  let parent = Path::new("tests/snapshots");
  if !parent.exists() {
    fs::create_dir(parent).unwrap_or_else(|_| panic!("Cannot create {:?}.", parent));
  }

  let stem = parent.join(path.file_stem().unwrap());

  let prefix = format!("{}-{}", stem.to_str().unwrap(), function_name[1]);
  prefix
}

pub fn assert_canvas_from_function(canvas: Canvas, path: &Path, function_name: Vec<&str>) {
  let prefix = derive_prefix(path, function_name);
  compare_canvas(canvas, &prefix).unwrap();
}

fn compare_canvas(mut canvas: Canvas, prefix: &str) -> anyhow::Result<()> {
  let last_file = format!("{}-last.png", prefix);
  canvas.write_png(&last_file)?;
  assert_png(prefix, &last_file, None)
}

fn compare_diagram(mut diagram: Diagram, prefix: &str, background: Option<Color>) -> anyhow::Result<()> {
  let last_file = format!("{}-last.png", prefix);
  diagram.shrink_to_file(&last_file, background)?;
  assert_png(prefix, &last_file, Some(&diagram))
}

pub fn assert_png(prefix: &str, last_file: &str, diagram: Option<&Diagram>) -> anyhow::Result<()> {
  let ref_file = format!("{}.png", prefix);
  let diff_file = format!("{}-diff.png", prefix);

  if !Path::new(&ref_file).exists() {
    ensure!(std::env::var_os("CI").is_none(), "missing reference {}", ref_file);
    fs::rename(last_file, ref_file)?;
  } else {
    let last = Pixels::read(last_file)?;
    let reference = Pixels::read(&ref_file)?;
    let different = last.different_from(&reference);
    if last.size != reference.size || !different.is_empty() {
      if let Some(diagram) = diagram {
        dump_nested(1, &diagram.nodes);
      }
      write_diff(&diff_file, last.size, &different)?;
      bail!("{} pixels differ between {} {:?} and {} {:?}", different.len(), last_file, last.size, ref_file, reference.size);
    }
    fs::remove_file(last_file)?;
  }
  if Path::new(&diff_file).exists() {
    fs::remove_file(diff_file)?;
  }
  Ok(())
}

fn write_diff(path: &str, size: ISize, different: &[IPoint]) -> anyhow::Result<()> {
  let mut canvas = Canvas::new(size, Some(Color::WHITE));
  canvas.fill_with(Color::RED);
  for point in different {
    canvas.rectangle(&Rect::from_xywh(point.x as f32, point.y as f32, 1., 1.), 0.);
  }
  canvas.write_png(path)
}

/// Largest difference per color channel to still be considered equal.
/// The references come from macOS, which draws text heavier than other platforms.
const TOLERANCE: u8 = if cfg!(target_os = "macos") { 64 } else { 128 };

struct Pixels {
  size: ISize,
  bytes: Vec<u8>,
}

impl Pixels {
  fn read(path: &str) -> anyhow::Result<Self> {
    let image = Image::from_encoded(Data::new_copy(&fs::read(path)?)).context("invalid image")?;
    let size = image.dimensions();
    let info = ImageInfo::new(size, ColorType::RGBA8888, AlphaType::Premul, None);
    let mut bytes = vec![0; info.compute_min_byte_size()];
    let read = image.read_pixels(&info, &mut bytes, info.min_row_bytes(), (0, 0), CachingHint::Disallow);
    ensure!(read, "cannot decode {}", path);
    Ok(Self { size, bytes })
  }

  fn at(&self, x: i32, y: i32) -> Option<&[u8]> {
    if x < 0 || y < 0 || x >= self.size.width || y >= self.size.height {
      return None;
    }
    let start = (y * self.size.width + x) as usize * 4;
    Some(&self.bytes[start..start + 4])
  }

  fn different_from(&self, other: &Self) -> Vec<IPoint> {
    (0..self.size.height)
      .flat_map(|y| (0..self.size.width).map(move |x| IPoint::new(x, y)))
      .filter(|point| !self.has_near(other, point) || !other.has_near(self, point))
      .collect()
  }

  /// Platforms rasterize glyphs differently, so a pixel may also match a direct neighbour
  fn has_near(&self, other: &Self, point: &IPoint) -> bool {
    let Some(pixel) = other.at(point.x, point.y) else { return true };
    [0, -1, 1].iter().any(|dy| [0, -1, 1].iter().any(|dx| {
      self.at(point.x + dx, point.y + dy).is_some_and(|near| {
        near.iter().zip(pixel).all(|(a, b)| a.abs_diff(*b) <= TOLERANCE)
      })
    }))
  }
}

pub fn dump_nested(level: usize, nodes: &[Node]) {
  let indent = "  ".repeat(level - 1);
  for (index, node) in nodes.iter().enumerate() {
    match node {
      Node::Canvas(size) => {
        println!("{} {}. Canvas {:?}", indent, index, size);
      }
      Node::Grid => {
        println!("{} {}. Grid", indent, index);
      }
      Group(attrs, used, nodes) => {
        println!("{} {}. Container used: {:?} attrs {:?}", indent, index, used, attrs);
        dump_nested(level + 1, nodes);
      }
      Node::Closed(attrs,used, _, shape) => {
        println!("{} {}. Closed {:?} used {:?} attrs: {:?}", indent, index, shape, used, attrs);
      }
      Node::Open(attrs, used, shape) => {
        println!("{} {}. Open {:?} used {:?} attrs: {:?}", indent, index, shape, used, attrs);
      }
      Node::Font(_) => {}
      Node::Move(rect) => {
        println!("{} {}. Move used {:?}", indent, index, rect);
      }
    }
  }
}
