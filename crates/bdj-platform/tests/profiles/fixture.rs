//! Discs and applications for profiles 1.0, 1.1 and 2.0. PSR31 is seeded, because a disc never
//! lowers the profile. gen.sh builds the classes.
#![allow(dead_code)]

use bdj_platform::lifecycle::AppSpec;

use crate::conformance_harness::ConformanceHarness;
use crate::disc_factory;
use crate::fixture_disc;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Axis {
    P10,
    P11,
    P20,
}

impl Axis {
    /// From libbluray's player_settings.h:151-153.
    pub fn psr31(self) -> i32 {
        match self {
            Axis::P10 => 0x0000_0100,
            Axis::P11 => 0x0001_0110,
            Axis::P20 => 0x0003_0200,
        }
    }

    pub fn xlet(self) -> &'static str {
        match self {
            Axis::P10 => "profiles/Profile10Xlet",
            Axis::P11 => "profiles/Profile11Xlet",
            Axis::P20 => "profiles/Profile20Xlet",
        }
    }

    pub fn pfx(self) -> &'static str {
        match self {
            Axis::P10 => "p10",
            Axis::P11 => "p11",
            Axis::P20 => "p20",
        }
    }

    /// Profile 1.1 uses a "0200" index, because the BDMV version table has no "0110".
    pub fn disc_bits(self) -> disc_factory::DiscProfileBits {
        match self {
            Axis::P10 => disc_factory::DiscProfileBits {
                index_version: 0x3031_3030, // "0100"
                content_exist_flag: false,
                initial_output_mode: false,
            },
            Axis::P11 | Axis::P20 => disc_factory::DiscProfileBits::standard_2_0(),
        }
    }

    pub fn spec(self) -> AppSpec {
        AppSpec {
            oid: 0x0000_110B,
            aid: 0x01,
            xlet_class: self.xlet().to_string(),
            home: "/bd/home".to_string(),
            args: vec![],
            scope: None,
        }
    }

    pub fn fixture_classes(self) -> Vec<(&'static str, Vec<u8>)> {
        let probe = (
            "profiles/ProfileProbe",
            include_bytes!("classes/profiles/ProfileProbe.class").to_vec(),
        );
        let xlet = match self {
            Axis::P10 => (
                "profiles/Profile10Xlet",
                include_bytes!("classes/profiles/Profile10Xlet.class").to_vec(),
            ),
            Axis::P11 => (
                "profiles/Profile11Xlet",
                include_bytes!("classes/profiles/Profile11Xlet.class").to_vec(),
            ),
            Axis::P20 => (
                "profiles/Profile20Xlet",
                include_bytes!("classes/profiles/Profile20Xlet.class").to_vec(),
            ),
        };
        vec![probe, xlet]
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

    pub fn seeded_world(
        self,
    ) -> (ConformanceHarness, bdj_vm::mem::JRef) {
        let mut ch = ConformanceHarness::new(
            &self.disc_image(),
            self.fixture_classes(),
        )
        .expect("the factory-minted image opens through the full path");
        ch.seed_psr_setting(31, self.psr31());
        let spec = self.spec();
        let ctx = ch
            .harness
            .load_app_derived(
                &spec,
                &self.unsigned_jar(),
                &bdj_platform::signing::TrustList::empty(),
                self.psr31(),
            )
            .expect("the app loads under the seeded profile");
        (ch, ctx)
    }
}

/// The probe runs in `initXlet`.
pub fn drive(axis: Axis) -> (ConformanceHarness, bdj_vm::mem::JRef) {
    let (mut ch, ctx) = axis.seeded_world();
    ch.harness.init_app(ctx);
    assert!(
        ch.harness.wait_state(ctx, 3, std::time::Duration::from_secs(60)),
        "init did not reach PAUSED"
    );
    assert!(
        ch.harness.wait_for(
            |h| h.captured().lines().any(|l| l == format!("{}:done", axis.pfx())),
            std::time::Duration::from_secs(60)
        ),
        "the probe never finished; captured:\n{:?}",
        ch.harness.captured().lines().collect::<Vec<_>>()
    );
    (ch, ctx)
}

