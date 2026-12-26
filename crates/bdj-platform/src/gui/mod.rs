//! The GUI core: per-session drawing state, the visible plane, painting, focus and events.
//!
//! The `GuiState` lock is a leaf: natives read or change it and release it before calling
//! Java or taking an image or surface lock.

use std::collections::HashMap;
use std::sync::{Arc, Mutex, MutexGuard};

use bdj_graphics::font::{FaceModel, FontDb};
use bdj_vm::mem::JRef;
use bdj_vm::{JavaFault, Machine, Value};

use crate::awt::component;
use crate::awt2d::region::Region;
use crate::pointer::mouse::Mouse;
use crate::session::Session;

pub mod backdrop;
pub mod focus;
pub mod gstate;
pub mod layer;
pub mod paint;
pub mod pixels;
pub mod plane;
pub mod pressure;
pub mod queue;
pub mod watch;

pub use bdj_graphics::{Surface, SurfaceSlot};
pub use plane::defer_surface_callback;

use gstate::GState;
use pixels::{Decoder, Pixels};
use plane::Plane;

/// The size of the planes unless a graphics configuration says otherwise.
pub const FULL_HD: (i32, i32) = (1920, 1080);

/// A top-level scene and the application that owns it.
#[derive(Clone, Copy)]
pub struct SceneEntry {
    pub scene: JRef,
    pub context: Option<JRef>,
}

pub struct GuiState {
    plane: Arc<Plane>,
    background: Arc<Plane>,
    decoder: Arc<Decoder>,
    fonts: Arc<Mutex<FontDb>>,
    faces: HashMap<i32, Arc<FaceModel>>,
    graphics: HashMap<i32, GState>,
    images: HashMap<i32, Arc<Pixels>>,
    next_id: i32,
    // Bottom to top.
    scenes: Vec<SceneEntry>,
    focus: Option<JRef>,
    pub(crate) mouse: Mouse,
    // The last component of a hidden scene that asked for the focus.
    wanted_focus: Option<JRef>,
    damage: Region,
    // Areas to paint without clearing first: what is there may be newer than the request.
    exposed: Region,
    paint_queued: bool,
    singletons: HashMap<&'static str, JRef>,
    // What `Toolkit.getImage` answers, per application and path.
    toolkit_images: HashMap<(Option<JRef>, String), JRef>,
    // What applications put in place for themselves, by application and class it stands in for.
    installed: HashMap<(Option<JRef>, &'static str), JRef>,
    /// Whether any component ever listened for changes above it.
    pub(crate) hierarchy_watched: bool,
    unaccounted: usize,
    locations_watched: bool,
}

impl Default for GuiState {
    fn default() -> GuiState {
        GuiState::new()
    }
}

impl GuiState {
    /// Fresh state over a transparent full-HD plane.
    pub fn new() -> GuiState {
        GuiState {
            plane: Plane::new(FULL_HD.0, FULL_HD.1),
            background: Plane::new(FULL_HD.0, FULL_HD.1),
            decoder: Arc::default(),
            fonts: Arc::new(Mutex::new(FontDb::new())),
            faces: HashMap::new(),
            graphics: HashMap::new(),
            images: HashMap::new(),
            next_id: 1,
            scenes: Vec::new(),
            focus: None,
            mouse: Mouse::default(),
            wanted_focus: None,
            damage: Region::default(),
            exposed: Region::default(),
            paint_queued: false,
            singletons: HashMap::new(),
            toolkit_images: HashMap::new(),
            installed: HashMap::new(),
            hierarchy_watched: false,
            unaccounted: 0,
            locations_watched: false,
        }
    }

    pub fn lock(session: &Session) -> MutexGuard<'_, GuiState> {
        session.gui().lock().unwrap_or_else(|e| e.into_inner())
    }

    fn id(&mut self) -> i32 {
        let id = self.next_id;
        self.next_id = self.next_id.checked_add(1).unwrap_or(1);
        id
    }

    pub fn plane(&self) -> Arc<Plane> {
        Arc::clone(&self.plane)
    }

    /// The plane behind the video.
    pub fn background(&self) -> Arc<Plane> {
        Arc::clone(&self.background)
    }

    pub fn decoder(&self) -> Arc<Decoder> {
        Arc::clone(&self.decoder)
    }

