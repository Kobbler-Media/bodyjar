//! Applications launched from the disc's own BDJO record, on a 2.0 disc. gen.sh builds the classes.
#![allow(dead_code)]

use bdj_platform::lifecycle::AppSpec;

use crate::conformance_harness::ConformanceHarness;
use crate::disc_factory;
use crate::fixture_disc;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Family {
    Lifecycle,
    Havi,
    Keys,
}

impl Family {
    /// Written to the disc's BDJO. The launch reads it back from there.
    pub fn xlet(self) -> &'static str {
        match self {
            Family::Lifecycle => "menus/LifecycleXlet",
            Family::Havi => "menus/HaviXlet",
            Family::Keys => "menus/KeysXlet",
        }
    }

    pub fn pfx(self) -> &'static str {
        match self {
            Family::Lifecycle => "lc",
            Family::Havi => "hv",
            Family::Keys => "ky",
        }
    }

    pub fn done_line(self) -> String {
        format!("{}:done", self.pfx())
    }

    pub fn disc_bits(self) -> disc_factory::DiscProfileBits {
        disc_factory::DiscProfileBits::standard_2_0()
    }

    pub fn fixture_classes(self) -> Vec<(&'static str, Vec<u8>)> {
        match self {
            Family::Lifecycle => vec![(
                "menus/LifecycleXlet",
                include_bytes!("classes/menus/LifecycleXlet.class").to_vec(),
            )],
            Family::Havi => vec![
                (
                    "menus/HaviXlet",
                    include_bytes!("classes/menus/HaviXlet.class").to_vec(),
                ),
                (
                    "menus/HaviXlet$1",
                    include_bytes!("classes/menus/HaviXlet$1.class").to_vec(),
                ),
                (
                    "menus/HaviXlet$FocusRep",
                    include_bytes!("classes/menus/HaviXlet$FocusRep.class").to_vec(),
                ),
            ],
            Family::Keys => vec![
                (
                    "menus/KeysXlet",
                    include_bytes!("classes/menus/KeysXlet.class").to_vec(),
                ),
                (
                    "menus/KeysXlet$1",
                    include_bytes!("classes/menus/KeysXlet$1.class").to_vec(),
                ),
                (
                    "menus/KeysXlet$FocusRep",
                    include_bytes!("classes/menus/KeysXlet$FocusRep.class").to_vec(),
                ),
                (
                    "menus/KeysXlet$KeyRep",
                    include_bytes!("classes/menus/KeysXlet$KeyRep.class").to_vec(),
                ),
                (
                    "menus/KeysXlet$ActRep",
                    include_bytes!("classes/menus/KeysXlet$ActRep.class").to_vec(),
                ),
            ],
        }
    }

    pub fn unsigned_jar(self) -> Vec<u8> {
        include_bytes!("jars/unsigned.jar").to_vec()
    }

    /// One BDJO and one playlist with a single item.
    pub fn disc_image(self) -> Vec<u8> {
        self.disc_image_with_class(self.xlet())
    }

    pub fn disc_image_with_class(self, class: &str) -> Vec<u8> {
        let index = disc_factory::index_bytes_ex(
            &self.disc_bits(),
            "00001",
            "00001",
            &["00001"],
        );
        let bdjo = fixture_disc::bdjo_bytes("00001", &["00800"], class, 1);
        let mpls = fixture_disc::mpls_bytes(&[("00800", 0, 45_000)], 1);
        let files: Vec<(&str, Vec<u8>)> = vec![
            ("BDMV/index.bdmv", index),
            ("BDMV/MovieObject.bdmv", disc_factory::movie_object_bytes()),
            (
                Box::leak("BDMV/BDJO/00001.bdjo".to_string().into_boxed_str()) as &str,
                bdjo,
            ),
            (
                Box::leak("BDMV/PLAYLIST/00800.mpls".to_string().into_boxed_str()) as &str,
                mpls,
            ),
        ];
        disc_factory::build_image(&files)
    }

    /// Waits until the application is paused and has printed its done line.
    pub fn launch(self) -> DiscLaunch {
        let mut ch = ConformanceHarness::new(&self.disc_image(), self.fixture_classes())
            .expect("the factory-minted image opens through the full path");
        let (oid, aid, xlet_class) = ch
            .disc_app("00001")
            .expect("the disc's BDJO inventory carries the app");
        let spec = AppSpec {
            oid,
            aid,
            xlet_class,
            home: "/bd/home".to_string(),
            args: vec![],
            scope: None,
        };
        let ctx = ch
            .load_app_disc_policy(&spec, &self.unsigned_jar(), &bdj_platform::signing::TrustList::empty())
            .expect("the app loads from the disc launch");
        ch.harness.init_app(ctx);
        assert!(
            ch.harness.wait_state(ctx, 3, std::time::Duration::from_secs(60)),
            "init did not reach PAUSED"
        );
        assert!(
            ch.harness.wait_for(
                |h| h.captured().lines().any(|l| l == self.done_line()),
                std::time::Duration::from_secs(60)
            ),
            "the xlet never finished; captured:\n{:?}",
            ch.harness.captured().lines().collect::<Vec<_>>()
        );
        DiscLaunch { ch, ctx, spec }
    }
}

pub struct DiscLaunch {
    pub ch: ConformanceHarness,
    pub ctx: bdj_vm::mem::JRef,
    /// Built from the disc's BDJO record.
    pub spec: AppSpec,
}