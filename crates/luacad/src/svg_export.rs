//! Export a 2D model as SVG, laid out the way OpenSCAD writes it.
//!
//! Every contour of the model's area becomes one subpath of a single
//! `<path>`, in mm, with the y-axis flipped so the drawing shows the
//! orientation it has in the model. Holes are the contours that wind the
//! other way, so the outline reads the same under either fill rule.

use crate::export::{
  Dimension, clear_subtree_cache, describe_unsupported,
  geometries_unsupported_for_display, materialize_scad_cross_section,
  node_dimension,
};
use crate::geometry::CsgGeometry;
use crate::scad_export::ScadNode;
use std::fmt::Write as _;

/// Write the 2D model in `geometries` to `path` as SVG.
pub fn export_svg(
  geometries: &[CsgGeometry],
  path: &std::path::Path,
) -> Result<(), String> {
  let svg = svg_from_geometries(geometries)?;
  std::fs::write(path, svg)
    .map_err(|e| format!("Failed to write {}: {e}", path.display()))
}

/// The SVG document for the 2D model in `geometries`.
///
/// Like OpenSCAD, every returned shape is drawn as part of one area: shapes
/// that overlap are merged into a single outline.
pub fn svg_from_geometries(
  geometries: &[CsgGeometry],
) -> Result<String, String> {
  let nodes: Vec<ScadNode> =
    geometries.iter().filter_map(|g| g.scad.clone()).collect();
  if nodes.is_empty() {
    return Err("No geometry to export".to_string());
  }

  if nodes.iter().any(|n| node_dimension(n) == Dimension::Three) {
    return Err(
      "SVG export needs a 2D model, but this one contains a 3D solid.\n\
       Flatten it with projection() first."
        .to_string(),
    );
  }

  let blockers = geometries_unsupported_for_display(geometries);
  if !blockers.is_empty() {
    return Err(describe_unsupported(&blockers));
  }

  let outlines =
    materialize_scad_cross_section(&ScadNode::Union(nodes)).outlines();
  clear_subtree_cache();

  if outlines.is_empty() {
    return Err("No geometry to export".to_string());
  }
  Ok(svg_document(&outlines))
}

/// Serialize closed outlines, in mm with y pointing up, as an SVG document.
///
/// The format follows OpenSCAD's SVG export point for point, so a file
/// written by either one diffs cleanly against the other.
pub fn svg_document(outlines: &[Vec<[f64; 2]>]) -> String {
  let mut min = [f64::INFINITY; 2];
  let mut max = [f64::NEG_INFINITY; 2];
  for point in outlines.iter().flatten() {
    for axis in 0..2 {
      min[axis] = min[axis].min(point[axis]);
      max[axis] = max[axis].max(point[axis]);
    }
  }
  if min[0] > max[0] {
    min = [0.0; 2];
    max = [0.0; 2];
  }

  // At least a millimetre of margin on every side, on whole millimetres, so
  // the stroke along the outermost edges is not clipped.
  let lo = min.map(|v| v.ceil() as i64 - 1);
  let hi = max.map(|v| v.floor() as i64 + 1);
  let width = hi[0] - lo[0];
  let height = hi[1] - lo[1];

  let mut svg = String::new();
  svg.push_str("<?xml version=\"1.0\" standalone=\"no\"?>\n");
  svg.push_str(
    "<!DOCTYPE svg PUBLIC \"-//W3C//DTD SVG 1.1//EN\" \
     \"http://www.w3.org/Graphics/SVG/1.1/DTD/svg11.dtd\">\n",
  );
  let _ = writeln!(
    svg,
    "<svg width=\"{width}mm\" height=\"{height}mm\" \
     viewBox=\"{} {} {width} {height}\" \
     xmlns=\"http://www.w3.org/2000/svg\" version=\"1.1\">",
    lo[0], -hi[1],
  );
  svg.push_str("<title>LuaCAD Model</title>\n");
  svg.push_str("<path d=\"\n");
  for outline in outlines {
    let Some((first, rest)) = outline.split_first() else {
      continue;
    };
    let _ = write!(svg, "M {},{}", fmt_g(first[0]), fmt_g(-first[1]));
    for (i, p) in rest.iter().enumerate() {
      let _ = write!(svg, " L {},{}", fmt_g(p[0]), fmt_g(-p[1]));
      // OpenSCAD breaks the line after every sixth point.
      if (i + 1) % 6 == 5 {
        svg.push('\n');
      }
    }
    svg.push_str(" z\n");
  }
  svg.push_str("\" stroke=\"black\" fill=\"none\" stroke-width=\"0.35\"/>\n");
  svg.push_str("</svg>\n");
  svg
}

