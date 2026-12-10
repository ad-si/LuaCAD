//! Turn `text()` into closed contours, so the Manifold backend can extrude it
//! like any other sketch.
//!
//! Glyph outlines come straight from the font file. Layout is a single line of
//! left-to-right glyph advances plus kerning pairs — enough for the labels and
//! engravings text() is used for, but not a substitute for a shaping engine:
//! ligatures, cursive joining and bidirectional runs are not applied. OpenSCAD
//! runs the same text through HarfBuzz, so complex scripts render there and
//! not here.

use kurbo::PathEl;

/// Curve flattening tolerance, in font units scaled to the requested size.
/// 0.01 mm keeps the facets well below the resolution of any printer.
const TOLERANCE: f64 = 0.01;

/// Horizontal placement of the text relative to the origin.
enum HAlign {
  Left,
  Center,
  Right,
}

/// Vertical placement of the text relative to the origin.
enum VAlign {
  Baseline,
  Bottom,
  Top,
  Center,
}

/// OpenSCAD renders a glyph 100/72 times larger than its nominal `size`: it
/// asks FreeType for `size` points at 100 dpi, which is `size * 100 / 72`
/// pixels per em, and then reads those pixels as millimetres. `size` is
/// therefore roughly the height of a capital letter, not the em size, and
/// the same `text()` has to come out the same size here and in an exported
/// `.scad` file.
const OPENSCAD_SIZE_FACTOR: f64 = 100.0 / 72.0;

/// Make the system fonts available to the shared font database, once.
///
/// The database lives in the OpenSCAD evaluator so that both `text()`
/// implementations — this one and the one `.scad` files are evaluated with —
/// resolve fonts identically and see the fonts a host registers. Scanning the
/// system font directories takes long enough to be worth doing a single time.
/// On wasm this is a no-op; the playground registers fonts itself.
fn load_fonts() {
  openrscad_eval::register_system_fonts();
}

/// Make the faces in a font file (`.ttf`, `.otf` or `.ttc`) available to
/// `text()`, for hosts without system fonts — the web playground. Returns
/// how many faces were added; a file registered before adds none.
pub fn register_font_data(bytes: Vec<u8>) -> usize {
  openrscad_eval::register_font_data(bytes)
}

/// Whether the machine has any font at all to draw with.
///
/// Text geometry is only as available as the font database, and a bare
/// container has none. Tests that assert on glyph outlines use this to skip
/// rather than fail there; CI installs a font so they actually run.
#[cfg(test)]
pub(crate) fn has_system_font() -> bool {
  load_fonts();
  openrscad_eval::with_font_face("sans-serif", |_, _| ()).is_some()
}

/// Flatten `text` into closed contours, in mm, ready for
/// `CrossSection::from_contours`.
///
/// Contours keep the font's winding directions, so counters (the hole in an
/// `o`) come out as reversed contours and the non-zero fill rule cuts them
/// away.
pub fn text_to_polygons(
  text: &str,
  size: f32,
  font: &str,
  halign: &str,
  valign: &str,
) -> Result<Vec<Vec<[f32; 2]>>, String> {
  if text.is_empty() {
    return Ok(Vec::new());
  }

  let halign = match halign.trim().to_ascii_lowercase().as_str() {
    "" | "left" => HAlign::Left,
    "center" | "centre" => HAlign::Center,
    "right" => HAlign::Right,
    other => {
      return Err(format!(
        "text(): unknown halign '{other}'. Valid: left, center, right"
      ));
    }
  };
  let valign = match valign.trim().to_ascii_lowercase().as_str() {
    "" | "baseline" => VAlign::Baseline,
    "bottom" => VAlign::Bottom,
    "top" => VAlign::Top,
    "center" | "centre" => VAlign::Center,
    other => {
      return Err(format!(
        "text(): unknown valign '{other}'. \
         Valid: baseline, bottom, top, center"
      ));
    }
  };

  load_fonts();
  let (result, known) = openrscad_eval::with_font_face(font, |face, known| {
    (layout(text, size, face, &halign, &valign), known)
  })
  .ok_or_else(|| {
    format!("text(): no font found for '{font}', and no fallback is installed")
  })?;
  // OpenSCAD substitutes a face too, and says so: without the warning a
  // missing font only shows as text that looks subtly wrong.
  if !known {
    eprintln!(
      "Warning: text(): font '{font}' is not installed; \
       using a fallback font instead"
    );
  }
  Ok(result)
}

