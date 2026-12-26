//! The [`FontDb`]: the bundled fonts, optionally the host's, and fonts a disc registers, with
//! caches
//! for faces and glyph bitmaps. By default only the bundled set is used, so output does not depend
//! on the host.

use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use super::face::FaceModel;
use super::names::FaceNames;
use super::outline::glyph_contours;
use super::raster::{fits_bitmap, rasterize, GlyphRaster};
use super::sfnt::{face_count, FontError, Tables};
use super::system::system_font_files;

/// An advance in whole pixels, rounded like FreeType's and a JDK's.
pub fn advance_px(adv_units: u16, size: i32, upem: u32) -> i32 {
    scaled_px(i32::from(adv_units), size, upem)
}

/// How a line of text is spaced, in pixels.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct LinePx {
    /// Above the baseline.
    pub ascent: i32,
    /// Below the baseline, positive.
    pub descent: i32,
    /// Between the lines; negative where rounding up the others took too much.
    pub leading: i32,
}

impl LinePx {
    /// From one baseline to the next.
    pub fn height(&self) -> i32 {
        self.ascent + self.descent + self.leading
    }
}

/// A font-unit metric in pixels, rounded up after FreeType's 26.6 step.
fn scaled_up_px(units: i32, size: i32, upem: u32) -> i32 {
    let fixed = round_div(i64::from(units) * i64::from(size) * 64, i64::from(upem));
    fixed.div_euclid(64) as i32 + i32::from(fixed.rem_euclid(64) != 0)
}

/// A font-unit metric in pixels, rounded to nearest.
pub fn scaled_px(units: i32, size: i32, upem: u32) -> i32 {
    round_div(units as i64 * size as i64, upem as i64) as i32
}

fn round_div(num: i64, den: i64) -> i64 {
    if num >= 0 {
        (num + den / 2) / den
    } else {
        -((-num + den / 2) / den)
    }
}

/// The bundled fonts in order of precedence; the first is the default.
const BUNDLED: [(&str, &[u8]); 4] = [
    (
        "LiberationSans-Regular.ttf",
        include_bytes!("../../fonts/LiberationSans-Regular.ttf"),
    ),
    (
        "LiberationSans-Bold.ttf",
        include_bytes!("../../fonts/LiberationSans-Bold.ttf"),
    ),
    (
        "LiberationSerif-Regular.ttf",
        include_bytes!("../../fonts/LiberationSerif-Regular.ttf"),
    ),
    (
        "LiberationMono-Regular.ttf",
        include_bytes!("../../fonts/LiberationMono-Regular.ttf"),
    ),
];

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
enum Source {
    Bundled(usize),
    System(PathBuf),
}

/// A face that lookups by name can find.
struct Entry {
    names: FaceNames,
    source: Source,
    /// The face's position in a collection.
    index: usize,
}

#[derive(Default)]
pub struct FontDb {
    entries: Vec<Entry>,
    system_enabled: bool,
    system_scanned: bool,
    models: HashMap<(Source, usize), Arc<FaceModel>>,
    /// Faces from caller-supplied files.
    registered: Vec<Arc<FaceModel>>,
    /// The next [`FaceModel::id`].
    face_seq: usize,
    /// By face id, size and character; `None` for glyphs that fail to load.
    rasters: HashMap<(usize, i32, u32), Option<GlyphRaster>>,
}

impl FontDb {
    /// A database of the bundled fonts alone.
    pub fn new() -> FontDb {
        let mut db = FontDb::default();
        for (i, (_, bytes)) in BUNDLED.iter().enumerate() {
            db.add_entries(bytes, &Source::Bundled(i));
        }
        db
    }

    /// Let the host's fonts take precedence over the bundled ones. They are
    /// scanned when a face is first looked up.
    pub fn enable_system_discovery(&mut self) {
        self.system_enabled = true;
    }

    fn add_entries(&mut self, file: &[u8], source: &Source) {
        for index in 0..face_count(file) {
            let Ok(tables) = Tables::read(file, index) else { continue };
            let names = FaceNames::read(&tables);
            if !names.family.is_empty() {
                self.entries.push(Entry { names, source: source.clone(), index });
            }
        }
    }

    fn scan_system(&mut self) {
        if self.system_scanned {
            return;
        }
        self.system_scanned = true;
        for path in system_font_files() {
            if let Ok(file) = fs::read(&path) {
                self.add_entries(&file, &Source::System(path));
            }
        }
    }

    /// Register a font file, taking the first face of a collection. Only the returned handle
    /// reaches
    /// the face; family and file lookups never find it. The same file gives the same face again.
    pub fn add_face(&mut self, file: Vec<u8>) -> Result<Arc<FaceModel>, FontError> {
        self.register(&Arc::new(file), 0)
    }

