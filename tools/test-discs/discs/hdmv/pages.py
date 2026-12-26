"""An always-on menu: pages, page effects, animation, overlap groups, numbers, auto-action and a loop."""

from testdiscs import navigation as nav
from testdiscs.media import Recipe
from testdiscs.menu import Effect, Group, Page
from testdiscs.theme import Theme

MAIN, SCENES, SETUP, WAIT = range(4)


def menu():
    theme = Theme()
    main_panel = theme.panel(620, 560, "MAIN MENU")
    scene_panel = theme.panel(1080, 420, "SCENES")
    slide = [Effect(0.12, [(main_panel, x, 240)], palette=1) for x in (0, 40, 80)]
    leave = [Effect(0.12, [(main_panel, x, 240)], palette=1) for x in (80, 40, 0)]

    def button(*arguments, **options):
        return Group([theme.button(*arguments, selected_sound=0, activated_sound=1, **options)])

    main = Page(MAIN, [
        button(1, 220, 380, "PLAY", [nav.jump_title(1)], up=4, down=2),
        button(2, 220, 480, "SCENES", [nav.set_page(SCENES)], up=1, down=3, pulse=True),
        button(3, 220, 580, "SETUP", [nav.set_page(SETUP, button=31)], up=2, down=4),
        button(4, 220, 680, "WAIT", [nav.set_page(WAIT)], up=3, down=1),
    ], selected=1, effects_in=slide, effects_out=leave, window=(0, 240, 700, 560), animation=5)

    def scene(number, column, row):
        id = 10 + number
        return button(
            id, 180 + 500 * column, 380 + 120 * row, f"SCENE {number}",
            [nav.assign("move", nav.gpr(1), number - 1), nav.jump_title(2)],
            left=id - column, right=id + 1 - column, up=id - 2 * row,
            down=id + 2 if row == 0 else 20, number=number,
        )

    scenes = Page(SCENES, [
        scene(1, 0, 0), scene(2, 1, 0), scene(3, 0, 1), scene(4, 1, 1),
        button(20, 180, 640, "BACK", [nav.set_page(MAIN, button=2)], up=13),
    ], selected=11, effects_in=[Effect(0.2, [(scene_panel, 120, 260)], palette=1)], window=(120, 260, 1080, 420))

    english = theme.button(31, 700, 400, "AUDIO ENG", [
        nav.set_stream(audio=2), nav.disable_button(31), nav.enable_button(32)], down=33)
    french = theme.button(32, 700, 400, "AUDIO FRA", [
        nav.set_stream(audio=1), nav.disable_button(32), nav.enable_button(31)], down=33)
    setup = Page(SETUP, [
        Group([english, french]),
        Group([theme.button(33, 700, 500, "BACK", [nav.set_page(MAIN, button=3, effects=False)], up=31)]),
    ])
    # An auto-action button runs its commands as soon as it is selected.
    wait = Page(WAIT, [
        Group([theme.button(41, 700, 500, "RETURNING", [
            nav.assign("add", nav.gpr(2), 1), nav.set_page(SETUP, button=33)], auto=True)]),
    ], selected=41)
    theme.menu.pages = [main, scenes, setup, wait]
    return theme.menu.encode()


def build(disc):
    intro = disc.clip("00000", Recipe(2, "smptehdbars"))
    loop = disc.clip("00001", Recipe(40, "smptehdbars", audio={"eng": 330, "fra": 550}, menu=menu()))
    movie = disc.clip("00002", Recipe(8, audio={"eng": 440, "fra": 660}))
    disc.simple_playlist("00000", intro)
    disc.simple_playlist("00001", loop)
    disc.simple_playlist("00002", movie, chapters=(0, 2, 4, 6))
    disc.sounds(880, 1320)
    disc.navigation(nav.Index(nav.Hdmv(0), nav.Hdmv(1, interactive=True), [nav.Hdmv(2), nav.Hdmv(3)], 6, 1), [
        nav.MovieObject([nav.play(0), nav.jump_object(1)], menu_call_masked=True),
        nav.MovieObject([nav.play(1), nav.goto(0)]),
        nav.MovieObject([nav.play(2), nav.jump_object(1)]),
        nav.MovieObject([nav.play_mark(2, nav.gpr(1)), nav.jump_object(1)]),
    ])
