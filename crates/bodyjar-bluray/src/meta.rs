//! Disc library metadata, as `meta_data.h` lays it out.

use std::ffi::{c_char, c_int, c_void};
use std::ptr::null;

use bdj_disc::DiscLibrary;

use crate::files::read_file;
use crate::handle::{with, Bluray};
use crate::memory::{char_array, Arena, Tree};
use crate::types::{MetaLibrary, MetaThumbnail, MetaTitle};

const FALLBACK: &str = "eng";

/// Every language the disc has names in.
pub struct MetaTable(Vec<(String, Tree<MetaLibrary>)>);

impl MetaTable {
    fn new(libraries: &[DiscLibrary]) -> Self {
        let entry = |l: &DiscLibrary| (l.language.clone(), Tree::build(|arena| fill(arena, l)));
        Self(libraries.iter().map(entry).collect())
    }

    fn find(&self, language: &str) -> Option<*const MetaLibrary> {
        let named = |name: &str| self.0.iter().find(|(l, _)| l == name);
        let found = named(language).or_else(|| named(FALLBACK)).or(self.0.first());
        found.map(|(_, tree)| tree.as_ptr())
    }
}

fn fill(arena: &mut Arena, library: &DiscLibrary) -> MetaLibrary {
    let titles = library.titles.iter().map(|(number, name)| MetaTitle {
        title_number: *number,
        title_name: arena.text(name),
    });
    let titles: Vec<_> = titles.collect();
    let thumbnails = library.thumbnails.iter().map(|t| MetaThumbnail {
        path: arena.text(&t.path),
        xres: t.width,
        yres: t.height,
    });
    let thumbnails: Vec<_> = thumbnails.collect();
    MetaLibrary {
        language_code: char_array(&library.language),
        filename: arena.text(&library.file),
        di_name: arena.text(&library.name),
        di_alternative: arena.text(&library.alternative),
        di_num_sets: library.sets,
        di_set_number: library.set_number,
        toc_count: titles.len() as u32,
        toc_entries: arena.array(titles),
        thumb_count: thumbnails.len() as u8,
        thumbnails: arena.array(thumbnails),
    }
}

/// The user's menu language, as three letters.
fn menu_language(bd: &Bluray) -> String {
    const MENU_LANGUAGE: u32 = 18;
    let [_, code @ ..] = bd.registers.psr_read(MENU_LANGUAGE).to_be_bytes();
    String::from_utf8_lossy(&code).into_owned()
}

#[no_mangle]
pub unsafe extern "C" fn bd_get_meta(bd: *mut Bluray) -> *const MetaLibrary {
    with(bd, null(), |bd| {
        let disc = bd.disc.get()?;
        let table = disc.meta.get_or_init(|| MetaTable::new(&disc.player.info().library));
        table.find(&menu_language(bd))
    })
}

#[no_mangle]
pub unsafe extern "C" fn bd_get_meta_file(
    bd: *mut Bluray,
    name: *const c_char,
    data: *mut *mut c_void,
    size: *mut i64,
) -> c_int {
    read_file(bd, "BDMV/META/DL/", name, data, size)
}