/// Walk the string, outlining each glyph at the current pen position.
fn layout(
  text: &str,
  size: f32,
  face: &ttf_parser::Face,
  halign: &HAlign,
  valign: &VAlign,
) -> Vec<Vec<[f32; 2]>> {
  // Font units are relative to the em square, and the em square is
  // `size * 100 / 72` mm in OpenSCAD.
  let scale = size as f64 * OPENSCAD_SIZE_FACTOR / face.units_per_em() as f64;

  let mut contours: Vec<Vec<[f32; 2]>> = Vec::new();
  let mut pen: f64 = 0.0;
  let mut previous: Option<ttf_parser::GlyphId> = None;

  for ch in text.chars() {
    // A character the font has no glyph for still advances by the width of
    // `.notdef`, so missing glyphs leave a gap instead of silently colliding.
    let glyph = face.glyph_index(ch).unwrap_or(ttf_parser::GlyphId(0));

    if let Some(prev) = previous {
      pen += kerning(face, prev, glyph);
    }

    let mut builder = OutlineBuilder::default();
    // Whitespace has no outline; only the advance matters.
    if face.outline_glyph(glyph, &mut builder).is_some() {
      builder.flush();
      for path in builder.paths {
        flatten_into(path, pen, scale, &mut contours);
      }
    }

    pen += face.glyph_hor_advance(glyph).unwrap_or(0) as f64;
    previous = Some(glyph);
  }

  let width = pen * scale;
  let dx = match halign {
    HAlign::Left => 0.0,
    HAlign::Center => -width / 2.0,
    HAlign::Right => -width,
  };

  // OpenSCAD aligns vertically on the ink, not on the font's ascender and
  // descender: `valign="top"` puts the highest point of the glyphs at zero,
  // so "aaa" and "AAA" both hang right below the origin.
  let (low, high) = contours
    .iter()
    .flatten()
    .fold((f64::INFINITY, f64::NEG_INFINITY), |(lo, hi), p| {
      (lo.min(p[1] as f64), hi.max(p[1] as f64))
    });
  let dy = if low > high {
    // Only whitespace: nothing to align.
    0.0
  } else {
    match valign {
      VAlign::Baseline => 0.0,
      VAlign::Bottom => -low,
      VAlign::Top => -high,
      VAlign::Center => -(low + high) / 2.0,
    }
  };

  if dx != 0.0 || dy != 0.0 {
    for contour in &mut contours {
      for p in contour.iter_mut() {
        p[0] += dx as f32;
        p[1] += dy as f32;
      }
    }
  }

  contours
}

/// Kerning adjustment between two glyphs, in font units.
///
/// Only the legacy `kern` table is consulted. Fonts that carry their kerning
/// in `GPOS` instead need a shaping engine to apply it, so their text comes
/// out with default advances.
fn kerning(
  face: &ttf_parser::Face,
  left: ttf_parser::GlyphId,
  right: ttf_parser::GlyphId,
) -> f64 {
  let Some(kern) = face.tables().kern else {
    return 0.0;
  };
  kern
    .subtables
    .into_iter()
    .filter(|s| s.horizontal && !s.variable)
    .find_map(|s| s.glyphs_kerning(left, right))
    .unwrap_or(0) as f64
}

/// Flatten one glyph contour to line segments and append it, positioned at
/// `pen` and scaled to millimetres.
fn flatten_into(
  path: kurbo::BezPath,
  pen: f64,
  scale: f64,
  out: &mut Vec<Vec<[f32; 2]>>,
) {
  let to_mm =
    |p: kurbo::Point| [((p.x + pen) * scale) as f32, (p.y * scale) as f32];

  // Flattening happens in font units, so the tolerance has to be expressed
  // there too, or small text would come out coarse and large text needlessly
  // dense.
  let tolerance = TOLERANCE / scale;

  let mut contour: Vec<[f32; 2]> = Vec::new();
  kurbo::flatten(path, tolerance, |el| match el {
    PathEl::MoveTo(p) => {
      flush(&mut contour, out);
      contour.push(to_mm(p));
    }
    PathEl::LineTo(p) => contour.push(to_mm(p)),
    PathEl::ClosePath => flush(&mut contour, out),
    // flatten() only emits MoveTo/LineTo/ClosePath
    _ => {}
  });
  flush(&mut contour, out);
}

