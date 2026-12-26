//! Xlets for the 3D and UHD player profile tests. The disc's own index selects the profile when it
//! is opened. gen.sh rebuilds the class files from src/.
#![allow(dead_code)]

use bdj_platform::lifecycle::AppSpec;

use crate::conformance_harness::ConformanceHarness;
use crate::disc_factory;
use crate::fixture_disc;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Row {
    /// Profile 5, version 2.4: a 2.x index with `content_exist_flag` set.
    ThreeD,
    /// Profile 6, version 3.1: an index version of "0300" or later.
    Uhd,
}

impl Row {
    pub fn disc_bits(self) -> disc_factory::DiscProfileBits {
        match self {
            Row::ThreeD => disc_factory::DiscProfileBits::three_d(),
            Row::Uhd => disc_factory::DiscProfileBits::uhd(),
        }
    }

    /// A 3D disc that prefers 2D output: the profile is still raised, but the 3D status register
    /// stays 0.
    pub fn two_d_output_bits() -> disc_factory::DiscProfileBits {
        disc_factory::DiscProfileBits {
            index_version: 0x3032_3030, // "0200"
            content_exist_flag: true,   // marks a 3D disc
            initial_output_mode: false,
        }
    }

    pub fn xlet(self) -> &'static str {
        match self {
            Row::ThreeD => "formats/Profile3DXlet",
            Row::Uhd => "formats/ProfileUHDXlet",
        }
    }

    pub fn pfx(self) -> &'static str {
        match self {
            Row::ThreeD => "p3d",
            Row::Uhd => "p4k",
        }
    }

    pub fn fixture_classes(self) -> Vec<(&'static str, Vec<u8>)> {
        let probe = (
            "formats/ProfileProbe",
            include_bytes!("classes/formats/ProfileProbe.class").to_vec(),
        );
        let xlet = match self {
            Row::ThreeD => (
                "formats/Profile3DXlet",
                include_bytes!("classes/formats/Profile3DXlet.class").to_vec(),
            ),
            Row::Uhd => (
                "formats/ProfileUHDXlet",
                include_bytes!("classes/formats/ProfileUHDXlet.class").to_vec(),
            ),
        };
        vec![probe, xlet]
    }

    pub fn unsigned_jar(self) -> Vec<u8> {
        include_bytes!("jars/unsigned.jar").to_vec()
    }

    pub fn disc_image_with(self, bits: &disc_factory::DiscProfileBits) -> Vec<u8> {
        self.disc_image_with_bits_and_class(bits, self.xlet())
    }

    pub fn disc_image_with_bits_and_class(
        self,
        bits: &disc_factory::DiscProfileBits,
        class: &str,
    ) -> Vec<u8> {
        let index = disc_factory::index_bytes_ex(bits, "00001", "00001", &["00001"]);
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

    /// Launches the app that the disc's own BDJO names and waits for its last line.
    pub fn launch(self, bits: &disc_factory::DiscProfileBits) -> RowLaunch {
        let image = self.disc_image_with(bits);
        let mut ch = ConformanceHarness::new(&image, self.fixture_classes())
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
            .load_app_disc_policy(
                &spec,
                &self.unsigned_jar(),
                &bdj_platform::signing::TrustList::empty(),
            )
            .expect("the app loads under the disc-derived policy");
        ch.harness.init_app(ctx);
        assert!(
            ch.harness.wait_state(ctx, 3, std::time::Duration::from_secs(60)),
            "init did not reach PAUSED"
        );
        assert!(
            ch.harness.wait_for(
                |h| h.captured()
                    .lines()
                    .any(|l| l == format!("{}:done", self.pfx())),
                std::time::Duration::from_secs(60)
            ),
            "the probe never finished; captured:\n{:?}",
            ch.harness.captured().lines().collect::<Vec<_>>()
        );
        RowLaunch { ch, ctx, spec }
    }
}

pub struct RowLaunch {
    pub ch: ConformanceHarness,
    pub ctx: bdj_vm::mem::JRef,
    /// What the disc's BDJO says about the app.
    pub spec: AppSpec,
}