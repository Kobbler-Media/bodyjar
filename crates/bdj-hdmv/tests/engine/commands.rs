use bdj_hdmv::ig::{UiModel, NO_BUTTON};
use bdj_hdmv::vm::insn::{ADD, EQ, POPUP_OFF, SET_BUTTON_PAGE};
use bdj_hdmv::{Key, SessionEvent};

use crate::stage::{row, with_commands, Stage};
use crate::support::cmd::{self, Op::*};
use crate::support::ig;

/// Two pages: button 1 on page 0 runs `commands`; page 1 holds buttons 1-3 with
/// button 2 as the default.
fn two_pages(commands: Vec<bdj_disc::bdmv::HdmvCommand>) -> Stage {
    let mut first = row(3);
    first[0] = with_commands(first[0].clone(), commands);
    let mut second = ig::page(1, row(3));
    second.default_selected = 2;
    second.palette = 1;
    Stage::pages(vec![ig::page(0, first), second])
}

#[test]
fn set_button_page_moves_between_pages_and_buttons() {
    const ON: u32 = 0x8000_0000;
    let both = |button, page| cmd::system(SET_BUTTON_PAGE, Imm(ON | button), Imm(ON | page));
    let cases = [
        ("page only", cmd::set_page(1), (1, 2)),
        ("page and button", both(3, 1), (1, 3)),
        ("page and unknown button", both(77, 1), (1, 2)),
        ("unknown page", both(3, 9), (0, 1)),
        ("current page", both(3, 0), (0, 1)),
        ("button only", cmd::set_button(3), (0, 3)),
        ("unknown button", cmd::set_button(77), (0, 1)),
    ];
    for (name, command, expected) in cases {
        let mut stage = two_pages(vec![command]);
        stage.session.key(Key::Enter);
        stage.wait(1);
        assert_eq!((stage.page(), stage.selected()), expected, "{name}");
        let base = expected.0 * 0x10;
        let colors: Vec<_> =
            (1..=3).map(|id| base + if id == expected.1 { 2 } else { 1 }).collect();
        assert_eq!(stage.colors(3), colors, "{name}");
    }
}

/// Button 1 is alone; buttons 2 and 3 share a group.
fn grouped(commands: Vec<bdj_disc::bdmv::HdmvCommand>) -> Stage {
    let mut page = ig::page(0, vec![with_commands(ig::button(1, 0, 0), commands)]);
    let mut other = ig::button(3, 20, 0);
    (other.normal, other.selected) = (ig::still(4), ig::still(5));
    page.bogs.push(ig::bog(2, vec![ig::button(2, 20, 0), other]));
    Stage::pages(vec![page])
}

#[test]
fn enabling_and_disabling_buttons_settles_the_selection() {
    let cases = [
        ("swap in the group", vec![cmd::enable(3)], 1, [2, 4]),
        ("hide a group", vec![cmd::disable(2)], 1, [2, 0]),
        ("disable a button that is not enabled", vec![cmd::disable(3)], 1, [2, 1]),
        ("disable the selected button", vec![cmd::disable(1)], 2, [0, 2]),
        ("replace the selected button", vec![cmd::set_button(2)], 2, [1, 2]),
        ("disable and re-enable it", vec![cmd::disable(1), cmd::enable(1)], 1, [2, 1]),
        ("unknown button", vec![cmd::enable(50), cmd::disable(51)], 1, [2, 1]),
        ("nothing left", vec![cmd::disable(1), cmd::disable(2)], NO_BUTTON.into(), [0, 0]),
    ];
    for (name, commands, selected, colors) in cases {
        let mut stage = grouped(commands);
        stage.session.key(Key::Enter);
        stage.wait(1);
        assert_eq!((stage.selected(), stage.colors(2)), (selected, colors.to_vec()), "{name}");
    }
}

#[test]
fn the_button_that_takes_over_the_selected_group_becomes_selected() {
    let toggle = |id, other| with_commands(ig::button(id, 0, 0), vec![cmd::enable(other)]);
    let mut page = ig::page(0, vec![]);
    page.bogs = vec![ig::bog(1, vec![toggle(1, 2), toggle(2, 1)])];
    let mut stage = Stage::pages(vec![page]);
    for expected in [2, 1, 2] {
        assert!(stage.session.key(Key::Enter));
        assert_eq!(stage.selected(), expected);
        stage.wait(1);
    }
}

#[test]
fn auto_action_buttons_fire_once_per_selection() {
    let mut buttons = row(3);
    buttons[1].auto_action = true;
    buttons[1] = with_commands(buttons[1].clone(), vec![cmd::set(ADD, Gpr(1), Imm(1))]);
    let mut stage = Stage::pages(vec![ig::page(0, buttons)]);
    assert_eq!(stage.gpr(1), 0);
    stage.session.key(Key::Right);
    stage.wait(5);
    assert_eq!(stage.gpr(1), 1);
    stage.session.key(Key::Right);
    stage.session.key(Key::Left);
    assert_eq!(stage.gpr(1), 2);
    stage.session.key(Key::Left);
    stage.session.activate_at(20, 0);
    assert_eq!(stage.gpr(1), 3, "a tap must not fire it twice");
}

#[test]
fn an_auto_action_on_page_entry_can_redirect() {
    let mut router = ig::button(1, 0, 0);
    router.auto_action = true;
    let router = with_commands(
        router,
        vec![cmd::compare(EQ, Gpr(5), Imm(0)), cmd::set_page(1), cmd::set_page(2)],
    );
    let pages = vec![ig::page(0, vec![router]), ig::page(1, row(1)), ig::page(2, row(2))];
    for (gpr, page) in [(0, 1), (1, 2)] {
        let mut stage = Stage::new();
        stage.session.update_registers(|r| r.gpr_write(5, gpr));
        stage.feed(&crate::stage::author(ig::composition(pages.clone())));
        assert_eq!(stage.page(), page);
    }
}

#[test]
fn auto_actions_that_chase_each_other_are_stopped() {
    let bounce = |to| {
        let mut b = with_commands(ig::button(1, 0, 0), vec![cmd::set_page(to)]);
        b.auto_action = true;
        b
    };
    let mut stage = Stage::new();
    let pages = vec![ig::page(0, vec![bounce(1)]), ig::page(1, vec![bounce(0)])];
    stage.feed(&crate::stage::author(ig::composition(pages)));
    assert!(stage.events().iter().any(|e| matches!(e, SessionEvent::Problem(_))));
}

#[test]
fn popup_off_closes_the_popup() {
    let button = with_commands(ig::button(1, 0, 0), vec![cmd::system(POPUP_OFF, Nil, Nil)]);
    let mut composition = ig::composition(vec![ig::page(0, vec![button])]);
    composition.ui_model = UiModel::Popup;
    let mut stage = Stage::show(composition);
    stage.session.key(Key::Popup);
    stage.session.key(Key::Enter);
    assert!(!stage.session.menu_state().visible);
    assert_eq!(stage.color(0, 0), 0);
}