    /// Register a font file, taking the collection's face closest to a name and
    /// AWT style: the name counts first, then the style, then the order.
    pub fn add_closest_face(
        &mut self,
        file: Vec<u8>,
        name: &str,
        style: i32,
    ) -> Result<Arc<FaceModel>, FontError> {
        let distance = |index| {
            let tables = Tables::read(&file, index);
            tables.map_or((true, true), |t| FaceNames::read(&t).distance(name, style))
        };
        let mut order: Vec<usize> = (0..face_count(&file)).collect();
        order.sort_by_cached_key(|index| distance(*index));
        let file = Arc::new(file);
        let mut result = Err(FontError("the collection is empty".into()));
        for index in order {
            result = self.register(&file, index);
            if result.is_ok() {
                break;
            }
        }
        result
    }

    /// The face of `face`'s own file that a name and AWT style ask for.
    pub fn sibling(&mut self, face: &FaceModel, name: &str, style: i32) -> Option<Arc<FaceModel>> {
        let file = face.file();
        let index = (0..face_count(file)).find(|index| {
            let tables = Tables::read(file, *index);
            tables.is_ok_and(|t| FaceNames::read(&t).answers_to(name, style))
        })?;
        self.register(file, index).ok()
    }

    fn register(&mut self, file: &Arc<Vec<u8>>, index: usize) -> Result<Arc<FaceModel>, FontError> {
        let same_file = self.registered.iter().filter(|face| face.file() == file);
        let mut file = file;
        for face in same_file {
            if face.index == index {
                return Ok(face.clone());
            }
            file = face.file();
        }
        let face = Arc::new(FaceModel::parse(file.clone(), index, self.face_seq)?);
        self.face_seq += 1;
        self.registered.push(face.clone());
        Ok(face)
    }

    fn model(&mut self, source: &Source, index: usize) -> Option<Arc<FaceModel>> {
        let key = (source.clone(), index);
        if let Some(model) = self.models.get(&key) {
            return Some(model.clone());
        }
        let file = match source {
            Source::Bundled(i) => BUNDLED[*i].1.to_vec(),
            Source::System(path) => fs::read(path).ok()?,
        };
        let model = Arc::new(FaceModel::parse(Arc::new(file), index, self.face_seq).ok()?);
        self.face_seq += 1;
        self.models.insert(key, model.clone());
        Some(model)
    }

    /// The face for a family and AWT style: the family's closest style, or the
    /// default face when there is no such family.
    pub fn face(&mut self, family: &str, style: i32) -> Arc<FaceModel> {
        if self.system_enabled {
            self.scan_system();
            if let Some(face) = self.find(family, style, true) {
                return face;
            }
        }
        self.find(family, style, false).unwrap_or_else(|| self.default_face())
    }

    fn find(&mut self, family: &str, style: i32, system: bool) -> Option<Arc<FaceModel>> {
        let style_name = style_name(style);
        let mut hits: Vec<&Entry> = self
            .entries
            .iter()
            .filter(|e| matches!(e.source, Source::System(_)) == system)
            .filter(|e| e.names.is_family(family))
            .collect();
        // Families with many weights have several faces per AWT style.
        hits.sort_by_key(|e| {
            let named = e.names.style.eq_ignore_ascii_case(style_name);
            (e.names.style_bits != style, !named)
        });
        let hits: Vec<_> = hits.into_iter().map(|e| (e.source.clone(), e.index)).collect();
        hits.iter().find_map(|(source, index)| self.model(source, *index))
    }

    /// A face by file: a bundled name, with or without `bundled/`, or a path.
    pub fn face_for_file(&mut self, name: &str) -> Option<Arc<FaceModel>> {
        let bare = name.strip_prefix("bundled/").unwrap_or(name);
        let bundled = BUNDLED.iter().position(|(key, _)| key.eq_ignore_ascii_case(bare));
        let source = match bundled {
            Some(i) => Source::Bundled(i),
            None => Source::System(Path::new(name).to_path_buf()),
        };
        self.model(&source, 0)
    }

    pub fn default_face(&mut self) -> Arc<FaceModel> {
        self.model(&Source::Bundled(0), 0).expect("the bundled Sans Regular parses")
    }

    /// The glyph's bitmap; `None` when the font lacks the character or its
    /// outline is malformed.
    pub fn glyph(&mut self, face: &FaceModel, size: i32, ch: char) -> Option<GlyphRaster> {
        let key = (face.id, size, u32::from(ch));
        if let Some(hit) = self.rasters.get(&key) {
            return hit.clone();
        }
        let raster = self.rasterize_uncached(face, size, ch);
        self.rasters.insert(key, raster.clone());
        raster
    }

    fn rasterize_uncached(&self, face: &FaceModel, size: i32, ch: char) -> Option<GlyphRaster> {
        let gid = face.glyph_for(ch)?;
        let advance = advance_px(face.advance_units(gid), size, face.upem);
        let contours = glyph_contours(face, gid, size).ok()?;
        fits_bitmap(&contours).then(|| rasterize(&contours, advance))
    }

    /// The character's advance; `None` when the font lacks it.
    pub fn advance(&self, face: &FaceModel, size: i32, ch: char) -> Option<i32> {
        let gid = face.glyph_for(ch)?;
        Some(advance_px(face.advance_units(gid), size, face.upem))
    }

