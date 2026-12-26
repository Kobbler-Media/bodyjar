use bdj_hdmv::ig::{UiModel, NO_BUTTON};
use bdj_hdmv::session::MenuState;
use bdj_hdmv::uo::{UoMask, UserOp};
use bdj_hdmv::{Key, Rect, SessionEvent};

use crate::stage::{row, with_commands, Stage};
use crate::support::{cmd, ig};

#[test]
fn a_menu_opens_on_page_zero_with_a_selected_button() {
    let mut page = ig::page(0, row(3));
    page.default_selected = 2;
    let mut stage = Stage::new();
    stage.feed(&crate::stage::author(ig::composition(vec![page])));
    assert_eq!(stage.colors(3), [1, 2, 1]);
    assert_eq!((stage.page(), stage.selected()), (0, 2));
    let state = MenuState { visible: true, popup_available: false };
    assert_eq!(stage.events(), [SessionEvent::Menu(state)]);
}

#[test]
fn the_first_enabled_button_is_selected_when_the_default_is_unusable() {
    for default in [NO_BUTTON, 99] {
        let mut page = ig::page(0, row(3));
        page.default_selected = default;
        page.bogs[0].default_valid = NO_BUTTON;
        assert_eq!(Stage::pages(vec![page]).selected(), 2);
    }
}

#[test]
fn arrow_keys_follow_neighbours_and_play_their_sound() {
    let mut buttons = row(3);
    buttons[0].down = 3;
    buttons[2].up = 1;
    buttons[1].selected_sound = 7;
    let mut stage = Stage::pages(vec![ig::page(0, buttons)]);
    let steps = [
        (Key::Right, true, 2),
        (Key::Right, true, 3),
        (Key::Right, false, 3),
        (Key::Up, true, 1),
        (Key::Left, false, 1),
        (Key::Down, true, 3),
    ];
    for (i, (key, moved, selected)) in steps.into_iter().enumerate() {
        assert_eq!(stage.session.key(key), moved, "step {i}");
        assert_eq!(stage.selected(), selected, "step {i}");
        let highlighted: Vec<u32> = (1..=3).map(|id| if id == selected { 2 } else { 1 }).collect();
        assert_eq!(stage.colors(3), highlighted, "step {i}");
    }
    assert_eq!(stage.events(), [SessionEvent::SoundEffect(7)]);
}

#[test]
fn a_neighbour_reference_reaches_the_enabled_button_of_its_group() {
    let page = |valid| {
        let mut page = ig::page(0, row(1));
        page.bogs[0].buttons[0].right = 2;
        page.bogs.push(ig::bog(valid, vec![ig::button(2, 20, 0), ig::button(3, 20, 0)]));
        page
    };
    for (valid, expected) in [(2, 2), (3, 3), (NO_BUTTON, 1)] {
        let mut stage = Stage::pages(vec![page(valid)]);
        stage.session.key(Key::Right);
        assert_eq!(stage.selected(), expected, "enabled button {valid}");
    }
}

#[test]
fn enter_shows_the_activated_look_and_runs_the_commands() {
    let mut buttons = row(2);
    buttons[0] = with_commands(buttons[0].clone(), vec![cmd::mov(1, 5)]);
    buttons[0].activated_sound = 3;
    let mut stage = Stage::pages(vec![ig::page(0, buttons)]);
    assert!(stage.session.key(Key::Enter));
    assert_eq!(stage.gpr(1), 5);
    assert_eq!(stage.colors(2), [3, 1]);
    assert_eq!(stage.events(), [SessionEvent::SoundEffect(3)]);
    stage.wait(1);
    assert_eq!(stage.colors(2), [2, 1]);
}

#[test]
fn numbers_select_buttons() {
    let mut buttons = row(3);
    buttons[1].numeric = 2;
    buttons[2].numeric = 15;
    let mut stage = Stage::pages(vec![ig::page(0, buttons)]);
    assert!(!stage.session.key(Key::Digit(9)));
    assert!(stage.session.key(Key::Digit(2)));
    assert_eq!(stage.selected(), 2);
    assert!(stage.session.select_number(15));
    assert_eq!(stage.selected(), 3);
}

#[test]
fn pointer_hits_select_and_activate() {
    let buttons = row(3)
        .into_iter()
        .map(|b| {
            let id = b.id.into();
            with_commands(b, vec![cmd::set(3, cmd::Op::Gpr(id), cmd::Op::Imm(1))])
        })
        .collect();
    let mut stage = Stage::pages(vec![ig::page(0, buttons)]);
    let misses = [(10, 0), (19, 9), (20, 10), (300, 1000), (5000, 5000)];
    for (x, y) in misses {
        assert!(!stage.session.select_at(x, y) && !stage.session.activate_at(x, y), "{x},{y}");
    }
    assert!(stage.session.select_at(29, 9));
    assert_eq!((stage.selected(), stage.gpr(2)), (2, 0));
    assert!(stage.session.select_at(20, 0), "hovering the selected button still hits it");
    assert!(stage.session.activate_at(20, 0));
    stage.wait(1);
    assert!(stage.session.activate_at(45, 5));
    assert_eq!((stage.selected(), stage.gpr(2), stage.gpr(3)), (3, 1, 1));
}

