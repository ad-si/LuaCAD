//! `text()` — turn a string into 2D glyph outlines (contours). Fonts live in a
//! shared [`fontdb`] database. Hosts register OS fonts
//! ([`register_system_fonts`], native) or raw font bytes
//! ([`register_font_data`]) so `text(font="…")` can find a face. Outlines come
//! from `ttf-parser`; Bézier segments are flattened to line segments.
//!
//! LuaCAD deviation from upstream OpenRSCAD: upstream also bundles the twelve
//! Liberation faces OpenSCAD ships and always loads them, so glyphs match
//! OpenSCAD byte-for-byte even with no fonts installed. LuaCAD drops the bundle
//! (4 MB of vendored TTFs). Its own `text()` in `luacad::text_render` resolves
//! faces through this same database ([`with_font_face`]), so both paths see
//! the same fonts; neither has a fallback when nothing is registered. The web
//! playground registers the fonts it serves with [`register_font_data`].
//!
//! The result is a set of contours (outer boundaries and holes) that become a
//! `Node::Polygon`; even-odd triangulation in `openrscad-geom` turns them into a
//! filled 2D region (with holes) that can be rendered or extruded.
//!
//! The database is a process-wide singleton so the parts that can't thread host
//! config through (the evaluator's `text()` handler) still see registered fonts.
//! It starts empty, so system fonts appear only once a host opts in.

use std::sync::{OnceLock, RwLock};
use ttf_parser::Face;

use fontdb::{Database, Family, Query, Stretch, Style, Weight};

/// The family used when `font=` is empty or the requested family isn't found.
/// Kept as OpenSCAD's default name; with no Liberation installed the query
/// falls through to whatever the database resolves as sans-serif.
const DEFAULT_FAMILY: &str = "Liberation Sans";

/// The process-wide font database. Starts empty — see the module docs.
fn db() -> &'static RwLock<Database> {
    static DB: OnceLock<RwLock<Database>> = OnceLock::new();
    DB.get_or_init(|| {
        let mut db = Database::new();
        // Empty `font=` maps to the sans-serif default; make that Liberation Sans
        // when it is installed.
        db.set_sans_serif_family(DEFAULT_FAMILY);
        RwLock::new(db)
    })
}

/// Load the operating system's installed fonts into the shared database so
/// `text(font="…")` and [`font_completions`] can use them. Native only (the
/// browser has no filesystem — see [`register_font_data`]). Idempotent: the
/// first call scans, later calls are no-ops. Hosts that want reproducible,
/// machine-independent output (e.g. the geometry oracle) simply never call it.
pub fn register_system_fonts() {
    // Filesystem font loading is native-only (the `fs` fontdb feature); on wasm
    // this is a no-op — the browser supplies fonts via [`register_font_data`].
    #[cfg(not(target_arch = "wasm32"))]
    {
        use std::sync::atomic::{AtomicBool, Ordering};
        static LOADED: AtomicBool = AtomicBool::new(false);
        if LOADED.swap(true, Ordering::SeqCst) {
            return;
        }
        if let Ok(mut db) = db().write() {
            db.load_system_fonts();
        }
    }
}

/// Register a font from raw file bytes (a `.ttf`/`.otf`/`.ttc`), making all of
/// its faces available to `text(font="…")` and [`font_completions`]. This is how
/// the browser supplies fonts obtained via the Local Font Access API. Identical
/// files passed more than once are loaded only once. Returns the number of faces
/// newly added.
pub fn register_font_data(bytes: Vec<u8>) -> usize {
    // Dedup identical files: the browser hands us one blob per *face*, but a
    // collection (`.ttc`) yields the same bytes for every face it contains, and
    // the same model may be re-rendered many times. A content hash keeps us from
    // reloading (and re-parsing) the same file over and over.
    static SEEN: OnceLock<RwLock<rustc_hash::FxHashSet<u64>>> = OnceLock::new();
    let seen = SEEN.get_or_init(|| RwLock::new(rustc_hash::FxHashSet::default()));
    let hash = fnv1a(&bytes);
    if let Ok(mut s) = seen.write() {
        if !s.insert(hash) {
            return 0;
        }
    }
    let Ok(mut db) = db().write() else {
        return 0;
    };
    let before = db.len();
    db.load_font_data(bytes);
    db.len().saturating_sub(before)
}