/// Format `v` like C's `%g` at its default six significant digits, which is
/// how OpenSCAD prints coordinates: `10`, `2.59808`, `1e-07`, `1.23457e+06`.
fn fmt_g(v: f64) -> String {
  const PRECISION: i32 = 6;
  if v == 0.0 {
    return if v.is_sign_negative() { "-0" } else { "0" }.to_string();
  }
  if !v.is_finite() {
    return v.to_string();
  }

  // The exponent after rounding to the precision, so 999999.7 counts as
  // 1e+06 rather than as a six-digit integer.
  let sci = format!("{:.*e}", (PRECISION - 1) as usize, v);
  let (mantissa, exp) = sci.split_once('e').unwrap_or((&sci, "0"));
  let exp: i32 = exp.parse().unwrap_or(0);

  if (-4..PRECISION).contains(&exp) {
    let decimals = (PRECISION - 1 - exp).max(0) as usize;
    trim_fraction(&format!("{v:.decimals$}")).to_string()
  } else {
    let sign = if exp < 0 { '-' } else { '+' };
    format!("{}e{sign}{:02}", trim_fraction(mantissa), exp.abs())
  }
}

/// Drop trailing zeros after the decimal point, and the point if nothing is
/// left after it.
fn trim_fraction(s: &str) -> &str {
  if s.contains('.') {
    s.trim_end_matches('0').trim_end_matches('.')
  } else {
    s
  }
}

#[cfg(test)]
mod tests {
  use super::*;

  #[test]
  fn numbers_print_like_printf_g() {
    let cases = [
      (0.0, "0"),
      (-0.0, "-0"),
      (10.0, "10"),
      (-2.598_076_211, "-2.59808"),
      (0.5, "0.5"),
      (1e-7, "1e-07"),
      (0.0001, "0.0001"),
      (0.000_012_345_67, "1.23457e-05"),
      (123_456.0, "123456"),
      (999_999.7, "1e+06"),
      (1_234_567.0, "1.23457e+06"),
      (-1_234_567.0, "-1.23457e+06"),
    ];
    for (value, expected) in cases {
      assert_eq!(fmt_g(value), expected, "formatting {value}");
    }
  }

  /// The document OpenSCAD 2026.03 writes for
  /// `difference() { square([20, 10]); translate([5, 3]) square(2); }`
  /// and `translate([30, 0]) circle(3, $fn = 6)`, with its vertices in the
  /// order OpenSCAD lists them.
  #[test]
  fn matches_openscad_byte_for_byte() {
    let h = 2.598_076_211_353_316;
    let outlines = vec![
      vec![[20.0, 10.0], [0.0, 10.0], [0.0, 0.0], [20.0, 0.0]],
      vec![[5.0, 5.0], [7.0, 5.0], [7.0, 3.0], [5.0, 3.0]],
      vec![
        [33.0, 0.0],
        [31.5, h],
        [28.5, h],
        [27.0, 0.0],
        [28.5, -h],
        [31.5, -h],
      ],
    ];
    let expected = r#"<?xml version="1.0" standalone="no"?>
<!DOCTYPE svg PUBLIC "-//W3C//DTD SVG 1.1//EN" "http://www.w3.org/Graphics/SVG/1.1/DTD/svg11.dtd">
<svg width="35mm" height="14mm" viewBox="-1 -11 35 14" xmlns="http://www.w3.org/2000/svg" version="1.1">
<title>LuaCAD Model</title>
<path d="
M 20,-10 L 0,-10 L 0,-0 L 20,-0 z
M 5,-5 L 7,-5 L 7,-3 L 5,-3 z
M 33,-0 L 31.5,-2.59808 L 28.5,-2.59808 L 27,-0 L 28.5,2.59808 L 31.5,2.59808
 z
" stroke="black" fill="none" stroke-width="0.35"/>
</svg>
"#;
    assert_eq!(svg_document(&outlines), expected);
  }

  /// OpenSCAD's view box, for bounds that do and do not fall on whole
  /// millimetres.
  #[test]
  fn view_box_pads_to_whole_millimetres() {
    let square = |x0: f64, y0: f64, x1: f64, y1: f64| {
      vec![vec![[x0, y0], [x1, y0], [x1, y1], [x0, y1]]]
    };
    let view_box = |outlines: Vec<Vec<[f64; 2]>>| {
      let svg = svg_document(&outlines);
      let start = svg.find("viewBox=\"").unwrap() + 9;
      let end = start + svg[start..].find('"').unwrap();
      svg[start..end].to_string()
    };
    assert_eq!(view_box(square(0.5, 0.5, 10.5, 10.5)), "0 -11 11 11");
    assert_eq!(view_box(square(-0.5, -0.5, 9.7, 9.7)), "-1 -10 11 11");
    assert_eq!(view_box(square(-3.3, -7.7, -3.2, -7.6)), "-4 7 1 1");
    assert_eq!(view_box(square(0.0, 0.0, 1e-7, 1e-7)), "-1 -1 2 2");
    assert_eq!(
      view_box(square(1_234_567.0, 0.0, 1_234_568.0, 1.0)),
      "1234566 -2 3 3"
    );
  }
}