#[test]
fn the_button_list_matches_what_can_be_hit() {
    let mut buttons = row(4);
    buttons[1].numeric = 8;
    buttons[2].selected = ig::still(0xffff);
    buttons[3].x = 315;
    let mut page = ig::page(0, buttons);
    page.bogs.push(ig::bog(NO_BUTTON, vec![ig::button(9, 100, 0)]));
    let stage = Stage::pages(vec![page]);
    let list: Vec<_> =
        stage.session.buttons().iter().map(|b| (b.id, b.rect, b.selected, b.number)).collect();
    assert_eq!(
        list,
        [
            (1, Rect::new(0, 0, 10, 10), true, None),
            (2, Rect::new(20, 0, 10, 10), false, Some(8)),
            (4, Rect::new(315, 0, 5, 10), false, None),
        ]
    );
}

#[test]
fn the_top_button_wins_where_two_overlap() {
    let mut stage =
        Stage::pages(vec![ig::page(0, vec![ig::button(1, 0, 0), ig::button(2, 5, 0)])]);
    stage.session.select_at(7, 3);
    assert_eq!(stage.selected(), 2);
    stage.session.select_at(2, 3);
    assert_eq!(stage.selected(), 1);
}

#[test]
fn a_popup_opens_and_closes_on_the_popup_key() {
    let mut composition = ig::composition(vec![ig::page(0, row(2))]);
    composition.ui_model = UiModel::Popup;
    let mut stage = Stage::new();
    stage.feed(&crate::stage::author(composition));
    let state = |visible| SessionEvent::Menu(MenuState { visible, popup_available: true });
    assert_eq!(stage.events(), [state(false)]);
    assert_eq!(stage.colors(2), [0, 0]);
    assert!(!stage.session.key(Key::Right) && !stage.session.activate_at(0, 0));
    assert!(stage.session.buttons().is_empty());

    assert!(stage.session.key(Key::Popup));
    assert_eq!((stage.events(), stage.colors(2)), (vec![state(true)], vec![2, 1]));
    stage.session.key(Key::Right);
    assert!(stage.session.key(Key::Popup));
    assert_eq!((stage.events(), stage.colors(2)), (vec![state(false)], vec![0, 0]));

    stage.session.key(Key::Popup);
    assert_eq!(stage.selected(), 2, "PSR10 is honoured when the page names no default");
}

#[test]
fn the_popup_key_does_nothing_for_an_always_on_menu() {
    let mut stage = Stage::pages(vec![ig::page(0, row(2))]);
    assert!(!stage.session.key(Key::Popup));
    assert_eq!(stage.colors(2), [2, 1]);
}

#[test]
fn page_masks_forbid_their_operations() {
    type Act = fn(&mut Stage) -> bool;
    let cases: [(UserOp, Act); 5] = [
        (UserOp::MoveRight, |s| s.session.key(Key::Right)),
        (UserOp::Activate, |s| s.session.key(Key::Enter)),
        (UserOp::Select, |s| s.session.select_at(20, 0)),
        (UserOp::Select, |s| s.session.key(Key::Digit(2))),
        (UserOp::SelectAndActivate, |s| s.session.activate_at(20, 0)),
    ];
    for (op, act) in cases {
        for masked in [false, true] {
            let mut buttons = row(2);
            buttons[1].numeric = 2;
            let mut page = ig::page(0, buttons);
            page.uo_mask = UoMask(if masked { 1 << (63 - op as u32) } else { 0 });
            let mut stage = Stage::pages(vec![page]);
            assert_eq!(act(&mut stage), !masked, "{op:?}, masked: {masked}");
            assert_eq!(stage.session.forbids(op), masked);
        }
    }
}

#[test]
fn only_changed_areas_are_dirty() {
    let mut stage = Stage::pages(vec![ig::page(0, row(3))]);
    stage.session.take_dirty();
    stage.session.key(Key::Right);
    let mut dirty = stage.session.take_dirty();
    dirty.sort_by_key(|r| r.x);
    assert_eq!(dirty, [Rect::new(0, 0, 10, 10), Rect::new(20, 0, 10, 10)]);
    stage.wait(100);
    assert!(stage.session.take_dirty().is_empty());
}