/// FNV-1a hash of a byte slice, for cheap file dedup in [`register_font_data`].
fn fnv1a(bytes: &[u8]) -> u64 {
    let mut h: u64 = 0xcbf29ce484222325;
    for &b in bytes {
        h ^= b as u64;
        h = h.wrapping_mul(0x100000001b3);
    }
    h
}

/// Parse an OpenSCAD `font` string (`"Family"` or `"Family:style=Style"`) into a
/// family name and the weight/slant the style requests. An empty family means
/// the default (Liberation Sans). Matching is case-insensitive; the style's
/// spaces are ignored, and `bold`/`italic` may appear in either order.
fn parse_font(font: &str) -> (String, Weight, Style) {
    let (family_part, attrs) = font.split_once(':').unwrap_or((font, ""));
    let family = family_part.trim().to_string();
    let style = attrs
        .split(':')
        .find_map(|a| a.trim().strip_prefix("style="))
        .map(|s| s.trim().to_ascii_lowercase().replace(' ', ""))
        .unwrap_or_default();
    let weight = if style.contains("bold") {
        Weight::BOLD
    } else {
        Weight::NORMAL
    };
    let slant = if style.contains("italic") {
        Style::Italic
    } else if style.contains("oblique") {
        Style::Oblique
    } else {
        Style::Normal
    };
    (family, weight, slant)
}

/// Resolve a `font` string against the shared database and run `f` with the
/// matched [`Face`] and whether the requested *family* exists. An unknown family
/// falls back to the sans-serif default and reports `false` so the caller can
/// warn; an unavailable *style* within a known family silently uses the closest
/// face fontdb offers.
///
/// LuaCAD deviation from upstream OpenRSCAD: upstream always has its bundled
/// Liberation faces to fall back on, so it returns `T` and panics if resolution
/// somehow fails. LuaCAD bundles no fonts (see the module docs), so a machine
/// with none installed is an ordinary outcome and resolution returns `None` —
/// callers report it instead of aborting the process.
fn with_face<T>(font: &str, f: impl FnOnce(&Face, bool) -> T) -> Option<T> {
    let (family, weight, slant) = parse_font(font);
    let db = db().read().expect("font db lock");

    let requested = if family.is_empty() {
        DEFAULT_FAMILY
    } else {
        &family
    };
    let query = |fam: &str| {
        db.query(&Query {
            families: &[Family::Name(fam)],
            weight,
            stretch: Stretch::Normal,
            style: slant,
        })
    };
    let installed = |fam: &str| {
        db.faces().any(|fi| {
            fi.families
                .iter()
                .any(|(name, _)| name.eq_ignore_ascii_case(fam))
        })
    };
    let substitutes = substitutes(requested);
    let known =
        family.is_empty() || installed(requested) || substitutes.iter().any(|&fam| installed(fam));

    // In preference order, ending with any installed face at all so a model
    // with `text()` still renders on a machine whose fonts are all unfamiliar.
    // Among those last resorts, faces with Latin letters come first: a font
    // list commonly starts with symbol or script-only faces (macOS's
    // ".Al Bayan PUA"), which would turn ASCII text into nothing.
    // A candidate is skipped when `ttf-parser` cannot read it: a font database
    // holds faces with no outlines to give — macOS ships the bitmap-only
    // "GB18030 Bitmap", for one — and stopping at the first of those would
    // leave `text()` with no geometry while usable faces sit right behind it.
    let latin = db.faces().map(|fi| fi.id).filter(|&id| has_latin(&db, id));
    let mut candidates = query(requested)
        .into_iter()
        .chain(substitutes.iter().filter_map(|&fam| query(fam)))
        .chain(query(DEFAULT_FAMILY))
        .chain(latin)
        .chain(db.faces().map(|fi| fi.id));
    let id = candidates.find(|&id| parses(&db, id))?;

    db.with_face_data(id, |data, index| {
        let face = Face::parse(data, index).ok()?;
        Some(f(&face, known))
    })
    .flatten()
}

