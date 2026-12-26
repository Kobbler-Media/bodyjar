use bdj_hdmv::ig::{CompositionObject, CompositionState, Effect, UiModel, NO_BUTTON};
use bdj_hdmv::{IgTiming, Key, Rect};

use crate::stage::{author, row, with_commands, Stage, FRAME};
use crate::support::{cmd, ig};

const SECOND: i64 = 90_000;

#[test]
fn button_animations_loop_or_hold() {
    for (repeat, expected) in [(true, [4, 5, 6, 4, 5]), (false, [4, 5, 6, 6, 6])] {
        let mut button = ig::button(1, 0, 0);
        button.selected = ig::frames(4, 6, repeat);
        let mut stage = Stage::pages(vec![ig::page(0, vec![button])]);
        for (frame, color) in expected.into_iter().enumerate() {
            assert_eq!(stage.color(0, 0), color, "repeat {repeat}, frame {frame}");
            stage.wait(1);
        }
    }
}

#[test]
fn animation_speed_follows_the_page_and_video_rates() {
    // (frame rate code, page rate code, ticks per animation frame, rounded up)
    let cases = [(1, 0, 3754), (2, 0, 3750), (3, 0, 3600), (4, 0, 3003), (6, 1, 3600), (7, 0, 1502)];
    for (frame_rate, code, ticks) in cases {
        let mut button = ig::button(1, 0, 0);
        button.selected = ig::frames(4, 6, true);
        let mut page = ig::page(0, vec![button]);
        page.animation_frame_rate_code = code;
        let mut composition = ig::composition(vec![page]);
        composition.frame_rate = frame_rate;
        let mut stage = Stage::show(composition);
        stage.wait_ticks(ticks - 1);
        assert_eq!(stage.color(0, 0), 4, "rate {frame_rate}/{code}");
        stage.wait_ticks(1);
        assert_eq!(stage.color(0, 0), 5, "rate {frame_rate}/{code}");
    }
}

#[test]
fn commands_wait_for_the_activated_animation() {
    let mut buttons = row(2);
    buttons[0] = with_commands(buttons[0].clone(), vec![cmd::mov(1, 1)]);
    buttons[0].activated = ig::frames(4, 6, false);
    let mut stage = Stage::pages(vec![ig::page(0, buttons)]);
    stage.session.key(Key::Enter);
    for color in [4, 5, 6] {
        assert_eq!((stage.color(0, 0), stage.gpr(1)), (color, 0));
        assert!(!stage.session.key(Key::Right), "input waits too");
        stage.wait(1);
    }
    assert_eq!(stage.gpr(1), 1);
    stage.wait(1);
    assert_eq!(stage.color(0, 0), 2);
    assert!(stage.session.key(Key::Right));
}

fn effect(object: u16, crop: Option<Rect>) -> Effect {
    let objects = vec![CompositionObject { object, x: 50, y: 0, crop }];
    Effect { duration: FRAME as u32, palette: 1, objects }
}

#[test]
fn transitions_play_out_then_in_and_block_input() {
    let go = with_commands(ig::button(1, 0, 0), vec![cmd::set_page(1)]);
    let mut first = ig::page(0, vec![go]);
    first.out_effects = vec![effect(4, None), effect(5, None)];
    let mut second = ig::page(1, row(2));
    second.in_effects = vec![effect(6, Some(Rect::new(0, 0, 5, 5)))];
    let mut stage = Stage::pages(vec![first, second]);
    stage.session.key(Key::Enter);
    for (color, cropped) in [(0x14, false), (0x15, false), (0x16, true)] {
        assert_eq!((stage.color(50, 0), stage.color(0, 0)), (color, 0));
        assert_eq!(stage.color(56, 0) == 0, cropped);
        assert!(!stage.session.key(Key::Right) && stage.session.buttons().is_empty());
        stage.wait(1);
    }
    assert_eq!((stage.colors(2), stage.color(50, 0)), (vec![2, 1], 0));
    assert!(stage.session.key(Key::Right));
}

