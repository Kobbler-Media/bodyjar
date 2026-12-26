use std::sync::Arc;

use bdj_disc::bdmv::HdmvCommand;
use bdj_hdmv::registers::psr;
use bdj_hdmv::vm::insn::*;
use bdj_hdmv::vm::{ButtonPage, HdmvEvent, HdmvVm, HdmvVmError};

use crate::support::cmd::{self, Op::*};
use crate::support::disc::{bdj, hdmv, index, movie};

const SECOND: i64 = 90_000;

fn vm(objects: Vec<Vec<HdmvCommand>>) -> HdmvVm {
    let index = index(hdmv(0), hdmv(0), vec![hdmv(1), bdj("00007")]);
    let mut vm = HdmvVm::new(index, movie(objects));
    vm.enter_first_play().unwrap();
    assert_eq!(vm.poll().unwrap(), Some(HdmvEvent::JumpObject { object: 0 }));
    vm
}

fn drain(vm: &mut HdmvVm) -> Vec<HdmvEvent> {
    std::iter::from_fn(|| vm.poll().unwrap()).collect()
}

/// Runs commands as a button, with object 0 waiting on playlist 1.
fn vm_with_button(commands: Vec<HdmvCommand>) -> HdmvVm {
    let mut vm = vm(vec![vec![cmd::play(1), cmd::mov(9, 1)], vec![cmd::mov(8, 1), cmd::resume()]]);
    drain(&mut vm);
    assert!(vm.run_buttons(commands.into()));
    vm
}

#[test]
fn compares_skip_the_next_command_when_false() {
    let cases = [
        (BC, 0b111, 0b101, true),
        (BC, 0b110, 0b101, false),
        (EQ, 4, 4, true),
        (EQ, 4, 5, false),
        (NE, 4, 5, true),
        (GE, 5, 5, true),
        (GT, 5, 5, false),
        (LE, 5, 5, true),
        (LT, 0x8000_0000, 1, false),
    ];
    for (opt, dst, src, holds) in cases {
        let mut vm = vm(vec![vec![cmd::compare(opt, Imm(dst), Imm(src)), cmd::mov(1, 1)]]);
        drain(&mut vm);
        assert_eq!(vm.gpr(1) == 1, holds, "option {opt}: {dst} against {src}");
    }
}

#[test]
fn goto_and_break_move_the_program_counter() {
    let mut vm = vm(vec![vec![cmd::goto(2), cmd::mov(1, 1), cmd::mov(2, 1), cmd::brk(), cmd::mov(3, 1)]]);
    assert_eq!(drain(&mut vm), [HdmvEvent::End]);
    assert_eq!((vm.gpr(1), vm.gpr(2), vm.gpr(3)), (0, 1, 0));
}