/// Whether the face `id` is one `ttf-parser` can read. Parsing is header-only
/// and the data is memory-mapped, so this is cheap enough to run over
/// candidates until one sticks.
fn parses(db: &Database, id: fontdb::ID) -> bool {
    db.with_face_data(id, |data, index| Face::parse(data, index).is_ok())
        .unwrap_or(false)
}

/// Whether the face `id` has outlines for the basic Latin letters.
fn has_latin(db: &Database, id: fontdb::ID) -> bool {
    db.with_face_data(id, |data, index| {
        Face::parse(data, index)
            .is_ok_and(|f| f.glyph_index('A').is_some() && f.glyph_index('a').is_some())
    })
    .unwrap_or(false)
}

/// The families that stand in for `name` when it is not installed, best
/// first, the way fontconfig substitutes them on Linux:
///
/// - The generic names (`sans-serif`, `serif`, `monospace`) are not a family
///   any font file is named after; fontconfig maps them to a default face.
/// - Liberation was drawn metric-compatible with Arial, Times New Roman and
///   Courier New, which is why OpenSCAD on Linux renders `font="Arial"`
///   without Arial installed, and without a warning.
fn substitutes(name: &str) -> &'static [&'static str] {
    match name.to_ascii_lowercase().as_str() {
        "sans-serif" | "sans" => &["Liberation Sans", "Arial", "Helvetica", "DejaVu Sans"],
        "serif" => &[
            "Liberation Serif",
            "Times New Roman",
            "Times",
            "DejaVu Serif",
        ],
        "monospace" | "mono" => &[
            "Liberation Mono",
            "Courier New",
            "Menlo",
            "DejaVu Sans Mono",
        ],
        "arial" | "helvetica" => &["Liberation Sans", "Arial", "Helvetica"],
        "times new roman" | "times" => &["Liberation Serif", "Times New Roman", "Times"],
        "courier new" | "courier" => &["Liberation Mono", "Courier New", "Courier"],
        _ => &[],
    }
}

/// Run `f` with the face `font` (an OpenSCAD `"Family:style=Style"` string)
/// resolves to in the shared database, and whether the requested family is
/// the one that was found. `None` means no usable font is registered at all.
///
/// This is the resolver both `text()` implementations share — the evaluator's
/// and LuaCAD's own `luacad::text_render` — so they pick the same face and
/// see the same fonts, including those a host registered with
/// [`register_font_data`].
pub fn with_font_face<T>(font: &str, f: impl FnOnce(&Face, bool) -> T) -> Option<T> {
    with_face(font, f)
}

/// The coarse OpenSCAD `:style=` bucket for a fontdb face, chosen so a value from
/// [`font_completions`] resolves back (via [`with_face`]) to the same bucket.
fn style_label(weight: Weight, style: Style) -> &'static str {
    let bold = weight.0 >= Weight::BOLD.0;
    let italic = !matches!(style, Style::Normal);
    match (bold, italic) {
        (true, true) => "Bold Italic",
        (true, false) => "Bold",
        (false, true) => "Italic",
        (false, false) => "Regular",
    }
}

/// One `font=` value offered for editor autocompletion — see
/// [`font_completions`].
pub struct FontCompletion {
    /// The string to insert between the quotes, e.g. `Liberation Sans` or
    /// `Liberation Sans:style=Bold`.
    pub value: String,
    /// Human-readable family + style, e.g. `Liberation Sans — Bold`.
    pub detail: String,
}

/// The `font=` values to offer as editor autocompletions: every face currently
/// in the shared database (bundled Liberation plus any [`register_system_fonts`]
/// / [`register_font_data`] additions), as the `Family` string (for the regular
/// style) or the `Family:style=Style` string OpenSCAD uses. Deduped by
/// family+style bucket and sorted for stable ordering.
pub fn font_completions() -> Vec<FontCompletion> {
    let db = db().read().expect("font db lock");
    let mut seen = std::collections::HashSet::new();
    let mut out = Vec::new();
    for fi in db.faces() {
        let Some((family, _)) = fi.families.first() else {
            continue;
        };
        let style = style_label(fi.weight, fi.style);
        if !seen.insert((family.to_ascii_lowercase(), style)) {
            continue;
        }
        let value = if style == "Regular" {
            family.clone()
        } else {
            format!("{family}:style={style}")
        };
        out.push(FontCompletion {
            value,
            detail: format!("{family} — {style}"),
        });
    }
    out.sort_by(|a, b| a.value.cmp(&b.value));
    out
}

