//! `javax.media` as the platform's natives use it. The classes themselves are in
//! `java/src/javax/media`; the players are in `java/src/org/bodyjar/media`.

pub const CONTROL: &str = "javax/media/Control";
pub const TIME: &str = "javax/media/Time";
pub const MEDIA_LOCATOR: &str = "javax/media/MediaLocator";
/// `Controller` states.
pub const PREFETCHED: i32 = 500;
pub const STARTED: i32 = 600;
