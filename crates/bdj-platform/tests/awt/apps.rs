use std::sync::{Arc, Mutex};

use bdj_disc::bdmv::{AppName, AppProfile, BdjoApp};
use bdj_platform::bluray::vfs::PlatformVfs;
use bdj_platform::MockNavigator;

use crate::driver::{expect, launch};
use crate::support::harness;

const XLET: &str = "awt/AppsXlet";

fn word(text: &str) -> i32 {
    text.bytes().fold(0, |v, b| (v << 8) | i32::from(b))
}

#[test]
fn applications_are_described_as_the_title_lists_them() {
    let mut h = harness();
    let name = |lang: &str, name: &str| AppName { lang: lang.into(), name: name.into() };
    h.session.app_table().publish(vec![BdjoApp {
        control_code: 1,
        app_type: 1,
        org_id: 1,
        app_id: 2,
        profiles: vec![AppProfile { profile_number: 2, major_version: 1, minor_version: 0, micro_version: 3 }],
        priority: 7,
        binding: 3,
        visibility: 0,
        names: vec![name("eng", "Menu"), name("fra", "Carte")],
        icon_locator: "icon".into(),
        icon_flags: 5,
        base_dir: "00001".into(),
        classpath_extension: "/00002;/00003".into(),
        initial_class: "awt.AppsXlet".into(),
        params: Vec::new(),
    }]);
    launch(&mut h, XLET, "apps", 2);
    for line in [
        "more false",
        "id 10002 1 7",
        "name Menu,Carte,2",
        "org.dvb.application.LanguageNotAvailableException",
        "profiles mhp.profile.enhanced_broadcast+mhp.profile.interactive_broadcast",
        "version 1.0.3",
        "org.dvb.application.IllegalProfileParameterException",
        "flags truefalsetruetrue",
        "base 00001 /00002+/00003 null",
        "icon bd://JAR:00001/icon {0, 2}",
        "stranger null",
        "running 0",
    ] {
        expect(&mut h, line);
    }
}

#[test]
fn settings_come_from_the_player_until_an_application_writes_them() {
    let mut h = harness();
    let mut nav = MockNavigator::with_synthetic_app(0, 0, "none");
    nav.psrs.extend([(13, 255), (16, word("jpn")), (17, 0xFF_FFFF), (18, word("eng")), (19, word("US"))]);
    h.open(Arc::new(Mutex::new(nav)));
    launch(&mut h, XLET, "settings", 2);
    for line in [
        "fresh false",
        "Preference:User Language[eng]",
        "Preference:User Language Audio[jpn]",
        "Preference:User Language Subtitles[]",
        "Preference:Country Code[US]",
        "Preference:Parental Rating[]",
        "Preference:User Name[]",
        "changed User Language",
        "Preference:User Language[deu,fra,eng,ita]2",
        "supported fra+eng",
        "bogus",
    ] {
        expect(&mut h, line);
    }
}

#[test]
fn clips_on_the_disc_are_enabled_and_updates_are_refused() {
    let mut h = harness();
    let disc = bdj_vm::MemoryVfs::new();
    disc.insert("/BDMV/STREAM/00001.m2ts", vec![0]);
    h.set_platform_vfs(Arc::new(PlatformVfs::new(Arc::new(disc))));
    launch(&mut h, XLET, "clips", 2);
    for line in ["clips truefalsefalse 0 true", "org.bluray.vfs.PreparingFailedException"] {
        expect(&mut h, line);
    }
}

#[test]
fn disc_addresses_are_read_and_written() {
    let mut h = harness();
    launch(&mut h, XLET, "locators", 2);
    let refused = |url: &str| format!("{url} org.davic.net.InvalidLocatorException");
    for line in [
        "bd://1a null,26,-1,-1,-1,-1,null,-1 ".to_string(),
        "bd://0123456789abcdef0123456789ABCDEF.2.PLAYLIST:00010.ITEM:00003.MARK:00004 \
         0123456789abcdef0123456789ABCDEF,2,10,3,4,-1,null,-1 "
            .into(),
        "bd://PLAYLIST:00010.A1:2&P:3 null,-1,10,-1,-1,-1,null,-1 A1:2+P:3".into(),
        "bd://JAR:00002/a/b.png null,-1,-1,-1,-1,2,/a/b.png,-1 ".into(),
        "bd://SOUND:7f null,-1,-1,-1,-1,-1,null,127 ".into(),
        refused("bd://SOUND:80"),
        refused("bd://"),
        refused("bd://2."),
        refused("bd://PLAYLIST:02000"),
        refused("bd://PLAYLIST:00001.X:1"),
        refused("dvb://1"),
        "bd://1a.PLAYLIST:00010.MARK:00005.V1:1&P:3".into(),
        "bd://1a.PLAYLIST:00010.ITEM:00007.MARK:00005.V1:1&P:3".into(),
        "bd://JAR:00003".into(),
        "same true".into(),
    ] {
        expect(&mut h, &line);
    }
}