fn flush(contour: &mut Vec<[f32; 2]>, out: &mut Vec<Vec<[f32; 2]>>) {
  if contour.len() >= 3 {
    out.push(std::mem::take(contour));
  } else {
    contour.clear();
  }
}

/// Collects glyph outlines from ttf-parser into kurbo paths.
///
/// One path per contour: glyphs are made of several closed loops, and keeping
/// them separate lets each be flattened and wound independently.
#[derive(Default)]
struct OutlineBuilder {
  paths: Vec<kurbo::BezPath>,
  current: kurbo::BezPath,
}

impl OutlineBuilder {
  fn flush(&mut self) {
    if !self.current.is_empty() {
      self.paths.push(std::mem::take(&mut self.current));
    }
  }
}

impl ttf_parser::OutlineBuilder for OutlineBuilder {
  fn move_to(&mut self, x: f32, y: f32) {
    self.flush();
    self.current.move_to((x as f64, y as f64));
  }

  fn line_to(&mut self, x: f32, y: f32) {
    self.current.line_to((x as f64, y as f64));
  }

  fn quad_to(&mut self, x1: f32, y1: f32, x: f32, y: f32) {
    self
      .current
      .quad_to((x1 as f64, y1 as f64), (x as f64, y as f64));
  }

  fn curve_to(&mut self, x1: f32, y1: f32, x2: f32, y2: f32, x: f32, y: f32) {
    self.current.curve_to(
      (x1 as f64, y1 as f64),
      (x2 as f64, y2 as f64),
      (x as f64, y as f64),
    );
  }

  fn close(&mut self) {
    self.current.close_path();
    self.flush();
  }
}

#[cfg(test)]
mod tests {
  use super::*;

  fn bbox(contours: &[Vec<[f32; 2]>]) -> [f32; 4] {
    let mut b = [f32::MAX, f32::MAX, f32::MIN, f32::MIN];
    for c in contours {
      for p in c {
        b[0] = b[0].min(p[0]);
        b[1] = b[1].min(p[1]);
        b[2] = b[2].max(p[0]);
        b[3] = b[3].max(p[1]);
      }
    }
    b
  }

  /// Every assertion below needs at least one system font. A machine without
  /// one (a bare container) skips rather than fails.
  fn have_fonts() -> bool {
    super::has_system_font()
  }

  fn render(
    text: &str,
    size: f32,
    halign: &str,
    valign: &str,
  ) -> Vec<Vec<[f32; 2]>> {
    text_to_polygons(text, size, "sans-serif", halign, valign).unwrap()
  }

  #[test]
  fn empty_text_has_no_contours() {
    assert!(
      text_to_polygons("", 10.0, "sans-serif", "left", "baseline")
        .unwrap()
        .is_empty()
    );
  }

  #[test]
  fn a_glyph_produces_closed_contours() {
    if !have_fonts() {
      return;
    }
    let contours = render("H", 10.0, "left", "baseline");
    assert!(!contours.is_empty(), "expected an outline for 'H'");
    assert!(contours.iter().all(|c| c.len() >= 3));
  }

  #[test]
  fn a_letter_with_a_counter_has_more_than_one_contour() {
    if !have_fonts() {
      return;
    }
    // 'o' is an outer ring plus the counter that has to be cut out of it.
    assert!(render("o", 10.0, "left", "baseline").len() >= 2);
  }

  #[test]
  fn size_scales_the_outline_proportionally() {
    if !have_fonts() {
      return;
    }
    let small = bbox(&render("H", 10.0, "left", "baseline"));
    let large = bbox(&render("H", 20.0, "left", "baseline"));
    let ratio = (large[3] - large[1]) / (small[3] - small[1]);
    assert!((ratio - 2.0).abs() < 0.01, "height ratio was {ratio}");
  }

  #[test]
  fn baseline_alignment_puts_the_cap_height_above_zero() {
    if !have_fonts() {
      return;
    }
    let b = bbox(&render("H", 10.0, "left", "baseline"));
    assert!(
      b[1].abs() < 0.01,
      "'H' should sit on the baseline, got {}",
      b[1]
    );
    assert!(b[3] > 0.0);
  }

