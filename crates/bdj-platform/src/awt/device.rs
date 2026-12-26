//! `GraphicsConfiguration`, `GraphicsDevice`, `GraphicsEnvironment` and `Cursor`.

use bdj_vm::mem::JRef;
use bdj_vm::{JavaFault, Machine, Value};

use crate::gui::{screen_size, singleton};
use crate::natutil::int_arg;
use crate::session::Session;
use crate::table::{int, m, nop, one, prot, prot_field, prot_stat_field, stat, zero, ClassDef};

use super::component::int_field;
use super::{geom, image, list, members, producer};

const CONFIGURATION: &str = "java/awt/GraphicsConfiguration";
const DEVICE: &str = "java/awt/GraphicsDevice";
const ENVIRONMENT: &str = "java/awt/GraphicsEnvironment";
const CURSOR: &str = "java/awt/Cursor";
const STRING: &str = "Ljava/lang/String;";

pub static CLASSES: [ClassDef; 6] = [
    ClassDef::class(CONFIGURATION, "java/lang/Object").delegates(&[&members::device::CONFIGURATION]).methods(&[
        prot("<init>", "()V", nop),
        m("getDevice", "()Ljava/awt/GraphicsDevice;", |_, c, s| {
            Ok(Some(Value::Ref(singleton(c.machine(), s, DEVICE)?)))
        }),
        m("getBounds", "()Ljava/awt/Rectangle;", |_, c, s| {
            let (w, h) = screen_size(s);
            Ok(Some(Value::Ref(geom::new_rectangle(c.machine(), 0, 0, w, h)?)))
        }),
        m("getColorModel", "()Ljava/awt/image/ColorModel;", |_, c, _| {
            Ok(Some(Value::Ref(producer::rgb_model(c.machine())?)))
        }),
        m("createCompatibleImage", "(II)Ljava/awt/image/BufferedImage;", |a, c, s| {
            Ok(Some(Value::Ref(image::new_buffer(c.machine(), s, int_arg(a, 1), int_arg(a, 2))?)))
        }),
    ]),
    ClassDef::class(DEVICE, "java/lang/Object")
        .fields(&[
            int("TYPE_RASTER_SCREEN", 0),
            int("TYPE_PRINTER", 1),
            int("TYPE_IMAGE_BUFFER", 2),
        ])
        .delegates(&[&members::device::DEVICE])
        .methods(&[
            prot("<init>", "()V", nop),
            m("getType", "()I", zero),
            m("getIDstring", "()Ljava/lang/String;", |_, c, _| Ok(Some(Value::Ref(c.intern_string("BD")?)))),
            m("getDefaultConfiguration", "()Ljava/awt/GraphicsConfiguration;", |_, c, s| {
                Ok(Some(Value::Ref(configuration(c.machine(), s)?)))
            }),
            m("getConfigurations", "()[Ljava/awt/GraphicsConfiguration;", |_, c, s| {
                let gc = configuration(c.machine(), s)?;
                Ok(Some(Value::Ref(list::new_array(c.machine(), CONFIGURATION, &[gc])?)))
            }),
            m("getAvailableAcceleratedMemory", "()I", |_, _, _| Ok(Some(Value::Int(-1)))),
            m("isFullScreenSupported", "()Z", one),
        ]),
    ClassDef::class(ENVIRONMENT, "java/lang/Object").delegates(&[&members::device::ENVIRONMENT]).methods(&[
        prot("<init>", "()V", nop),
        stat("getLocalGraphicsEnvironment", "()Ljava/awt/GraphicsEnvironment;", |_, c, s| {
            Ok(Some(Value::Ref(singleton(c.machine(), s, ENVIRONMENT)?)))
        }),
        m("getDefaultScreenDevice", "()Ljava/awt/GraphicsDevice;", |_, c, s| {
            Ok(Some(Value::Ref(singleton(c.machine(), s, DEVICE)?)))
        }),
        m("getScreenDevices", "()[Ljava/awt/GraphicsDevice;", |_, c, s| {
            let d = singleton(c.machine(), s, DEVICE)?;
            Ok(Some(Value::Ref(list::new_array(c.machine(), DEVICE, &[d])?)))
        }),
        m("getAvailableFontFamilyNames", "()[Ljava/lang/String;", |_, c, _| {
            let mut names = Vec::new();
            for n in ["Dialog", "SansSerif", "Serif", "Monospaced", "DialogInput"] {
                names.push(c.intern_string(n)?);
            }
            Ok(Some(Value::Ref(list::new_array(c.machine(), "java/lang/String", &names)?)))
        }),
    ]),
    ClassDef::class(CURSOR, "java/lang/Object")
        .implements(&["java/io/Serializable"])
        .fields(&[
            int("DEFAULT_CURSOR", 0),
            int("CROSSHAIR_CURSOR", 1),
            int("TEXT_CURSOR", 2),
            int("WAIT_CURSOR", 3),
            int("HAND_CURSOR", 12),
            int("MOVE_CURSOR", 13),
            int("CUSTOM_CURSOR", -1),
            int("E_RESIZE_CURSOR", 11),
            int("NE_RESIZE_CURSOR", 7),
            int("NW_RESIZE_CURSOR", 6),
            int("N_RESIZE_CURSOR", 8),
            int("SE_RESIZE_CURSOR", 5),
            int("SW_RESIZE_CURSOR", 4),
            int("S_RESIZE_CURSOR", 9),
            int("W_RESIZE_CURSOR", 10),
            prot_field("type", "I"),
            prot_field("name", STRING),
            prot_stat_field("predefined", "[Ljava/awt/Cursor;"),
        ])
        .delegates(&[&members::device::CURSOR])
        .methods(&[m("getType", "()I", |a, c, _| int_field(a, c, "type"))]),
    ClassDef::class("java/awt/AWTException", "java/lang/Exception").methods(&[
        m("<init>", "(Ljava/lang/String;)V", |a, c, _| crate::natutil::exception_ctor_msg(a, c)),
    ]),
    ClassDef::class("java/awt/AWTError", "java/lang/Error").methods(&[
        m("<init>", "(Ljava/lang/String;)V", |a, c, _| crate::natutil::exception_ctor_msg(a, c)),
    ]),
];

pub fn configuration(machine: &mut Machine, s: &Session) -> Result<JRef, JavaFault> {
    singleton(machine, s, CONFIGURATION)
}