    /// The string's advance; characters the font lacks add nothing.
    pub fn string_advance(&self, face: &FaceModel, size: i32, text: &str) -> i32 {
        text.chars()
            .map(|c| self.advance(face, size, c).unwrap_or(0))
            .sum()
    }

    /// The face's extent in pixels: above the baseline, below it, and between lines.
    pub fn line_px(&self, face: &FaceModel, size: i32) -> LinePx {
        let ascent = scaled_up_px(face.ascender, size, face.upem);
        let descent = scaled_up_px(-face.descender, size, face.upem);
        let height = scaled_px(face.ascender - face.descender + face.line_gap, size, face.upem);
        LinePx { ascent, descent, leading: height - ascent - descent }
    }

    /// The (family, style) pairs known so far: bundled first, then the host's once
    /// a lookup has scanned them.
    pub fn families(&self) -> Vec<(String, String)> {
        self.entries
            .iter()
            .map(|e| (e.names.family.clone(), e.names.style.clone()))
            .collect()
    }
}

fn style_name(style: i32) -> &'static str {
    match style & 3 {
        1 => "Bold",
        2 => "Italic",
        3 => "Bold Italic",
        _ => "Regular",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_bundled_set_enumerates() {
        let db = FontDb::new();
        let fams = db.families();
        assert!(fams.contains(&(
            "Liberation Sans".to_string(),
            "Regular".to_string()
        )));
        assert!(fams.contains(&(
            "Liberation Sans".to_string(),
            "Bold".to_string()
        )));
        assert!(fams.contains(&("Liberation Serif".to_string(), "Regular".to_string())));
        assert!(fams.contains(&("Liberation Mono".to_string(), "Regular".to_string())));
    }

    #[test]
    fn face_resolution_and_fallback() {
        let mut db = FontDb::new();
        let f = db.face("Liberation Sans", 0);
        assert_eq!(f.family(), "Liberation Sans");
        assert_eq!(f.style(), "Regular");
        let b = db.face("liberation sans", 1);
        assert_eq!(b.style(), "Bold", "case-insensitive family + the bold bit");
        let d = db.face("Nonexistent Family 12345", 0);
        assert_eq!(d.family(), "Liberation Sans");
    }

    #[test]
    fn system_discovery_is_opt_in_and_does_not_disturb_the_baseline() {
        let mut db = FontDb::new();
        let d = db.face("Nonexistent Family 12345", 0);
        assert_eq!(d.family(), "Liberation Sans");
        // No lookup here: that would scan the host, whose fonts vary.
        let mut db2 = FontDb::new();
        db2.enable_system_discovery();
        let fams = db2.families();
        assert!(fams.contains(&("Liberation Sans".to_string(), "Regular".to_string())));
        assert!(fams.contains(&("Liberation Mono".to_string(), "Regular".to_string())));
    }

    #[test]
    fn strings_are_as_wide_as_libbluray_and_freetype_make_them() {
        let mut db = FontDb::new();
        for (family, style, size, width) in [
            ("Liberation Sans", 0, 72, 544),
            ("Liberation Sans", 1, 72, 592),
            ("Liberation Serif", 0, 96, 673),
            ("Liberation Sans", 0, 36, 272),
        ] {
            let face = db.face(family, style);
            assert_eq!(db.string_advance(&face, size, "Hamburgefonstiv"), width, "{family} {style} {size}");
        }
    }

    #[test]
    fn lines_are_spaced_like_freetype_spaces_them() {
        let mut db = FontDb::new();
        for (family, size, ascent, descent, height) in [
            ("Liberation Sans", 12, 11, 3, 14),
            ("Liberation Sans", 72, 66, 16, 83),
            ("Liberation Serif", 72, 65, 16, 83),
            ("Liberation Serif", 96, 86, 21, 110),
            ("Liberation Mono", 72, 60, 22, 82),
        ] {
            let face = db.face(family, 0);
            let line = LinePx { ascent, descent, leading: height - ascent - descent };
            assert_eq!(db.line_px(&face, size), line, "{family} {size}");
        }
    }

    #[test]
    fn glyph_rasters_are_cached_and_deterministic() {
        let mut db = FontDb::new();
        let f = db.face("Liberation Sans", 0);
        let a = db.glyph(&f, 24, 'M').expect("M rasters");
        let b = db.glyph(&f, 24, 'M').expect("M rasters again");
        assert_eq!(a, b, "the cache is deterministic");
        assert!(a.width > 0 && a.height > 0);
        assert_eq!(
            a.alpha.len(),
            (a.width * a.height) as usize,
            "the coverage buffer matches the bitmap dims"
        );
        assert!(a.alpha.iter().any(|&v| v > 0), "the glyph has coverage");
        assert_eq!(a.advance, advance_px(f.advance_units(f.glyph_for('M').unwrap()), 24, f.upem));
        assert!(db.glyph(&f, 24, '\u{4E00}').is_none());
    }
}