    pub fn fonts(&self) -> Arc<Mutex<FontDb>> {
        Arc::clone(&self.fonts)
    }

    /// Register a disc font face; the id goes into the Java `Font`.
    pub fn add_face(&mut self, face: Arc<FaceModel>) -> i32 {
        let known = self.faces.iter().find(|(_, f)| Arc::ptr_eq(f, &face)).map(|(id, _)| *id);
        known.unwrap_or_else(|| {
            let id = self.id();
            self.faces.insert(id, face);
            id
        })
    }

    pub fn face(&self, id: i32) -> Option<Arc<FaceModel>> {
        self.faces.get(&id).cloned()
    }

    pub fn add_graphics(&mut self, g: GState) -> i32 {
        let id = self.id();
        self.graphics.insert(id, g);
        id
    }

    pub fn graphics(&self, id: i32) -> Option<&GState> {
        self.graphics.get(&id)
    }

    pub fn graphics_mut(&mut self, id: i32) -> Option<&mut GState> {
        self.graphics.get_mut(&id)
    }

    pub fn remove_graphics(&mut self, id: i32) {
        self.graphics.remove(&id);
    }

    pub fn add_image(&mut self, p: Arc<Pixels>) -> i32 {
        let id = self.id();
        self.images.insert(id, p);
        id
    }

    pub fn image(&self, id: i32) -> Option<Arc<Pixels>> {
        self.images.get(&id).cloned()
    }

    pub fn set_image(&mut self, id: i32, p: Arc<Pixels>) {
        self.images.insert(id, p);
    }

    pub fn remove_image(&mut self, id: i32) {
        self.images.remove(&id);
    }

    /// The number of live images and graphics contexts.
    pub fn live_objects(&self) -> (usize, usize) {
        (self.images.len(), self.graphics.len())
    }

    /// Note that some component's place on screen is of interest.
    pub fn watch_locations(&mut self) {
        self.locations_watched = true;
    }

    /// Whether any component's place on screen was ever of interest.
    pub fn locations_watched(&self) -> bool {
        self.locations_watched
    }

    /// Bottom to top.
    pub fn scenes(&self) -> &[SceneEntry] {
        &self.scenes
    }

    pub fn focus(&self) -> Option<JRef> {
        self.focus
    }
}

/// A process-wide Java singleton, created on first use and rooted until shutdown.
pub fn singleton(
    machine: &mut Machine,
    session: &Session,
    class: &'static str,
) -> Result<JRef, JavaFault> {
    if let Some(r) = GuiState::lock(session).singletons.get(class) {
        return Ok(*r);
    }
    let r = crate::natutil::alloc(machine, class)?;
    session.retain_checked(machine, r)?;
    let raced = {
        let mut g = GuiState::lock(session);
        let kept = *g.singletons.entry(class).or_insert(r);
        (kept != r).then_some(kept)
    };
    if let Some(kept) = raced {
        session.release(r);
        return Ok(kept);
    }
    Ok(r)
}

pub fn existing_singleton(session: &Session, class: &str) -> Option<JRef> {
    GuiState::lock(session).singletons.get(class).copied()
}

/// The image `Toolkit.getImage` gave an application for a path before.
pub fn toolkit_image(session: &Session, key: &(Option<JRef>, String)) -> Option<JRef> {
    GuiState::lock(session).toolkit_images.get(key).copied()
}

/// Remember the image for a path until its application ends.
pub fn set_toolkit_image(
    machine: &mut Machine,
    session: &Session,
    key: (Option<JRef>, String),
    image: JRef,
) -> Result<(), JavaFault> {
    session.retain_checked(machine, image)?;
    let old = GuiState::lock(session).toolkit_images.insert(key, image);
    if let Some(old) = old {
        session.release(old);
    }
    Ok(())
}

/// What an application uses in place of a class's default: a look, an event queue, a focus manager.
pub fn installed(
    session: &Session,
    context: Option<JRef>,
    class: &'static str,
) -> Option<JRef> {
    GuiState::lock(session).installed.get(&(context, class)).copied()
}