#[test]
fn user_inactivity_returns_to_page_zero_or_closes_a_popup() {
    let go = || with_commands(ig::button(1, 0, 0), vec![cmd::set_page(1)]);
    for ui_model in [UiModel::AlwaysOn, UiModel::Popup] {
        let mut composition =
            ig::composition(vec![ig::page(0, vec![go()]), ig::page(1, row(2))]);
        composition.ui_model = ui_model;
        composition.user_timeout = SECOND as u32;
        let mut stage = Stage::show(composition);
        stage.session.key(Key::Popup);
        stage.session.key(Key::Enter);
        stage.wait_ticks(SECOND - 1);
        stage.session.key(Key::Right);
        stage.wait_ticks(SECOND);
        assert_eq!(stage.page(), 1, "input restarts the timeout");
        stage.wait_ticks(1);
        assert_eq!(stage.session.menu_state().visible, ui_model == UiModel::AlwaysOn);
        if ui_model == UiModel::AlwaysOn {
            assert_eq!(stage.page(), 0);
        }
    }
}

#[test]
fn a_display_set_waits_for_its_pts() {
    let mut stage = Stage::new();
    stage.session.begin_ig_stream(IgTiming::AtPts);
    for payload in author(ig::composition(vec![ig::page(0, row(1))])).payloads() {
        stage.session.feed_ig(&payload, 1000);
    }
    stage.session.tick(5000, Some(999));
    assert!(!stage.session.menu_state().visible);
    stage.session.tick(5001, Some(1000));
    assert!(stage.session.menu_state().visible);
}

#[test]
fn the_selection_timeout_activates_the_default_button() {
    // (default_activated, register that ends up set)
    for (default, fired) in [(2, Some(2)), (0xfffe, Some(1)), (NO_BUTTON, None), (77, None)] {
        let buttons =
            row(2).into_iter().map(|b| { let id = b.id.into(); with_commands(b, vec![cmd::mov(id, 1)]) });
        let mut page = ig::page(0, buttons.collect());
        page.default_activated = default;
        let mut composition = ig::composition(vec![page]);
        composition.selection_timeout = Some(100);
        let mut stage = Stage::show(composition);
        stage.session.tick(1, Some(99));
        assert_eq!((stage.gpr(1), stage.gpr(2)), (0, 0));
        stage.session.tick(2, Some(100));
        let set = [1, 2].into_iter().find(|&r| stage.gpr(r) == 1);
        assert_eq!(set, fired, "default {default:#x}");
        stage.session.tick(FRAME * 9, Some(200));
        assert!(!stage.session.key(Key::Right), "selection is over");
    }
}

#[test]
fn the_composition_timeout_removes_the_menu() {
    let mut composition = ig::composition(vec![ig::page(0, row(1))]);
    composition.composition_timeout = Some(100);
    let mut stage = Stage::show(composition);
    stage.session.tick(1, Some(99));
    assert_eq!(stage.color(0, 0), 2);
    stage.session.tick(2, Some(100));
    assert_eq!(stage.color(0, 0), 0);
    assert!(!stage.session.menu_state().visible);
}

#[test]
fn only_a_new_epoch_resets_the_page_and_selection() {
    let go = with_commands(ig::button(1, 0, 0), vec![cmd::set_page(1)]);
    let composition = ig::composition(vec![ig::page(0, vec![go]), ig::page(1, row(3))]);
    let cases = [
        (CompositionState::Normal, (1, 3)),
        (CompositionState::AcquisitionPoint, (1, 3)),
        (CompositionState::EpochContinue, (1, 3)),
        (CompositionState::EpochStart, (0, 1)),
    ];
    for (state, expected) in cases {
        let mut stage = Stage::show(composition.clone());
        for key in [Key::Enter, Key::Right, Key::Right] {
            assert!(stage.session.key(key));
        }
        stage.session.take_dirty();
        let mut repeat = author(composition.clone());
        repeat.composition.state = state;
        stage.feed_more(&repeat);
        assert_eq!((stage.page(), stage.selected()), expected, "{state:?}");
        let unchanged = state != CompositionState::EpochStart;
        assert_eq!(stage.session.take_dirty().is_empty(), unchanged, "{state:?} repaint");
    }
}