/// Parameters for a `text()` call, minus the font (resolved by [`render_text`]).
pub struct TextParams<'a> {
    pub text: &'a str,
    pub size: f64,
    pub halign: &'a str,
    pub valign: &'a str,
    pub spacing: f64,
    pub direction: &'a str,
    /// Segments per Bézier curve (from `$fn`, clamped).
    pub segments: usize,
}

/// Glyph contours plus whether the requested family was the one used: the
/// points, the contour index lists, and `known`.
pub type TextContours = (Vec<[f64; 2]>, Vec<Vec<u32>>, bool);

/// Build the glyph contours for `text(font=…, …)` as `(points, paths, known)`.
/// `known` is whether the requested family exists (see [`with_face`]); `false`
/// means the caller should warn that it fell back to another family. `None`
/// means no font could be resolved at all — nothing is installed.
pub fn render_text(font: &str, params: &TextParams) -> Option<TextContours> {
    with_face(font, |face, known| {
        let (points, paths) = text_contours(&TextOpts {
            text: params.text,
            face,
            size: params.size,
            halign: params.halign,
            valign: params.valign,
            spacing: params.spacing,
            direction: params.direction,
            segments: params.segments,
        });
        (points, paths, known)
    })
}

/// Parameters for [`text_contours`]: a [`TextParams`] plus the resolved face.
struct TextOpts<'a> {
    text: &'a str,
    /// The resolved font face.
    face: &'a Face<'a>,
    size: f64,
    halign: &'a str,
    valign: &'a str,
    spacing: f64,
    direction: &'a str,
    /// Segments per Bézier curve (from `$fn`, clamped).
    segments: usize,
}

/// Flattens a glyph's outline into contours (in font units).
struct Outliner {
    contours: Vec<Vec<[f64; 2]>>,
    cur: Vec<[f64; 2]>,
    last: [f64; 2],
    seg: usize,
}

impl Outliner {
    fn new(seg: usize) -> Self {
        Outliner {
            contours: Vec::new(),
            cur: Vec::new(),
            last: [0.0, 0.0],
            seg: seg.max(1),
        }
    }
    fn flush(&mut self) {
        if self.cur.len() >= 2 {
            self.contours.push(std::mem::take(&mut self.cur));
        } else {
            self.cur.clear();
        }
    }
}

impl ttf_parser::OutlineBuilder for Outliner {
    fn move_to(&mut self, x: f32, y: f32) {
        self.flush();
        self.last = [x as f64, y as f64];
        self.cur.push(self.last);
    }
    fn line_to(&mut self, x: f32, y: f32) {
        self.last = [x as f64, y as f64];
        self.cur.push(self.last);
    }
    fn quad_to(&mut self, x1: f32, y1: f32, x: f32, y: f32) {
        let (p0, c, p1) = (self.last, [x1 as f64, y1 as f64], [x as f64, y as f64]);
        for i in 1..=self.seg {
            let t = i as f64 / self.seg as f64;
            let u = 1.0 - t;
            self.cur.push([
                u * u * p0[0] + 2.0 * u * t * c[0] + t * t * p1[0],
                u * u * p0[1] + 2.0 * u * t * c[1] + t * t * p1[1],
            ]);
        }
        self.last = p1;
    }
    fn curve_to(&mut self, x1: f32, y1: f32, x2: f32, y2: f32, x: f32, y: f32) {
        let (p0, c1, c2, p1) = (
            self.last,
            [x1 as f64, y1 as f64],
            [x2 as f64, y2 as f64],
            [x as f64, y as f64],
        );
        for i in 1..=self.seg {
            let t = i as f64 / self.seg as f64;
            let u = 1.0 - t;
            let (a, b, cc, d) = (u * u * u, 3.0 * u * u * t, 3.0 * u * t * t, t * t * t);
            self.cur.push([
                a * p0[0] + b * c1[0] + cc * c2[0] + d * p1[0],
                a * p0[1] + b * c1[1] + cc * c2[1] + d * p1[1],
            ]);
        }
        self.last = p1;
    }
    fn close(&mut self) {
        self.flush();
    }
}

