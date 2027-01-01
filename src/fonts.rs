use std::sync::OnceLock;

use log::warn;
use skia_safe::font::Edging;
use skia_safe::textlayout::{FontCollection, TypefaceFontProvider};
use skia_safe::{Data, Font,FontHinting, FontMgr, FontStyle, GlyphId, Rect, Typeface};

pub const SANS: &str = "Liberation Sans";
pub const MONO: &str = "Liberation Mono";
pub const DEFAULT_SIZE: f32 = 16.;
// Pikchr puts lines 0.14in apart, which is 20.16 px for text of 16 px
const LINE_SPACING: f32 = 1.26;
const STEP: f32 = 1.25;

struct Bundled {
  family: &'static str,
  bold: bool,
  italic: bool,
  bytes: &'static [u8],
  // Loading copies the whole font, and every canvas and styled text needs it
  typeface: OnceLock<Typeface>,
}

impl Bundled {
  const fn new(family: &'static str, bold: bool, italic: bool, bytes: &'static [u8]) -> Self {
    Self { family, bold, italic, bytes, typeface: OnceLock::new() }
  }

  fn typeface(&self) -> Typeface {
    self.typeface.get_or_init(|| {
      FontMgr::new().new_from_data(Data::new_copy(self.bytes), None).expect("valid bundled font")
    }).clone()
  }
}

static BUNDLED: [Bundled; 8] = [
  Bundled::new(SANS, false, false, include_bytes!("../fonts/LiberationSans-Regular.ttf")),
  Bundled::new(SANS, true, false, include_bytes!("../fonts/LiberationSans-Bold.ttf")),
  Bundled::new(SANS, false, true, include_bytes!("../fonts/LiberationSans-Italic.ttf")),
  Bundled::new(SANS, true, true, include_bytes!("../fonts/LiberationSans-BoldItalic.ttf")),
  Bundled::new(MONO, false, false, include_bytes!("../fonts/LiberationMono-Regular.ttf")),
  Bundled::new(MONO, true, false, include_bytes!("../fonts/LiberationMono-Bold.ttf")),
  Bundled::new(MONO, false, true, include_bytes!("../fonts/LiberationMono-Italic.ttf")),
  Bundled::new(MONO, true, true, include_bytes!("../fonts/LiberationMono-BoldItalic.ttf")),
];

/// Changes to the font that is set for the whole diagram
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Style {
  pub bold: bool,
  pub italic: bool,
  pub mono: bool,
  /// From -2 for `small small` to 2 for `big big`
  pub steps: i32,
}

impl Style {
  pub(crate) fn add(&mut self, name: &str) {
    match name {
      "bold" => self.bold = true,
      "italic" => self.italic = true,
      "mono" | "monospace" => self.mono = true,
      // `big` cancels an earlier `small`, and the other way around
      "big" => self.steps = if self.steps > 0 { 2 } else { 1 },
      "small" => self.steps = if self.steps < 0 { -2 } else { -1 },
      _ => panic!("Unknown text style {:?}", name),
    }
  }

  pub fn apply(&self, font: &Font) -> Font {
    let mut styled = font.clone();
    if self.bold || self.italic || self.mono {
      let family = if self.mono { MONO.to_string() } else { font.typeface().family_name() };
      styled.set_typeface(typeface(&family, self.bold, self.italic));
    }
    styled.set_size(font.size() * STEP.powi(self.steps));
    styled
  }
}

pub fn default_font() -> Font {
  font(SANS, DEFAULT_SIZE)
}

pub fn font(family: &str, size: f32) -> Font {
  let mut font = Font::from_typeface(typeface(family, false, false), size);
  // Rounded advances differ per platform, and would change the layout.
  // Slight hinting is what paragraphs use, so captions get the same weight.
  font.set_hinting(FontHinting::Slight);
  font.set_subpixel(true);
  font.set_linear_metrics(true);
  font.set_edging(Edging::AntiAlias);
  font
}

/// Distance between lines of text, in whole pixels because paragraphs are drawn that way
pub fn line_height(font: &Font) -> f32 {
  (font.size() * LINE_SPACING).round()
}

pub fn collection() -> FontCollection {
  let mut provider = TypefaceFontProvider::new();
  for font in &BUNDLED {
    provider.register_typeface(font.typeface(), Some(font.family));
  }

  let mut collection = FontCollection::new();
  collection.set_asset_font_manager(Some(provider.into()));
  collection.set_default_font_manager(FontMgr::new(), None);
  collection
}

/// Splits text where the font lacks a character, and picks a system font for those parts.
/// Skia only does this for paragraphs.
pub fn runs(text: &str, font: &Font) -> Vec<(Font, String)> {
  let mut runs: Vec<(Font, String)> = vec![];
  for char in text.chars().filter(|char| !is_joiner(*char)) {
    let has_char = |font: &Font| font.unichar_to_glyph(char as i32) != 0;
    let fallback = if has_char(font) || char.is_control() {
      None
    } else {
      runs.last().map(|(last, _)| last.clone()).filter(has_char).or_else(|| fallback_for(char, font))
    };

    let font = fallback.unwrap_or_else(|| font.clone());
    match runs.last_mut() {
      Some((last, string)) if *last == font => string.push(char),
      _ => runs.push((font, char.to_string())),
    }
  }
  runs
}

