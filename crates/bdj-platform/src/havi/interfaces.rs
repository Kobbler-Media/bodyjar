//! The interfaces, constants and exceptions of `org.havi.ui`.

use bdj_vm::native::NativeCtx;
use bdj_vm::{JavaFault, Value};

use crate::natutil;
use crate::table::{abst, constant, int, m, ClassDef, Mixin};

const NAVIGABLE: &str = "org/havi/ui/HNavigable";

pub static CLASSES: [ClassDef; 31] = [
    ClassDef::interface("org/havi/ui/HState").fields(&[
            int("FOCUSED_STATE_BIT", 1),
            int("ACTIONED_STATE_BIT", 2),
            int("DISABLED_STATE_BIT", 4),
            int("FIRST_STATE", 128),
            int("NORMAL_STATE", 128),
            int("FOCUSED_STATE", 129),
            int("ACTIONED_STATE", 130),
            int("ACTIONED_FOCUSED_STATE", 131),
            int("DISABLED_STATE", 132),
            int("DISABLED_FOCUSED_STATE", 133),
            int("DISABLED_ACTIONED_STATE", 134),
            int("DISABLED_ACTIONED_FOCUSED_STATE", 135),
            int("ALL_STATES", 7),
            int("LAST_STATE", 135),
    ]),
    ClassDef::interface("org/havi/ui/HNoInputPreferred"),
    ClassDef::interface("org/havi/ui/HNavigationInputPreferred").methods(&[
        abst("getNavigationKeys", "()[I"),
        abst("processHFocusEvent", "(Lorg/havi/ui/event/HFocusEvent;)V"),
    ]),
    ClassDef::interface(NAVIGABLE).implements(&["org/havi/ui/HNavigationInputPreferred"]).methods(&[
        abst("setMove", "(ILorg/havi/ui/HNavigable;)V"),
        abst("getMove", "(I)Lorg/havi/ui/HNavigable;"),
        abst("setFocusTraversal", "(Lorg/havi/ui/HNavigable;Lorg/havi/ui/HNavigable;Lorg/havi/ui/HNavigable;Lorg/havi/ui/HNavigable;)V"),
        abst("isSelected", "()Z"),
        abst("setGainFocusSound", "(Lorg/havi/ui/HSound;)V"),
        abst("setLoseFocusSound", "(Lorg/havi/ui/HSound;)V"),
        abst("getGainFocusSound", "()Lorg/havi/ui/HSound;"),
        abst("getLoseFocusSound", "()Lorg/havi/ui/HSound;"),
        abst("addHFocusListener", "(Lorg/havi/ui/event/HFocusListener;)V"),
        abst("removeHFocusListener", "(Lorg/havi/ui/event/HFocusListener;)V"),
    ]),
    ClassDef::interface("org/havi/ui/HActionInputPreferred").methods(&[
        abst("processHActionEvent", "(Lorg/havi/ui/event/HActionEvent;)V"),
        abst("getActionCommand", "()Ljava/lang/String;"),
    ]),
    ClassDef::interface("org/havi/ui/HActionable")
        .implements(&[NAVIGABLE, "org/havi/ui/HActionInputPreferred"])
        .methods(&[
            abst("addHActionListener", "(Lorg/havi/ui/event/HActionListener;)V"),
            abst("removeHActionListener", "(Lorg/havi/ui/event/HActionListener;)V"),
            abst("setActionCommand", "(Ljava/lang/String;)V"),
            abst("setActionSound", "(Lorg/havi/ui/HSound;)V"),
            abst("getActionSound", "()Lorg/havi/ui/HSound;"),
        ]),
    ClassDef::interface("org/havi/ui/HSwitchable").implements(&["org/havi/ui/HActionable"]).methods(&[
        abst("getSwitchableState", "()Z"),
        abst("setSwitchableState", "(Z)V"),
        abst("setUnsetActionSound", "(Lorg/havi/ui/HSound;)V"),
        abst("getUnsetActionSound", "()Lorg/havi/ui/HSound;"),
    ]),
    ClassDef::interface("org/havi/ui/HOrientable")
        .fields(&[
            int("ORIENT_LEFT_TO_RIGHT", 0),
            int("ORIENT_RIGHT_TO_LEFT", 1),
            int("ORIENT_TOP_TO_BOTTOM", 2),
            int("ORIENT_BOTTOM_TO_TOP", 3),
        ])
        .methods(&[abst("getOrientation", "()I"), abst("setOrientation", "(I)V")]),
    ClassDef::interface("org/havi/ui/HAdjustmentInputPreferred")
        .implements(&["org/havi/ui/HOrientable"])
        .methods(&[
            abst("getAdjustMode", "()Z"),
            abst("setAdjustMode", "(Z)V"),
            abst("processHAdjustmentEvent", "(Lorg/havi/ui/event/HAdjustmentEvent;)V"),
        ]),
    ClassDef::interface("org/havi/ui/HAdjustmentValue")
        .implements(&[NAVIGABLE, "org/havi/ui/HAdjustmentInputPreferred"])
        .methods(&[
            abst("setUnitIncrement", "(I)V"),
            abst("getUnitIncrement", "()I"),
            abst("setBlockIncrement", "(I)V"),
            abst("getBlockIncrement", "()I"),
            abst("addAdjustmentListener", "(Lorg/havi/ui/event/HAdjustmentListener;)V"),
            abst("removeAdjustmentListener", "(Lorg/havi/ui/event/HAdjustmentListener;)V"),
            abst("setAdjustmentSound", "(Lorg/havi/ui/HSound;)V"),
            abst("getAdjustmentSound", "()Lorg/havi/ui/HSound;"),
        ]),
    ClassDef::interface("org/havi/ui/HSelectionInputPreferred")
        .implements(&["org/havi/ui/HOrientable"])
        .methods(&[
            abst("getSelectionMode", "()Z"),
            abst("setSelectionMode", "(Z)V"),
            abst("processHItemEvent", "(Lorg/havi/ui/event/HItemEvent;)V"),
        ]),
    ClassDef::interface("org/havi/ui/HItemValue")
        .implements(&[NAVIGABLE, "org/havi/ui/HSelectionInputPreferred"])
        .methods(&[
            abst("addItemListener", "(Lorg/havi/ui/event/HItemListener;)V"),
            abst("removeItemListener", "(Lorg/havi/ui/event/HItemListener;)V"),
            abst("setSelectionSound", "(Lorg/havi/ui/HSound;)V"),
            abst("getSelectionSound", "()Lorg/havi/ui/HSound;"),
        ]),
    ClassDef::interface("org/havi/ui/HKeyboardInputPreferred")
        .fields(&[
            int("INPUT_NUMERIC", 1),
            int("INPUT_ALPHA", 2),
            int("INPUT_ANY", 4),
            int("INPUT_CUSTOMIZED", 8),
        ])
        .methods(&[
            abst("getEditMode", "()Z"),
            abst("setEditMode", "(Z)V"),
            abst("getType", "()I"),
            abst("getValidInput", "()[C"),
            abst("processHTextEvent", "(Lorg/havi/ui/event/HTextEvent;)V"),
            abst("processHKeyEvent", "(Lorg/havi/ui/event/HKeyEvent;)V"),
        ]),
    ClassDef::interface("org/havi/ui/HTextValue")
        .implements(&[NAVIGABLE, "org/havi/ui/HKeyboardInputPreferred"])
        .methods(&[
            abst("addHKeyListener", "(Lorg/havi/ui/event/HKeyListener;)V"),
            abst("removeHKeyListener", "(Lorg/havi/ui/event/HKeyListener;)V"),
            abst("addHTextListener", "(Lorg/havi/ui/event/HTextListener;)V"),
            abst("removeHTextListener", "(Lorg/havi/ui/event/HTextListener;)V"),
        ]),
    ClassDef::interface("org/havi/ui/HAnimateEffect")
        .fields(&[
            int("PLAY_REPEATING", 1),
            int("PLAY_ALTERNATING", 2),
            int("REPEAT_INFINITE", -1),
        ])
        .methods(&[
            abst("start", "()V"),
            abst("stop", "()V"),
            abst("isAnimated", "()Z"),
            abst("setPosition", "(I)V"),
            abst("getPosition", "()I"),
            abst("setRepeatCount", "(I)V"),
            abst("getRepeatCount", "()I"),
            abst("setDelay", "(I)V"),
            abst("getDelay", "()I"),
            abst("setPlayMode", "(I)V"),
            abst("getPlayMode", "()I"),
        ]),
    ClassDef::interface("org/havi/ui/HMatte"),
    ClassDef::interface("org/havi/ui/HMatteLayer").methods(&[
        abst("setMatte", "(Lorg/havi/ui/HMatte;)V"),
        abst("getMatte", "()Lorg/havi/ui/HMatte;"),
    ]),
    ClassDef::interface("org/havi/ui/HLook").implements(&["java/lang/Cloneable"]).methods(&[
        abst("showLook", "(Ljava/awt/Graphics;Lorg/havi/ui/HVisible;I)V"),
        abst("widgetChanged", "(Lorg/havi/ui/HVisible;[Lorg/havi/ui/HChangeData;)V"),
        abst("getMinimumSize", "(Lorg/havi/ui/HVisible;)Ljava/awt/Dimension;"),
        abst("getPreferredSize", "(Lorg/havi/ui/HVisible;)Ljava/awt/Dimension;"),
        abst("getMaximumSize", "(Lorg/havi/ui/HVisible;)Ljava/awt/Dimension;"),
        abst("isOpaque", "(Lorg/havi/ui/HVisible;)Z"),
        abst("getInsets", "(Lorg/havi/ui/HVisible;)Ljava/awt/Insets;"),
    ]),
    ClassDef::interface("org/havi/ui/HExtendedLook").implements(&["org/havi/ui/HLook"]).methods(&[
        abst("fillBackground", "(Ljava/awt/Graphics;Lorg/havi/ui/HVisible;I)V"),
        abst("renderBorders", "(Ljava/awt/Graphics;Lorg/havi/ui/HVisible;I)V"),
        abst("renderVisible", "(Ljava/awt/Graphics;Lorg/havi/ui/HVisible;I)V"),
        abst("showLook", "(Ljava/awt/Graphics;Lorg/havi/ui/HVisible;I)V"),
    ]),
    ClassDef::interface("org/havi/ui/HAdjustableLook")
        .implements(&["org/havi/ui/HLook"])
        .fields(&[
            int("ADJUST_NONE", -1),
            int("ADJUST_BUTTON_LESS", -2),
            int("ADJUST_BUTTON_MORE", -3),
            int("ADJUST_PAGE_LESS", -4),
            int("ADJUST_PAGE_MORE", -5),
            int("ADJUST_THUMB", -6),
        ])
        .methods(&[
            abst("hitTest", "(Lorg/havi/ui/HOrientable;Ljava/awt/Point;)I"),
            abst("getValue", "(Lorg/havi/ui/HOrientable;Ljava/awt/Point;)Ljava/lang/Integer;"),
        ]),
    ClassDef::interface("org/havi/ui/HTextLayoutManager").methods(&[
        abst("render", "(Ljava/lang/String;Ljava/awt/Graphics;Lorg/havi/ui/HVisible;Ljava/awt/Insets;)V"),
    ]),
    ClassDef::interface(VERSION)
        .fields(&[
            constant("HAVI_SPECIFICATION_VENDOR", STRING),
            constant("HAVI_SPECIFICATION_NAME", STRING),
            constant("HAVI_SPECIFICATION_VERSION", STRING),
            constant("HAVI_IMPLEMENTATION_VENDOR", STRING),
            constant("HAVI_IMPLEMENTATION_VERSION", STRING),
            constant("HAVI_IMPLEMENTATION_NAME", STRING),
        ])
        .clinit(name_properties),
    ClassDef::interface("org/dvb/ui/TestOpacity").methods(&[abst("isOpaque", "()Z")]),
    ClassDef::class("org/havi/ui/HUIException", "java/lang/Exception").with(&[&MESSAGE]),
    ClassDef::class("org/havi/ui/HMatteException", "org/havi/ui/HUIException").with(&[&MESSAGE]),
    ClassDef::class("org/havi/ui/HInvalidLookException", "org/havi/ui/HUIException").with(&[&MESSAGE]),
    ClassDef::class("org/havi/ui/HConfigurationException", "java/lang/Exception").with(&[&MESSAGE]),
    super::visible::CHANGE_DATA,
    super::video::VIDEO,
    super::list::ELEMENT,
    super::toggle::GROUP,
];

const VERSION: &str = "org/havi/ui/HVersion";
const STRING: &str = "Ljava/lang/String;";

static MESSAGE: Mixin = Mixin {
    fields: &[],
    methods: &[
        m("<init>", "()V", |a, c, _| natutil::exception_ctor_empty(a, c)),
        m("<init>", "(Ljava/lang/String;)V", |a, c, _| natutil::exception_ctor_msg(a, c)),
    ],
};

fn name_properties(c: &mut NativeCtx<'_>) -> Result<(), JavaFault> {
    for part in ["specification", "implementation"] {
        for what in ["vendor", "name", "version"] {
            let value = c.intern_string(&format!("havi.{part}.{what}"))?;
            let field = format!("HAVI_{part}_{what}").to_uppercase();
            c.set_static(VERSION, &field, STRING, Value::Ref(value))?;
        }
    }
    Ok(())
}
