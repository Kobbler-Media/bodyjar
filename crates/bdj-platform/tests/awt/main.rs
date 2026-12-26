//! AWT, HAVi and DVB user interface behaviour as compiled Java sees it. gen.sh builds the fixtures
//! from src/.

mod animation;
mod api;
mod apps;
mod clip;
mod disc;
mod draw;
mod driver;
mod exchange;
mod fonts;
#[path = "../playback/fixture_disc.rs"]
mod fixture_disc;
mod looks;
mod matte;
mod media;
mod pictures;
mod queue;
mod same;
mod scene;
mod screen;
mod support;
mod text;
mod values;
mod widgets;
mod window;