/// Change what [`installed`] answers; null forgets it.
pub fn install(
    machine: &mut Machine,
    session: &Session,
    context: Option<JRef>,
    class: &'static str,
    object: JRef,
) -> Result<(), JavaFault> {
    let old = if object.is_null() {
        GuiState::lock(session).installed.remove(&(context, class))
    } else {
        session.retain_checked(machine, object)?;
        GuiState::lock(session).installed.insert((context, class), object)
    };
    if let Some(old) = old {
        session.release(old);
    }
    Ok(())
}

/// Drop what is held for an application that ended.
pub fn forget_context(session: &Session, context: JRef) {
    let mut dropped = Vec::new();
    let mut keep = |owner: Option<JRef>, held: JRef| {
        let keep = owner != Some(context);
        if !keep {
            dropped.push(held);
        }
        keep
    };
    let mut g = GuiState::lock(session);
    g.installed.retain(|(owner, _), object| keep(*owner, *object));
    g.toolkit_images.retain(|(owner, _), image| keep(*owner, *image));
    drop(g);
    for held in dropped {
        session.release(held);
    }
}

/// Add a scene on top of the others.
pub fn add_scene(
    machine: &mut Machine,
    session: &Session,
    scene: JRef,
    context: Option<JRef>,
) -> Result<(), JavaFault> {
    session.retain_checked(machine, scene)?;
    GuiState::lock(session).scenes.push(SceneEntry { scene, context });
    Ok(())
}

pub fn is_scene(session: &Session, scene: JRef) -> bool {
    GuiState::lock(session).scenes.iter().any(|s| s.scene == scene)
}

pub fn raise_scene(session: &Session, scene: JRef) {
    let mut g = GuiState::lock(session);
    if let Some(i) = g.scenes.iter().position(|s| s.scene == scene) {
        let entry = g.scenes.remove(i);
        g.scenes.push(entry);
    }
}

pub fn remove_scene(session: &Session, scene: JRef) {
    let known = {
        let mut g = GuiState::lock(session);
        let before = g.scenes.len();
        g.scenes.retain(|s| s.scene != scene);
        before != g.scenes.len()
    };
    if known {
        session.release(scene);
    }
}

pub fn screen_size(session: &Session) -> (i32, i32) {
    let bounds = GuiState::lock(session).plane().bounds();
    (bounds.width(), bounds.height())
}

/// Give the graphics plane another size. Scenes that filled the old one fill the new one.
pub fn resize(
    machine: &mut Machine,
    session: &Session,
    (width, height): (i32, i32),
) -> Result<(), JavaFault> {
    let (plane, scenes) = {
        let g = GuiState::lock(session);
        (g.plane(), g.scenes.clone())
    };
    let old = plane.bounds();
    if (old.width(), old.height()) == (width, height) {
        return Ok(());
    }
    plane.resize(width, height);
    for SceneEntry { scene, .. } in scenes {
        let g = component::geometry(machine, scene)?;
        if (g.x, g.y, g.w, g.h) == (0, 0, old.width(), old.height()) {
            let size = [0, 0, width, height].map(Value::Int);
            queue::call_void(machine, scene, "setBounds", "(IIII)V", &size)?;
        }
        component::repaint_all(machine, session, scene)?;
    }
    Ok(())
}

pub fn sync(session: &Session) {
    let plane = GuiState::lock(session).plane();
    plane.present();
}

/// Tear the GUI down: clear and close the plane and drop everything Java-side it holds.
pub fn shutdown(session: &Session) {
    let (plane, background, roots) = {
        let mut g = GuiState::lock(session);
        let mut roots: Vec<JRef> = g.scenes.drain(..).map(|s| s.scene).collect();
        roots.extend(g.focus.take());
        roots.extend(g.wanted_focus.take());
        roots.extend(g.installed.drain().map(|(_, r)| r));
        roots.extend(g.mouse.over.take());
        roots.extend(g.mouse.grabbed.take());
        roots.extend(g.singletons.drain().map(|(_, r)| r));
        roots.extend(g.toolkit_images.drain().map(|(_, r)| r));
        g.damage.clear();
        g.exposed.clear();
        g.paint_queued = false;
        g.graphics.clear();
        g.images.clear();
        (g.plane(), g.background(), roots)
    };
    plane.resize(FULL_HD.0, FULL_HD.1);
    background.close();
    for r in roots {
        session.release(r);
    }
}
