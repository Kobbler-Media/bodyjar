//! Video configuration templates, device configuration constants and the Blu-ray keys.

use bdj_vm::Value;

use crate::awt::event::init_key;
use crate::havi::device;
use crate::natutil::int_arg;
use crate::table::{int, m, nop, prot, ClassDef, Ret};

const KEEP_RESOLUTION: i32 = 16;
const GRAPHICS_MIXING: i32 = 15;
/// The preferences every screen template has, and the first of those with an object value.
const BASE: (i32, i32) = (1, 9);
const BASE_OBJECTS: (i32, i32) = (6, 4);

pub static CLASSES: [ClassDef; 3] = [
    ClassDef::class("org/bluray/ui/BDVideoConfigTemplate", "org/havi/ui/HVideoConfigTemplate")
        .fields(&[int("KEEP_RESOLUTION", KEEP_RESOLUTION)])
        .methods(&[
            m("<init>", "()V", device::init_template),
            prot("getPreferenceCount", "()I", |_, _, _| Ok(Some(Value::Int(BASE.1 + 3)))),
            prot("getPreferenceObjectCount", "()I", |_, _, _| Ok(Some(Value::Int(BASE_OBJECTS.1 + 3)))),
            prot("getPreferenceIndex", "(I)I", |a, _, _| index(int_arg(a, 1), BASE)),
            prot("getPreferenceObjectIndex", "(I)I", |a, _, _| index(int_arg(a, 1), BASE_OBJECTS)),
        ]),
    ClassDef::abstract_class("org/bluray/ui/DeviceConfigurations", "java/lang/Object")
        .fields(&[
            int("HD_1920_1080", 1),
            int("HD_1280_720", 2),
            int("SD", 3),
            int("SD_50HZ_720_576", 4),
            int("SD_60HZ_720_480", 5),
            int("QHD_960_540", 6),
        ])
        .methods(&[m("<init>", "()V", nop)]),
    ClassDef::abstract_class("org/bluray/ui/event/HRcEvent", "org/havi/ui/event/HRcEvent")
        .fields(&[
            int("VK_POPUP_MENU", 461),
            int("VK_STILL_OFF", 462),
            int("VK_SECONDARY_AUDIO_ENABLE_DISABLE", 463),
            int("VK_SECONDARY_VIDEO_ENABLE_DISABLE", 464),
            int("VK_PG_TEXTST_ENABLE_DISABLE", 465),
        ])
        .methods(&[m("<init>", "(Ljava/awt/Component;IJIIC)V", init_key)]),
];

/// The slot of a preference: the base ones, two for video and one more for Blu-ray.
fn index(preference: i32, (first, count): (i32, i32)) -> Ret {
    let at = match preference {
        KEEP_RESOLUTION => count + 2,
        GRAPHICS_MIXING => count,
        p if (first..first + count).contains(&p) => p - first,
        _ => -1,
    };
    Ok(Some(Value::Int(at)))
}