/// Build the glyph contours for `opts` as `(points, paths)` suitable for a
/// `Node::Polygon`. Coordinates are in mm; the baseline is at y=0 for
/// `valign="baseline"`.
fn text_contours(opts: &TextOpts) -> (Vec<[f64; 2]>, Vec<Vec<u32>>) {
    let face = opts.face;
    let upem = face.units_per_em() as f64;
    if upem <= 0.0 {
        return (Vec::new(), Vec::new());
    }
    // OpenSCAD renders glyphs 100/72 larger than the nominal `size` (a FreeType
    // 72-DPI vs 100-unit-per-point convention); match it so text is the same
    // size as OpenSCAD's.
    let scale = opts.size / upem * (100.0 / 72.0);

    let chars: Vec<char> = opts.text.chars().collect();
    let advance = |c: char| -> f64 {
        face.glyph_index(c)
            .and_then(|g| face.glyph_hor_advance(g))
            .map(|a| a as f64 * scale * opts.spacing)
            .unwrap_or(0.0)
    };
    let widths: Vec<f64> = chars.iter().map(|&c| advance(c)).collect();
    let total: f64 = widths.iter().sum();

    let x0 = match opts.halign {
        "center" => -total / 2.0,
        "right" => -total,
        _ => 0.0,
    };

    // Right-to-left just reverses the placement order.
    let rtl = opts.direction == "rtl";
    let order: Vec<usize> = if rtl {
        (0..chars.len()).rev().collect()
    } else {
        (0..chars.len()).collect()
    };

    let mut points: Vec<[f64; 2]> = Vec::new();
    let mut paths: Vec<Vec<u32>> = Vec::new();
    let mut pen_x = x0;

    for &i in &order {
        let c = chars[i];
        if let Some(gid) = face.glyph_index(c) {
            let mut o = Outliner::new(opts.segments);
            if face.outline_glyph(gid, &mut o).is_some() {
                o.flush();
                for contour in &o.contours {
                    if contour.len() < 3 {
                        continue;
                    }
                    let start = points.len() as u32;
                    for p in contour {
                        points.push([p[0] * scale + pen_x, p[1] * scale]);
                    }
                    paths.push((start..points.len() as u32).collect());
                }
            }
        }
        pen_x += widths[i];
    }

    // LuaCAD deviation from upstream OpenRSCAD, which aligns on the font's
    // ascender and descender: OpenSCAD aligns vertically on the ink, so
    // `valign="top"` puts the highest point of the glyphs at zero.
    let (low, high) = points
        .iter()
        .fold((f64::INFINITY, f64::NEG_INFINITY), |(lo, hi), p| {
            (lo.min(p[1]), hi.max(p[1]))
        });
    let y0 = if low > high {
        0.0 // only whitespace: nothing to align
    } else {
        match opts.valign {
            "top" => -high,
            "bottom" => -low,
            "center" => -(low + high) / 2.0,
            _ => 0.0, // baseline
        }
    };
    if y0 != 0.0 {
        for p in &mut points {
            p[1] += y0;
        }
    }
    (points, paths)
}

#[cfg(test)]
mod tests {
    use super::*;

    // LuaCAD deviation from upstream OpenRSCAD: upstream seeds the database with
    // twelve bundled Liberation faces, so its tests assert on that exact family
    // and are deterministic. LuaCAD drops the bundle (see the module docs), so
    // these tests register whatever the machine has installed and assert on
    // resolution *behavior* rather than on a specific family. They skip when no
    // fonts are installed at all.

    /// Horizontal advance of `c` in the face `font` resolves to.
    fn advance(font: &str, c: char) -> u16 {
        with_face(font, |f, _| {
            f.glyph_index(c)
                .and_then(|g| f.glyph_hor_advance(g))
                .unwrap_or(0)
        })
        .unwrap_or(0)
    }

