//! The conversation between session and player.

use bdj_hdmv::session::Position;
use bdj_hdmv::vm::insn::*;
use bdj_hdmv::{Key, PlayFrom, SessionEvent};

use crate::stage::{author, row, with_commands, Stage};
use crate::support::cmd::{self, Op::*};
use crate::support::ig;

fn play(playlist: u32, from: PlayFrom) -> SessionEvent {
    SessionEvent::PlayPlaylist { playlist, from }
}

/// Shows a one-button menu whose button runs `commands`, over these objects.
fn menu(objects: Vec<Vec<bdj_disc::bdmv::HdmvCommand>>, commands: Vec<bdj_disc::bdmv::HdmvCommand>) -> Stage {
    let mut stage = Stage::with_objects(objects);
    let mut buttons = row(2);
    buttons[0] = with_commands(buttons[0].clone(), commands);
    stage.feed(&author(ig::composition(vec![ig::page(0, buttons)])));
    stage.events();
    stage
}

fn without_menu_state(events: Vec<SessionEvent>) -> Vec<SessionEvent> {
    events.into_iter().filter(|e| !matches!(e, SessionEvent::Menu(_))).collect()
}

#[test]
fn a_movie_object_waits_for_each_playlist() {
    let objects = vec![vec![
        cmd::play(10),
        cmd::play_at(PLAY_PL_PM, 20, 3),
        cmd::play_at(PLAY_PL_PI, 30, 4),
    ]];
    let mut stage = Stage::with_objects(objects);
    stage.wait(100);
    assert_eq!(stage.events(), []);
    let expected = [play(20, PlayFrom::Mark(3)), play(30, PlayFrom::PlayItem(4)), SessionEvent::ObjectEnded];
    for event in expected {
        stage.session.on_playlist_end();
        assert_eq!(stage.events(), [event]);
    }
    stage.session.on_playlist_end();
    assert_eq!(stage.events(), [], "nothing left to continue");
}

#[test]
fn button_programs_reach_the_player() {
    let on = 0x8000_0000;
    let subtitle = |stream, visible| bdj_hdmv::session::SubtitleStream { stream, visible };
    let cases = vec![
        (vec![cmd::link(LINK_PI, 2)], vec![SessionEvent::SeekPlayItem(2)]),
        (vec![cmd::link(LINK_MK, 5)], vec![SessionEvent::SeekMark(5)]),
        (vec![cmd::system(STILL_OFF, Nil, Nil)], vec![SessionEvent::Still(false)]),
        (
            vec![cmd::system(SET_STREAM, Imm(on | 2 << 16 | 0xc003), Imm(0))],
            vec![SessionEvent::SelectAudio(2), SessionEvent::SelectSubtitle(subtitle(3, true))],
        ),
        (vec![cmd::terminate()], vec![SessionEvent::StopPlaylist, play(7, PlayFrom::Start)]),
        (
            vec![cmd::jump(JUMP_OBJECT, 2)],
            vec![SessionEvent::StopPlaylist, play(8, PlayFrom::Start)],
        ),
        (
            vec![cmd::jump(JUMP_TITLE, 2)],
            vec![
                SessionEvent::Title(2),
                SessionEvent::StopPlaylist,
                SessionEvent::StartBdj { title: 2, bdjo_name: "00007".into() },
            ],
        ),
    ];
    for (commands, expected) in cases {
        let objects = vec![vec![cmd::play(1), cmd::play(7)], vec![cmd::resume()], vec![cmd::play(8)]];
        let mut stage = menu(objects, commands);
        stage.session.key(Key::Enter);
        assert_eq!(without_menu_state(stage.events()), expected);
    }
}

#[test]
fn leaving_a_playlist_clears_its_menu() {
    let mut stage = menu(vec![vec![cmd::play(1), cmd::play(2)], vec![]], vec![]);
    assert_eq!(stage.color(0, 0), 2);
    stage.session.take_dirty();
    stage.session.on_playlist_end();
    assert_eq!((stage.color(0, 0), stage.session.take_dirty().len()), (0, 2));
    assert!(!stage.session.menu_state().visible);
}

