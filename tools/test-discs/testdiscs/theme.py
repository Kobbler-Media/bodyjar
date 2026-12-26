"""The look shared by the authored menus."""

from .draw import Bitmap
from .menu import Button, Menu, yuva

PANEL, NORMAL, TEXT, SELECTED, DARK, ACTIVE, MARK = range(1, 8)

PALETTE = {
    PANEL: yuva(16, 24, 64, 176),
    NORMAL: yuva(48, 72, 160),
    TEXT: yuva(235, 235, 235),
    SELECTED: yuva(250, 200, 40),
    DARK: yuva(20, 20, 20),
    ACTIVE: yuva(210, 40, 40),
    MARK: yuva(40, 180, 90),
}
FADED = {index: (y, cr, cb, alpha // 3) for index, (y, cr, cb, alpha) in PALETTE.items()}


class Theme:
    """Adds labelled button artwork to a menu and hands out buttons."""

    def __init__(self, width=420, height=72, **menu):
        self.menu = Menu(palettes=[PALETTE, FADED], **menu)
        self.width, self.height = width, height

    def _face(self, label, fill, text, edge=None):
        bitmap = Bitmap(self.width, self.height, fill).text(label, 5, text)
        return self.menu.add(bitmap.frame(4, edge) if edge else bitmap)

    def panel(self, width, height, title):
        title = Bitmap(width - 40, 56, PANEL).text(title, 6, TEXT)
        return self.menu.add(Bitmap(width, height, PANEL).frame(6, NORMAL).paste(title, 20, 20))

    def button(self, id, x, y, label, commands, pulse=False, **options):
        normal = self._face(label, NORMAL, TEXT)
        selected = self._face(label, SELECTED, DARK)
        if pulse:
            for edge in (MARK, TEXT, MARK):
                last = self._face(label, SELECTED, DARK, edge)
            selected = (selected, last)
        activated = self._face(label, ACTIVE, TEXT)
        return Button(id, x, y, normal, selected, activated, commands, repeat=pulse, **options)