#[test]
fn stream_commands_update_the_stream_registers() {
    // (command, registers to preset, expected PSRs)
    let on = 0x8000_0000;
    type Case = (&'static str, HdmvCommand, Vec<(u32, u32)>);
    let cases: Vec<Case> = vec![
        (
            "audio, subtitle on, IG and angle",
            cmd::system(SET_STREAM, Imm(on | 3 << 16 | 0xc000 | 5), Imm(on | 2 << 16 | 0x8000 | 4)),
            vec![
                (psr::PRIMARY_AUDIO, 3),
                (psr::PG_STREAM, 0x8fff_0005),
                (psr::IG_STREAM, 2),
                (psr::ANGLE, 4),
            ],
        ),
        (
            "nothing flagged only turns subtitles off",
            cmd::system(SET_STREAM, Imm(3 << 16 | 5), Imm(2 << 16 | 4)),
            vec![(psr::PRIMARY_AUDIO, 0xff), (psr::PG_STREAM, 0x0fff_0fff), (psr::ANGLE, 1)],
        ),
        (
            "stream numbers from registers 1 and 2",
            cmd::system(SET_STREAM, Gpr(on | 1 << 16 | 0x8000 | 2), Imm(0)),
            vec![(psr::PRIMARY_AUDIO, 0x11), (psr::PG_STREAM, 0x0fff_0022)],
        ),
        (
            "secondary video, size, audio and PiP subtitles",
            cmd::system(SET_SEC_STREAM, Imm(0xc085_0007), Imm(0xc006_e009)),
            vec![(psr::SECONDARY_STREAMS, 0xc500_0706), (psr::PG_STREAM, 0xc009_0fff)],
        ),
        ("output mode is ignored below profile 5", cmd::system(SET_OUTPUT_MODE, Imm(1), Nil), vec![(22, 0)]),
        ("UHD register", cmd::system(SET_PSR103, Imm(77), Nil), vec![(103, 77)]),
        (
            "button and page preset by a movie object",
            cmd::system(SET_BUTTON_PAGE, Imm(on | 12), Imm(on | 3)),
            vec![(psr::SELECTED_BUTTON, 12), (psr::MENU_PAGE, 3)],
        ),
    ];
    for (name, command, expected) in cases {
        let mut vm = vm(vec![vec![cmd::mov(1, 0x11), cmd::mov(2, 0x22), command]]);
        assert_eq!(drain(&mut vm), [HdmvEvent::End], "{name}");
        for (reg, want) in expected {
            assert_eq!(vm.psr(reg), want, "{name}: PSR{reg}");
        }
    }
}

#[test]
fn output_mode_follows_the_command_on_a_3d_player() {
    let mut vm = vm(vec![vec![cmd::system(SET_OUTPUT_MODE, Imm(1), Nil)]]);
    vm.registers_mut().psr_write(psr::PROFILE, 0x13_0240);
    drain(&mut vm);
    assert_eq!(vm.psr(psr::STEREO_STATUS), 1);
}

#[test]
fn buttons_drive_the_menu_and_playback() {
    use HdmvEvent::*;
    let page = |page, button, skip_out_effects| {
        SetButtonPage(ButtonPage { page, button, skip_out_effects })
    };
    let cases: Vec<(HdmvCommand, Vec<HdmvEvent>)> = vec![
        (cmd::enable(4), vec![EnableButton(4), ButtonEnd]),
        (cmd::disable(4), vec![DisableButton(4), ButtonEnd]),
        (cmd::system(POPUP_OFF, Nil, Nil), vec![PopupOff, ButtonEnd]),
        (cmd::system(STILL_ON, Nil, Nil), vec![Still(true), ButtonEnd]),
        (cmd::system(STILL_OFF, Nil, Nil), vec![Still(false), ButtonEnd]),
        (cmd::set_page(2), vec![page(Some(2), None, false), ButtonEnd]),
        (cmd::set_button(9), vec![page(None, Some(9), false), ButtonEnd]),
        (
            cmd::system(SET_BUTTON_PAGE, Imm(0), Imm(0xc000_0001)),
            vec![page(Some(1), None, true), ButtonEnd],
        ),
        (cmd::link(LINK_PI, 3), vec![LinkPlayItem(3), ButtonEnd]),
        (cmd::link(LINK_MK, 6), vec![LinkMark(6), ButtonEnd]),
    ];
    for (command, expected) in cases {
        let mut vm = vm_with_button(vec![command]);
        assert_eq!(drain(&mut vm), expected);
        assert!(vm.is_playing(), "the movie object still waits on its playlist");
    }
}

#[test]
fn page_changes_and_links_end_the_button_program() {
    for command in [cmd::set_page(1), cmd::set_button(1), cmd::link(LINK_PI, 0), cmd::link(LINK_MK, 0)] {
        let mut vm = vm_with_button(vec![command, cmd::mov(1, 1)]);
        drain(&mut vm);
        assert_eq!(vm.gpr(1), 0);
    }
}

#[test]
fn menu_commands_do_nothing_in_a_movie_object() {
    let menu_only = vec![
        cmd::enable(1),
        cmd::disable(1),
        cmd::system(POPUP_OFF, Nil, Nil),
        cmd::system(STILL_ON, Nil, Nil),
        cmd::link(LINK_PI, 1),
        cmd::link(LINK_MK, 1),
        cmd::terminate(),
        cmd::mov(1, 1),
    ];
    let mut vm = vm(vec![menu_only]);
    assert_eq!(drain(&mut vm), [HdmvEvent::End]);
    assert_eq!(vm.gpr(1), 1);
}

#[test]
fn a_button_cannot_change_the_playlist() {
    let mut vm = vm_with_button(vec![cmd::play(2)]);
    assert_eq!(drain(&mut vm), [HdmvEvent::ButtonEnd]);
    assert!(vm.is_playing());
    assert_eq!(vm.crit().len(), 1);
}

#[test]
fn play_commands_carry_their_start_point() {
    let cases = [
        (cmd::play(5), None, None),
        (cmd::play_at(PLAY_PL_PI, 5, 2), Some(2), None),
        (cmd::play_at(PLAY_PL_PM, 5, 3), None, Some(3)),
    ];
    for (command, playitem, mark) in cases {
        let mut vm = vm(vec![vec![command]]);
        assert_eq!(drain(&mut vm), [HdmvEvent::PlayPl { pl_ref: 5, playitem, mark }]);
        assert!(!vm.is_running() && vm.is_playing());
    }
}

#[test]
fn terminate_playlist_continues_the_movie_object() {
    let mut vm = vm_with_button(vec![cmd::terminate(), cmd::mov(1, 1)]);
    assert_eq!(drain(&mut vm), [HdmvEvent::TerminatePlaylist, HdmvEvent::End]);
    assert_eq!((vm.gpr(1), vm.gpr(9)), (0, 1));
}

#[test]
fn resume_continues_right_after_the_call() {
    let mut vm = vm(vec![
        vec![cmd::jump(CALL_OBJECT, 1), cmd::mov(1, 1), cmd::mov(2, 1)],
        vec![cmd::mov(3, 1), cmd::resume(), cmd::mov(4, 1)],
    ]);
    assert_eq!(
        drain(&mut vm),
        [
            HdmvEvent::CallObject { object: 1 },
            HdmvEvent::JumpObject { object: 1 },
            HdmvEvent::Resume,
            HdmvEvent::End
        ]
    );
    assert_eq!([1, 2, 3, 4].map(|r| vm.gpr(r)), [1, 1, 1, 0]);
}

#[test]
fn a_call_from_a_button_resumes_the_playlist_and_its_registers() {
    let mut vm = vm(vec![vec![cmd::play(1)], vec![cmd::resume()]]);
    drain(&mut vm);
    let regs = vm.registers_mut();
    for (reg, value) in [(psr::PLAYLIST, 1), (psr::TIME, 4500), (psr::SELECTED_BUTTON, 7)] {
        regs.psr_write(reg, value);
    }
    vm.run_buttons(Arc::new([cmd::jump(CALL_TITLE, 1)]));
    assert_eq!(vm.poll().unwrap(), Some(HdmvEvent::CallTitle { title: 1 }));
    assert_eq!(vm.psr(psr::TITLE), 1);
    vm.registers_mut().psr_write(psr::TIME, 1);
    assert_eq!(drain(&mut vm), [HdmvEvent::JumpObject { object: 1 }, HdmvEvent::ResumePlaylist]);
    assert_eq!(vm.psr(psr::TITLE), 0xffff);
    assert_eq!(vm.psr(psr::TIME), 4500);
    assert_eq!(vm.psr(psr::SELECTED_BUTTON), 7);
    assert!(vm.is_playing());
}

#[test]
fn a_menu_call_keeps_the_object_only_if_it_intends_to_resume() {
    for (intends, expected) in [(true, HdmvEvent::ResumePlaylist), (false, HdmvEvent::End)] {
        let mut objects = movie(vec![vec![cmd::play(1)], vec![cmd::resume()]]);
        objects.objects[0].resume_intention_flag = intends;
        let mut vm = HdmvVm::new(index(hdmv(0), hdmv(1), vec![]), objects);
        vm.enter_first_play().unwrap();
        drain(&mut vm);
        vm.suspend_playlist();
        vm.enter_top_menu().unwrap();
        assert_eq!(drain(&mut vm).last(), Some(&expected));
    }
}

#[test]
fn a_title_jump_discards_the_suspended_object() {
    let mut vm = vm(vec![
        vec![cmd::jump(CALL_OBJECT, 2)],
        vec![cmd::resume()],
        vec![cmd::jump(JUMP_TITLE, 1)],
    ]);
    assert_eq!(drain(&mut vm).last(), Some(&HdmvEvent::End));
    assert_eq!(vm.crit(), ["resume without a suspended object"]);
}

#[test]
fn invalid_targets_fall_through() {
    let cases = [(JUMP_OBJECT, 9), (CALL_OBJECT, 9), (JUMP_TITLE, 9), (CALL_TITLE, 9)];
    for (opt, target) in cases {
        let mut vm = vm(vec![vec![cmd::jump(opt, target), cmd::mov(1, 1)]]);
        assert_eq!(drain(&mut vm), [HdmvEvent::End]);
        assert_eq!((vm.gpr(1), vm.crit().len()), (1, 1), "option {opt}");
    }
}

#[test]
fn a_bdj_title_ends_the_hdmv_program() {
    let mut vm = vm(vec![vec![cmd::jump(JUMP_TITLE, 2), cmd::mov(1, 1)]]);
    let landed = HdmvEvent::LandedBdjo { title: 2, bdjo_name: "00007".into() };
    assert_eq!(drain(&mut vm), [HdmvEvent::JumpTitle { title: 2 }, landed]);
    assert_eq!(vm.gpr(1), 0);
}

#[test]
fn the_navigation_timer_counts_down_and_jumps() {
    let set_timer = |object, seconds| cmd::system(SET_NV_TIMER, Imm(object), Imm(seconds));
    let start = |commands| {
        let mut vm = vm(vec![commands, vec![cmd::mov(1, 1)]]);
        vm.tick(SECOND);
        drain(&mut vm);
        vm
    };

    let mut vm = start(vec![set_timer(1, 10), cmd::play(1)]);
    assert_eq!(vm.psr(psr::NAV_TIMER), 10);
    vm.tick(SECOND * 11 - SECOND / 2);
    assert_eq!(vm.psr(psr::NAV_TIMER), 1);
    assert_eq!(drain(&mut vm), []);
    vm.tick(SECOND * 11);
    assert_eq!(drain(&mut vm), [HdmvEvent::JumpObject { object: 1 }, HdmvEvent::End]);
    assert_eq!((vm.psr(psr::NAV_TIMER), vm.gpr(1)), (0, 1));
    assert!(!vm.is_playing());

    for (name, commands) in [
        ("cancelled", vec![set_timer(1, 10), set_timer(0, 0), cmd::play(1)]),
        ("invalid object", vec![set_timer(9, 10), cmd::play(1)]),
        ("too long", vec![set_timer(1, 301), cmd::play(1)]),
    ] {
        let mut vm = start(commands);
        vm.tick(SECOND * 1000);
        assert_eq!(drain(&mut vm), [], "{name}");
    }
}

#[test]
fn an_unknown_command_is_reported_once_and_skipped() {
    let mut bad = cmd::brk();
    bad.branch = 9;
    let mut vm = vm(vec![vec![bad, cmd::mov(1, 1)]]);
    let error = vm.poll().unwrap_err();
    assert!(matches!(error, HdmvVmError::UnsupportedCommand { object: Some(0), pc: 0, opt: 9, .. }));
    assert_eq!(drain(&mut vm), [HdmvEvent::End]);
    assert_eq!(vm.gpr(1), 1);
}

#[test]
fn a_program_that_never_ends_is_stopped() {
    for commands in [vec![cmd::goto(0)], vec![cmd::jump(JUMP_OBJECT, 0)]] {
        let mut vm = vm(vec![commands]);
        let error = std::iter::repeat_with(|| vm.poll()).find_map(Result::err);
        assert!(matches!(error, Some(HdmvVmError::InfiniteProgram { .. })));
        assert_eq!(vm.poll(), Ok(None));
    }
}

#[test]
fn an_immediate_operand_is_never_stored_to() {
    let cases = [(Gpr(1), Imm(2), (2, 0)), (Imm(2), Gpr(1), (5, 0))];
    for (dst, src, expected) in cases {
        let mut vm = vm(vec![vec![cmd::mov(1, 5), cmd::set(SWAP, dst, src)]]);
        drain(&mut vm);
        assert_eq!((vm.gpr(1), vm.gpr(2)), expected);
        assert_eq!(vm.crit(), ["store to an immediate operand"]);
    }
}

#[test]
fn registers_read_through_operands() {
    let mut vm = vm(vec![vec![
        cmd::set(MOVE, Gpr(1), Psr(psr::TITLE)),
        cmd::set(MOVE, Psr(psr::TITLE), Imm(3)),
        cmd::set(MOVE, Gpr(0x1000), Imm(3)),
    ]]);
    drain(&mut vm);
    assert_eq!((vm.gpr(1), vm.psr(psr::TITLE)), (0xffff, 0xffff));
    assert_eq!(
        vm.crit(),
        [
            "store to a PSR is not allowed",
            "read of invalid register 0x1000",
            "store to invalid register 0x1000"
        ]
    );
}
