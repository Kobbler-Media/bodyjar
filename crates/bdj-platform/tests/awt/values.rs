use crate::driver::{expect, launch};
use crate::support::harness;

#[test]
fn value_classes_hold_and_compare_what_they_are_given() {
    let mut h = harness();
    launch(&mut h, "awt/ValuesXlet", "", 2);
    for line in [
        "read true false false ",
        "media true false false ",
        "select true false false own",
        "context true false false own",
        "vfs true true true ",
        "apps true true true null",
        "prefs true false false ",
        "fresh org.dvb.io.persistent.FileAttributes[priority=1,permissions=\
         org.dvb.io.persistent.FileAccessPermissions[rApp=false,wApp=false,rOrg=false,wOrg=false,\
         rWorld=false,wWorld=false],expirationDate=null]",
        "unset 1",
        "set 3 5 truefalse",
        "s3d 5 org.blurayx.s3d.ui.S3DProperty[TWO_PLANES] \
         org.blurayx.uhd.ui.ColorSpaceProperty[BT.2020] MPEG4_MVC_VIDEO",
        "offset refused",
        "timer true false",
        "source player",
        "popup 461 org.bluray.ui.event.HRcEvent",
    ] {
        expect(&mut h, line);
    }
}