#[test]
fn a_menu_outlives_the_object_that_opened_it() {
    let objects = vec![vec![cmd::play(1)], vec![cmd::play(5)]];
    let mut stage = menu(objects, vec![cmd::jump(JUMP_OBJECT, 1)]);
    stage.session.on_playlist_end();
    assert_eq!(stage.events(), [SessionEvent::ObjectEnded]);
    assert_eq!(stage.color(0, 0), 2);
    stage.session.key(Key::Enter);
    assert_eq!(without_menu_state(stage.events()), [play(5, PlayFrom::Start)]);
}

#[test]
fn a_call_from_a_menu_comes_back_to_the_same_page_and_button() {
    let objects = vec![vec![cmd::play(1)], vec![cmd::play(50), cmd::resume()]];
    let mut stage = Stage::with_objects(objects);
    let program = vec![cmd::disable(3), cmd::jump(CALL_OBJECT, 1)];
    let enter = ig::page(0, vec![with_commands(ig::button(9, 0, 0), vec![cmd::set_page(1)])]);
    let mut second = row(3);
    second[1] = with_commands(second[1].clone(), program);
    let menu = author(ig::composition(vec![enter, ig::page(1, second)]));
    stage.feed(&menu);
    stage.session.key(Key::Enter);
    stage.session.key(Key::Right);
    stage.session.set_position(Position { play_item: 2, chapter: 4, time_45k: 777 });
    stage.events();

    stage.session.key(Key::Enter);
    let calls = [SessionEvent::StopPlaylist, play(50, PlayFrom::Start)];
    assert_eq!(without_menu_state(stage.events()), calls);

    stage.session.on_playlist_end();
    let resumed = play(1, PlayFrom::Resume { play_item: 2, time_45k: 777 });
    assert_eq!(without_menu_state(stage.events()), [resumed]);
    stage.feed(&menu);
    assert_eq!((stage.page(), stage.selected()), (1, 2));
    assert_eq!(stage.colors(3), [1, 2, 0], "button 3 is still disabled");
}

#[test]
fn a_menu_call_suspends_the_film_and_resume_returns_to_it() {
    let objects = vec![vec![cmd::play(1)], vec![cmd::play(2), cmd::resume()]];
    let mut stage = Stage::with_objects(objects);
    stage.session.set_position(Position { play_item: 0, chapter: 1, time_45k: 90 });
    assert_eq!(stage.session.menu_call(), Ok(true));
    assert_eq!(
        stage.events(),
        [SessionEvent::Title(0), SessionEvent::StopPlaylist, play(2, PlayFrom::Start)]
    );
    stage.session.on_playlist_end();
    let resumed = play(1, PlayFrom::Resume { play_item: 0, time_45k: 90 });
    assert_eq!(stage.events(), [SessionEvent::Title(0xffff), resumed]);
}

#[test]
fn a_masked_menu_call_is_refused() {
    use crate::support::disc::{hdmv, index, movie};
    let mut objects = movie(vec![vec![cmd::play(1)]]);
    objects.objects[0].menu_call_mask = true;
    let mut session =
        bdj_hdmv::HdmvSession::new(index(hdmv(0), hdmv(0), vec![]), objects);
    session.play_first().unwrap();
    session.take_events();
    assert_eq!(session.menu_call(), Ok(false));
    assert_eq!(session.take_events(), []);
}

#[test]
fn unknown_titles_are_an_error_and_change_nothing() {
    let mut stage = Stage::new();
    assert!(stage.session.play_title(9).is_err());
    assert_eq!(stage.events(), []);
}

#[test]
fn disc_problems_are_reported_without_stopping() {
    let mut bad = cmd::brk();
    bad.branch = 9;
    let mut stage = menu(vec![vec![cmd::play(1)]], vec![bad, cmd::mov(1, 1)]);
    stage.session.feed_ig(&[0x99, 0, 0], 0);
    stage.session.key(Key::Enter);
    let events = stage.events();
    assert_eq!(events.len(), 2);
    assert!(events.iter().all(|e| matches!(e, SessionEvent::Problem(_))));
    assert_eq!(stage.gpr(1), 1);
}

#[test]
fn host_register_changes_are_not_echoed() {
    let mut stage = Stage::new();
    stage.session.update_registers(|r| r.psr_write(1, 4));
    stage.wait(1);
    assert_eq!(stage.events(), []);
}