pub fn measure(text: &str, font: &Font) -> f32 {
  runs(text, font).iter().map(|(font, string)| font.measure_str(string, None).0).sum()
}

/// Without shaping these show up as empty boxes
fn is_joiner(char: char) -> bool {
  matches!(char, '\u{200d}' | '\u{fe00}'..='\u{fe0f}')
}

fn fallback_for(char: char, font: &Font) -> Option<Font> {
  let (family, style) = (font.typeface().family_name(), font.typeface().font_style());
  let typeface = FontMgr::new().match_family_style_character(family, style, &[], char as i32)?;
  let mut fallback = font.clone();
  fallback.set_typeface(typeface);
  Some(fallback)
}

pub fn has_emoji(font: &Font, glyphs: &[GlyphId]) -> bool {
  // Emoji are pictures without an outline. Spaces have no outline either, but they are empty.
  let mut bounds = vec![Rect::default(); glyphs.len()];
  font.get_bounds(glyphs, &mut bounds, None);
  glyphs.iter().zip(bounds).any(|(glyph, bounds)| !bounds.is_empty() && font.get_path(*glyph).is_none())
}

fn typeface(family: &str, bold: bool, italic: bool) -> Typeface {
  let style = match (bold, italic) {
    (false, false) => FontStyle::normal(),
    (true, false) => FontStyle::bold(),
    (false, true) => FontStyle::italic(),
    (true, true) => FontStyle::bold_italic(),
  };
  bundled(family, bold, italic)
    .or_else(|| FontMgr::new().match_family_style(family, style))
    .unwrap_or_else(|| {
      warn!("Font {:?} not found, using {:?}", family, SANS);
      bundled(SANS, bold, italic).expect("bundled font")
    })
}

fn bundled(family: &str, bold: bool, italic: bool) -> Option<Typeface> {
  BUNDLED.iter()
    .find(|font| font.family.eq_ignore_ascii_case(family) && (font.bold, font.italic) == (bold, italic))
    .map(Bundled::typeface)
}

#[cfg(test)]
mod tests {
  use super::*;

  #[test]
  fn uses_bundled_font() {
    assert_eq!(SANS, default_font().typeface().family_name());
    assert_eq!(MONO, font(MONO, 12.).typeface().family_name());
  }

  fn styled(names: &str) -> Font {
    let mut style = Style::default();
    names.split(' ').for_each(|name| style.add(name));
    style.apply(&default_font())
  }

  #[test]
  fn styles_use_bundled_fonts() {
    for (names, family, style) in [
      ("bold", SANS, FontStyle::bold()),
      ("italic", SANS, FontStyle::italic()),
      ("italic bold", SANS, FontStyle::bold_italic()),
      ("mono", MONO, FontStyle::normal()),
      ("monospace bold", MONO, FontStyle::bold()),
      ("mono italic", MONO, FontStyle::italic()),
      ("mono bold italic", MONO, FontStyle::bold_italic()),
    ] {
      let typeface = styled(names).typeface();
      assert_eq!((family, style), (typeface.family_name().as_str(), typeface.font_style()), "{names}");
    }
  }

  #[test]
  fn sizes_have_two_steps() {
    for (names, size) in [
      ("big", 20.), ("big big", 25.), ("big big big", 25.), ("small", 12.8), ("small small", 10.24), ("small small small", 10.24),
      ("small small big", 20.), ("big big small", 12.8),
    ] {
      assert!((size - styled(names).size()).abs() < 0.001, "{names}");
    }
  }

  #[test]
  fn text_in_one_font_is_one_run() {
    let font = default_font();
    let runs = runs("Two words", &font);
    assert_eq!(vec![(font.clone(), "Two words".to_string())], runs);
    assert_eq!(font.measure_str("Two words", None).0, measure("Two words", &font));
  }

  #[test]
  #[cfg_attr(not(target_os = "macos"), ignore = "Japanese comes from system fonts")]
  fn missing_characters_use_another_font() {
    let runs = runs("in 日本 1949", &default_font());
    let strings: Vec<_> = runs.iter().map(|(_, string)| string.as_str()).collect();
    assert_eq!(vec!["in ", "日本", " 1949"], strings);
    for (font, string) in runs {
      assert!(!font.str_to_glyphs_vec(&string).contains(&0), "{string}");
    }
  }

  #[test]
  #[cfg_attr(not(target_os = "macos"), ignore = "Emoji come from system fonts")]
  fn emoji() {
    let text = default_font();
    assert!(!has_emoji(&text, &text.str_to_glyphs_vec("Two words")));

    let emoji = font("Apple Color Emoji", 17.);
    assert!(has_emoji(&emoji, &emoji.str_to_glyphs_vec("😇")));
  }
}