  #[test]
  fn top_alignment_hangs_the_text_below_zero() {
    if !have_fonts() {
      return;
    }
    assert!(bbox(&render("H", 10.0, "left", "top"))[3] <= 0.001);
  }

  #[test]
  fn text_is_sized_like_openscad() {
    if !have_fonts() {
      return;
    }
    // OpenSCAD makes the em square `size * 100 / 72` mm, so an 'H' is its
    // cap height in em units times that — not times `size` alone.
    let (cap, upem) = openrscad_eval::with_font_face("sans-serif", |f, _| {
      (f.capital_height(), f.units_per_em())
    })
    .unwrap();
    let Some(cap) = cap else { return };
    let expected = cap as f32 / upem as f32 * 10.0 * 100.0 / 72.0;
    let b = bbox(&render("H", 10.0, "left", "baseline"));
    assert!(
      (b[3] - expected).abs() < 0.05,
      "'H' is {} tall, expected {expected}",
      b[3]
    );
  }

  #[test]
  fn vertical_alignment_uses_the_glyphs_not_the_font_metrics() {
    if !have_fonts() {
      return;
    }
    // Lowercase letters have no ascender, so aligning on the font's
    // ascender would leave a gap above them.
    let top = bbox(&render("ace", 10.0, "left", "top"));
    assert!(top[3].abs() < 0.001, "top edge at {}", top[3]);
    let bottom = bbox(&render("ace", 10.0, "left", "bottom"));
    assert!(bottom[1].abs() < 0.001, "bottom edge at {}", bottom[1]);
    let center = bbox(&render("Hy", 10.0, "left", "center"));
    assert!(
      (center[1] + center[3]).abs() < 0.001,
      "not centered: {center:?}"
    );
  }

  #[test]
  fn bottom_alignment_lifts_the_text_above_zero() {
    if !have_fonts() {
      return;
    }
    assert!(bbox(&render("Hy", 10.0, "left", "bottom"))[1] >= -0.001);
  }

  #[test]
  fn left_alignment_starts_at_the_origin() {
    if !have_fonts() {
      return;
    }
    assert!(bbox(&render("H", 10.0, "left", "baseline"))[0] >= -0.001);
  }

  #[test]
  fn center_alignment_straddles_the_origin() {
    if !have_fonts() {
      return;
    }
    let b = bbox(&render("HHHH", 10.0, "center", "baseline"));
    assert!(b[0] < 0.0 && b[2] > 0.0);
    assert!((b[0] + b[2]).abs() < 0.5, "not centered: {b:?}");
  }

  #[test]
  fn right_alignment_ends_at_the_origin() {
    if !have_fonts() {
      return;
    }
    assert!(bbox(&render("H", 10.0, "right", "baseline"))[2] <= 0.001);
  }

  #[test]
  fn a_longer_string_is_wider() {
    if !have_fonts() {
      return;
    }
    let one = bbox(&render("H", 10.0, "left", "baseline"));
    let many = bbox(&render("HHH", 10.0, "left", "baseline"));
    assert!(many[2] > one[2] * 2.0);
  }

  #[test]
  fn a_space_advances_the_pen_without_drawing() {
    if !have_fonts() {
      return;
    }
    let tight = bbox(&render("HH", 10.0, "left", "baseline"));
    let spaced = bbox(&render("H H", 10.0, "left", "baseline"));
    assert!(spaced[2] > tight[2]);
  }

  #[test]
  fn an_unknown_alignment_is_rejected() {
    let err = text_to_polygons("H", 10.0, "sans-serif", "middle", "baseline")
      .unwrap_err();
    assert!(err.contains("halign"), "{err}");
  }

  #[test]
  fn an_unknown_family_falls_back_instead_of_failing() {
    if !have_fonts() {
      return;
    }
    let contours =
      text_to_polygons("H", 10.0, "NoSuchFont-9000", "left", "baseline")
        .unwrap();
    assert!(!contours.is_empty());
  }

  #[test]
  fn a_style_suffix_is_parsed_off_the_family() {
    if !have_fonts() {
      return;
    }
    let contours =
      text_to_polygons("H", 10.0, "sans-serif:style=Bold", "left", "baseline")
        .unwrap();
    assert!(!contours.is_empty());
  }
}