    /// Whether the requested family exists in the database.
    fn known(font: &str) -> bool {
        with_face(font, |_, k| k).unwrap_or(false)
    }

    /// Every `font=` completion the machine offers, after loading system fonts.
    fn installed() -> Vec<FontCompletion> {
        register_system_fonts();
        font_completions()
    }

    /// A family name with no `:style=` suffix, or `None` when nothing is
    /// installed.
    fn any_family() -> Option<String> {
        installed()
            .into_iter()
            .map(|c| c.value)
            .find(|v| !v.contains(":style="))
    }

    /// The first installed family that has a Latin 'M' at all, or `None`.
    /// Plenty do not: macOS alone ships private-use faces (".Al Bayan PUA")
    /// and script-only ones, and its font list starts with them.
    fn latin_family() -> Option<String> {
        installed()
            .into_iter()
            .map(|c| c.value)
            .filter(|v| !v.contains(":style="))
            .find(|v| with_face(v, |f, _| f.glyph_index('M').is_some()).unwrap_or(false))
    }

    #[test]
    fn resolve_font_selects_family_and_reports_unknown() {
        let Some(family) = any_family() else {
            eprintln!("skipped: no fonts installed");
            return;
        };
        // An installed family resolves and reports availability.
        assert!(known(&family), "{family} should be known");
        // An unknown one still yields a usable face but reports `false`, so the
        // caller can warn.
        assert!(!known("No Such Family 4Q7X"));
        // An empty `font=` means the sans-serif default, which always resolves.
        assert!(known(""), "the default family should resolve");
        // The face a family resolves to is a usable one: where the glyph is
        // there, so is its advance.
        let Some(latin) = latin_family() else {
            eprintln!("skipped: no family with Latin glyphs installed");
            return;
        };
        assert!(
            advance(&latin, 'M') > 0,
            "{latin} should advance past its 'M'"
        );
    }

    #[test]
    fn resolve_font_style_matching_is_case_and_space_insensitive() {
        // Find a family that has a non-regular style installed; that is the only
        // way to prove the `:style=` suffix is matched rather than ignored.
        let Some(styled) = installed()
            .into_iter()
            .map(|c| c.value)
            .find(|v| v.contains(":style="))
        else {
            eprintln!("skipped: no styled faces installed");
            return;
        };
        let (family, style) = styled.split_once(":style=").expect("has a style");
        let spelled = format!("{family}:style={style}");
        let mangled = format!("{family}:style={}", style.to_lowercase().replace(' ', ""));
        assert_eq!(
            advance(&spelled, 'A'),
            advance(&mangled, 'A'),
            "case and spacing in a style name must not matter"
        );
        assert!(known(&mangled), "{mangled} should resolve");
    }

    #[test]
    fn register_font_data_dedups_identical_files() {
        // The browser hands us one blob per face, so a collection (or a
        // re-render) re-sends the same bytes; the content-hash guard must load a
        // given file at most once. Any real font file on the machine will do.
        register_system_fonts();
        let path = {
            let db = db().read().expect("font db lock");
            let found = db.faces().find_map(|f| match &f.source {
                fontdb::Source::File(p) => Some(p.clone()),
                _ => None,
            });
            found
        };
        let Some(path) = path else {
            eprintln!("skipped: no font files installed");
            return;
        };
        let Ok(bytes) = std::fs::read(&path) else {
            eprintln!("skipped: cannot read {}", path.display());
            return;
        };
        let _ = register_font_data(bytes.clone());
        assert_eq!(
            register_font_data(bytes),
            0,
            "an identical file must not be reloaded"
        );
    }

    #[test]
    fn font_completions_round_trip_to_known_families() {
        let values: Vec<String> = installed().into_iter().map(|c| c.value).collect();
        if values.is_empty() {
            eprintln!("skipped: no fonts installed");
            return;
        }
        // Every completion value names a family the resolver can actually find.
        assert!(
            values.iter().all(|v| known(v)),
            "a completion that does not resolve: {:?}",
            values.iter().find(|v| !known(v))
        );
    }
}
