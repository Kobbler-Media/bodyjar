//! The `com.aacsla.bluray` classes. Signatures match libbluray's.

use bdj_corelib::emitter::{ConstVal, ACCESS_FINAL};

use super::{Behavior, CtorBehavior, Family, StubClass, StubField, StubMethod, Touch};

macro_rules! event_class {
    ($name:expr, $sup:expr) => {
        StubClass {
            name: $name,
            family: Family::Aacsla,
            iface: false,
            extra: 0,
            sup: Some($sup),
            ifaces: &[],
            fields: &[],
            methods: &[],
            ctors: &[("(Ljava/lang/Object;)V", CtorBehavior::EventChainFirst)],
            touch: Touch::Ctor("(Ljava/lang/Object;)V"),
        }
    };
}

pub fn specs() -> Vec<StubClass> {
    vec![
        StubClass {
            name: "com/aacsla/bluray/mc/MCException",
            family: Family::Aacsla,
            iface: false,
            extra: 0,
            sup: Some("java/lang/Exception"),
            ifaces: &[],
            fields: &[],
            methods: &[],
            ctors: &[
                ("()V", CtorBehavior::ExceptionSuper),
                ("(Ljava/lang/String;)V", CtorBehavior::ExceptionSuper),
            ],
            touch: Touch::Ctor("()V"),
        },
        event_class!("com/aacsla/bluray/mc/MCEvent", "java/util/EventObject"),
        event_class!("com/aacsla/bluray/mc/MCStartEvent", "com/aacsla/bluray/mc/MCEvent"),
        event_class!("com/aacsla/bluray/mc/MCStopEvent", "com/aacsla/bluray/mc/MCEvent"),
        event_class!(
            "com/aacsla/bluray/mc/MCMAvailableEvent",
            "com/aacsla/bluray/mc/MCEvent"
        ),
        event_class!(
            "com/aacsla/bluray/mc/CompleteTransactionEvent",
            "com/aacsla/bluray/mc/MCEvent"
        ),
        event_class!(
            "com/aacsla/bluray/mc/MCCancelEvent",
            "com/aacsla/bluray/mc/MCStopEvent"
        ),
        event_class!(
            "com/aacsla/bluray/mc/MCCompleteEvent",
            "com/aacsla/bluray/mc/MCStopEvent"
        ),
        event_class!(
            "com/aacsla/bluray/mc/MCErrorEvent",
            "com/aacsla/bluray/mc/MCStopEvent"
        ),
        StubClass {
            name: "com/aacsla/bluray/mc/MCEventListener",
            family: Family::Aacsla,
            iface: true,
            extra: 0,
            sup: None,
            ifaces: &[],
            fields: &[],
            methods: &[StubMethod {
                name: "MCMStatusChanged",
                desc: "(Lcom/aacsla/bluray/mc/MCEvent;)V",
                extra: 0,
                behavior: Behavior::Abstract,
            }],
            ctors: &[],
            touch: Touch::None,
        },
        StubClass {
            name: "com/aacsla/bluray/mc/MCOT",
            family: Family::Aacsla,
            iface: true,
            extra: 0,
            sup: None,
            ifaces: &[],
            fields: &[],
            methods: &[
                StubMethod {
                    name: "getFreeSpace",
                    desc: "()J",
                    extra: 0,
                    behavior: Behavior::Abstract,
                },
                StubMethod {
                    name: "getMajorMcotId",
                    desc: "()Ljava/lang/String;",
                    extra: 0,
                    behavior: Behavior::Abstract,
                },
                StubMethod {
                    name: "getMCMMCOTInfo",
                    desc: "()Ljava/lang/String;",
                    extra: 0,
                    behavior: Behavior::Abstract,
                },
                StubMethod {
                    name: "getMinorMcotId",
                    desc: "()Ljava/lang/String;",
                    extra: 0,
                    behavior: Behavior::Abstract,
                },
            ],
            ctors: &[],
            touch: Touch::None,
        },
        StubClass {
            name: "com/aacsla/bluray/mc/MCProgress",
            family: Family::Aacsla,
            iface: true,
            extra: 0,
            sup: None,
            ifaces: &[],
            fields: &[
                StubField {
                    name: "COPYING",
                    desc: "I",
                    cval: Some(ConstVal::Int(1)),
                },
                StubField {
                    name: "STOPPED",
                    desc: "I",
                    cval: Some(ConstVal::Int(2)),
                },
            ],
            methods: &[
                StubMethod {
                    name: "copied",
                    desc: "()J",
                    extra: 0,
                    behavior: Behavior::Abstract,
                },
                StubMethod {
                    name: "getState",
                    desc: "()I",
                    extra: 0,
                    behavior: Behavior::Abstract,
                },
                StubMethod {
                    name: "remaining",
                    desc: "()J",
                    extra: 0,
                    behavior: Behavior::Abstract,
                },
            ],
            ctors: &[],
            touch: Touch::None,
        },
        StubClass {
            name: "com/aacsla/bluray/mc/ManagedCopy",
            family: Family::Aacsla,
            iface: false,
            extra: ACCESS_FINAL,
            sup: Some("java/lang/Object"),
            ifaces: &[],
            fields: &[
                StubField {
                    name: "BDJKEEP_FULL",
                    desc: "I",
                    cval: Some(ConstVal::Int(1)),
                },
                StubField {
                    name: "BDJKEEP_LIMITED",
                    desc: "I",
                    cval: Some(ConstVal::Int(2)),
                },
                StubField {
                    name: "BDJKEEP_TERMINATE",
                    desc: "I",
                    cval: Some(ConstVal::Int(3)),
                },
            ],
            methods: &[
                    StubMethod {
                        name: "getInstance",
                        desc: "()Lcom/aacsla/bluray/mc/ManagedCopy;",
                        extra: bdj_corelib::emitter::ACCESS_STATIC,
                        behavior: Behavior::Fault,
                    },
                    StubMethod {
                        name: "addMCEventListener",
                        desc: "(Lcom/aacsla/bluray/mc/MCEventListener;)V",
                        extra: 0,
                        behavior: Behavior::Fault,
                    },
                    StubMethod {
                        name: "removeMCEventListener",
                        desc: "(Lcom/aacsla/bluray/mc/MCEventListener;)V",
                        extra: 0,
                        behavior: Behavior::Fault,
                    },
                    StubMethod {
                        name: "cancelCopy",
                        desc: "()Z",
                        extra: 0,
                        behavior: Behavior::Fault,
                    },
                    StubMethod {
                        name: "completeTransaction",
                        desc: "(Ljava/lang/String;Ljava/lang/String;Ljava/lang/String;Ljava/lang/String;Ljava/lang/String;Ljava/lang/String;Ljava/lang/String;)V",
                        extra: 0,
                        behavior: Behavior::Fault,
                    },
                    StubMethod {
                        name: "getBDJKeepMode",
                        desc: "()I",
                        extra: 0,
                        behavior: Behavior::Fault,
                    },
                    StubMethod {
                        name: "getContentCertID",
                        desc: "()[B",
                        extra: 0,
                        behavior: Behavior::Fault,
                    },
                    StubMethod {
                        name: "getContentID",
                        desc: "()Ljava/lang/String;",
                        extra: 0,
                        behavior: Behavior::Fault,
                    },
                    StubMethod {
                        name: "getCoupon",
                        desc: "()Ljava/lang/String;",
                        extra: 0,
                        behavior: Behavior::Fault,
                    },
                    StubMethod {
                        name: "getDealManifest",
                        desc: "()Ljava/lang/String;",
                        extra: 0,
                        behavior: Behavior::Fault,
                    },
                    StubMethod {
                        name: "getDefaultURL",
                        desc: "()Ljava/net/URL;",
                        extra: 0,
                        behavior: Behavior::Fault,
                    },
                    StubMethod {
                        name: "getMajorMcotId",
                        desc: "()Ljava/lang/String;",
                        extra: 0,
                        behavior: Behavior::Fault,
                    },
                    StubMethod {
                        name: "getMCMNonce",
                        desc: "()Ljava/lang/String;",
                        extra: 0,
                        behavior: Behavior::Fault,
                    },
                    StubMethod {
                        name: "getMCOTList",
                        desc: "()[Lcom/aacsla/bluray/mc/MCOT;",
                        extra: 0,
                        behavior: Behavior::Fault,
                    },
                    StubMethod {
                        name: "getMcotOfferInfo",
                        desc: "()Ljava/lang/String;",
                        extra: 0,
                        behavior: Behavior::Fault,
                    },
                    StubMethod {
                        name: "getMCOTParams",
                        desc: "()Ljava/lang/String;",
                        extra: 0,
                        behavior: Behavior::Fault,
                    },
                    StubMethod {
                        name: "getMCUi",
                        desc: "()Ljava/lang/String;",
                        extra: 0,
                        behavior: Behavior::Fault,
                    },
                    StubMethod {
                        name: "getMinorMcotId",
                        desc: "()Ljava/lang/String;",
                        extra: 0,
                        behavior: Behavior::Fault,
                    },
                    StubMethod {
                        name: "getOffer",
                        desc: "()Ljava/lang/String;",
                        extra: 0,
                        behavior: Behavior::Fault,
                    },
                    StubMethod {
                        name: "getSessionId",
                        desc: "()Ljava/lang/String;",
                        extra: 0,
                        behavior: Behavior::Fault,
                    },
                    StubMethod {
                        name: "getStatus",
                        desc: "()Ljava/lang/String;",
                        extra: 0,
                        behavior: Behavior::Fault,
                    },
                    StubMethod {
                        name: "InvokeMCM",
                        desc: "()V",
                        extra: 0,
                        behavior: Behavior::Fault,
                    },
                    StubMethod {
                        name: "IsMCMSupported",
                        desc: "()Z",
                        extra: 0,
                        behavior: Behavior::Fault,
                    },
                    StubMethod {
                        name: "makeCopy",
                        desc: "()Lcom/aacsla/bluray/mc/MCProgress;",
                        extra: 0,
                        behavior: Behavior::Fault,
                    },
                    StubMethod {
                        name: "verifyOffers",
                        desc: "(Ljava/lang/String;)[Ljava/lang/String;",
                        extra: 0,
                        behavior: Behavior::Fault,
                    },
                    StubMethod {
                        name: "verifyPermission",
                        desc: "(Ljava/lang/String;Ljava/lang/String;)Z",
                        extra: 0,
                        behavior: Behavior::Fault,
                    },
            ],
            ctors: &[("()V", CtorBehavior::Fault)],
            touch: Touch::Ctor("()V"),
        },
        StubClass {
            name: "com/aacsla/bluray/mt/MCMTransaction",
            family: Family::Aacsla,
            iface: true,
            extra: 0,
            sup: None,
            ifaces: &[],
            fields: &[StubField {
                name: "offers",
                desc: "Ljava/lang/String;",
                cval: None,
            }],
            methods: &[StubMethod {
                name: "completeTransaction",
                desc: "(Ljava/lang/String;Ljava/lang/String;Ljava/lang/String;Ljava/lang/String;Ljava/lang/String;)V",
                extra: 0,
                behavior: Behavior::Abstract,
            }],
            ctors: &[],
            touch: Touch::None,
        },
        StubClass {
            name: "com/aacsla/bluray/online/ContentAttribute",
            family: Family::Aacsla,
            iface: false,
            extra: 0,
            sup: Some("java/lang/Object"),
            ifaces: &[],
            fields: &[],
            methods: &[StubMethod {
                name: "getContentCertID",
                desc: "()[B",
                extra: 0,
                behavior: Behavior::Fault,
            }],
            ctors: &[("()V", CtorBehavior::Plain)],
            touch: Touch::Ctor("()V"),
        },
        StubClass {
            name: "com/aacsla/bluray/online/DeviceAttribute",
            family: Family::Aacsla,
            iface: false,
            extra: 0,
            sup: Some("java/lang/Object"),
            ifaces: &[],
            fields: &[],
            methods: &[StubMethod {
                name: "getDeviceBindingID",
                desc: "()[B",
                extra: 0,
                behavior: Behavior::Fault,
            }],
            ctors: &[("()V", CtorBehavior::Plain)],
            touch: Touch::Ctor("()V"),
        },
        StubClass {
            name: "com/aacsla/bluray/online/MediaAttribute",
            family: Family::Aacsla,
            iface: false,
            extra: 0,
            sup: Some("java/lang/Object"),
            ifaces: &[],
            fields: &[],
            methods: &[
                StubMethod {
                    name: "getPMSN",
                    desc: "()[B",
                    extra: 0,
                    behavior: Behavior::Fault,
                },
                StubMethod {
                    name: "getVolumeID",
                    desc: "()[B",
                    extra: 0,
                    behavior: Behavior::Fault,
                },
            ],
            ctors: &[("()V", CtorBehavior::Plain)],
            touch: Touch::Ctor("()V"),
        },
        StubClass {
            name: "com/aacsla/bluray/online/EnablePermission",
            family: Family::Aacsla,
            iface: false,
            extra: 0,
            sup: Some("java/lang/Object"),
            ifaces: &[],
            fields: &[],
            methods: &[
                StubMethod {
                    name: "checkPermission",
                    desc: "()Z",
                    extra: 0,
                    behavior: Behavior::Fault,
                },
                StubMethod {
                    name: "getNonce",
                    desc: "()[B",
                    extra: 0,
                    behavior: Behavior::Fault,
                },
                StubMethod {
                    name: "isCacheable",
                    desc: "()Z",
                    extra: 0,
                    behavior: Behavior::Fault,
                },
                StubMethod {
                    name: "setPermission",
                    desc: "([B)Z",
                    extra: 0,
                    behavior: Behavior::Fault,
                },
            ],
            ctors: &[("(I)V", CtorBehavior::Fault)],
            touch: Touch::Ctor("(I)V"),
        },
    ]
}
