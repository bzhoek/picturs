use log::warn;
use skia_safe::font::Edging;
use skia_safe::textlayout::{FontCollection, TypefaceFontProvider};
use skia_safe::{Data, Font,FontHinting, FontMgr, FontStyle, GlyphId, Rect, Typeface};

pub const SANS: &str = "Liberation Sans";
pub const MONO: &str = "Liberation Mono";
pub const DEFAULT_SIZE: f32 = 16.;
// Pikchr puts lines 0.14in apart, which is 20.16 px for text of 16 px
const LINE_SPACING: f32 = 1.26;

static BUNDLED: [(&str, &[u8]); 2] = [
  (SANS, include_bytes!("../fonts/LiberationSans-Regular.ttf")),
  (MONO, include_bytes!("../fonts/LiberationMono-Regular.ttf")),
];

pub fn default_font() -> Font {
  font(SANS, DEFAULT_SIZE)
}

pub fn font(family: &str, size: f32) -> Font {
  let mut font = Font::from_typeface(typeface(family), size);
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
  for (family, bytes) in BUNDLED {
    provider.register_typeface(load(bytes), Some(family));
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
  let family = font.typeface().family_name();
  let typeface = FontMgr::new().match_family_style_character(family, FontStyle::default(), &[], char as i32)?;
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

fn typeface(family: &str) -> Typeface {
  bundled(family)
    .or_else(|| FontMgr::new().match_family_style(family, FontStyle::default()))
    .unwrap_or_else(|| {
      warn!("Font {:?} not found, using {:?}", family, SANS);
      bundled(SANS).expect("bundled font")
    })
}

fn bundled(family: &str) -> Option<Typeface> {
  BUNDLED.iter()
    .find(|(name, _)| name.eq_ignore_ascii_case(family))
    .map(|(_, bytes)| load(bytes))
}

fn load(bytes: &[u8]) -> Typeface {
  FontMgr::new().new_from_data(Data::new_copy(bytes), None).expect("valid bundled font")
}

#[cfg(test)]
mod tests {
  use super::*;

  #[test]
  fn uses_bundled_font() {
    assert_eq!(SANS, default_font().typeface().family_name());
    assert_eq!(MONO, font(MONO, 12.).typeface().family_name());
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
