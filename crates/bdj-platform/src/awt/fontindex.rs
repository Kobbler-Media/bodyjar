//! The disc font directory (`BDMV/AUXDATA/dvb.fontindex`) and registered font files.

mod directory;
mod markup;

use std::sync::Arc;

use bdj_graphics::font::{FaceModel, FontDb};
use bdj_vm::native::NativeCtx;
use bdj_vm::{JavaFault, Machine};

use crate::gui::GuiState;
use crate::session::Session;

fn aux_file(machine: &Machine, file: &str) -> Option<Vec<u8>> {
    let root = machine.get_property("bluray.vfs.root").unwrap_or_default();
    let path = format!("{}/BDMV/AUXDATA/{file}", root.trim_end_matches('/'));
    machine.get_vfs()?.read_file(&path).ok()
}

fn entries(machine: &Machine) -> Vec<directory::Entry> {
    let index = aux_file(machine, "dvb.fontindex").unwrap_or_default();
    directory::parse(&markup::decode(&index))
}

fn load(s: &Session, bytes: Vec<u8>, name: &str, style: i32, file: &str) -> Option<i32> {
    match with_fonts(s, |db| db.add_closest_face(bytes, name, style)) {
        Ok(face) => Some(GuiState::lock(s).add_face(face)),
        Err(e) => {
            s.log("error", "FontFactory", &format!("{file}: {e}"));
            None
        }
    }
}

/// The plain face of the font whose file is `id` and some extension, with its name.
pub fn by_file(machine: &Machine, s: &Session, id: &str) -> Option<(String, i32)> {
    let entry = entries(machine).into_iter().find(|e| e.stem() == id)?;
    let bytes = aux_file(machine, &entry.file)?;
    let face = load(s, bytes, entry.name(), 0, &entry.file)?;
    Some((entry.name().to_string(), face))
}

/// Find the disc's face for a name, style and size, loading the file on first use.
pub fn lookup(
    c: &mut NativeCtx<'_>,
    s: &Session,
    name: &str,
    style: i32,
    size: i32,
) -> Result<Option<i32>, JavaFault> {
    let entries = entries(c.machine());
    let Some(entry) = directory::find(&entries, name, style, size) else { return Ok(None) };
    let bytes = aux_file(c.machine(), &entry.file)
        .ok_or_else(|| JavaFault::IOException { what: entry.file.clone() })?;
    Ok(load(s, bytes, name, style, &entry.file))
}

/// Register a font file; returns its first face and that face's id.
pub fn register(s: &Session, bytes: Vec<u8>) -> Result<(i32, Arc<FaceModel>), String> {
    let face = with_fonts(s, |db| db.add_face(bytes)).map_err(|e| e.0)?;
    Ok((GuiState::lock(s).add_face(face.clone()), face))
}

/// The face a name and style ask for in the file that registered face `id` is from.
pub fn sibling(s: &Session, id: i32, name: &str, style: i32) -> Option<i32> {
    let face = GuiState::lock(s).face(id)?;
    let sibling = with_fonts(s, |db| db.sibling(&face, name, style))?;
    Some(GuiState::lock(s).add_face(sibling))
}

fn with_fonts<T>(s: &Session, run: impl FnOnce(&mut FontDb) -> T) -> T {
    let fonts = GuiState::lock(s).fonts();
    let mut db = fonts.lock().unwrap_or_else(|e| e.into_inner());
    run(&mut db)
}
