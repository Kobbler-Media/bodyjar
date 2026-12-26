"""Indexed bitmaps with a built-in 5x7 font, so menu frames never depend on host fonts."""

_GLYPHS = {
    "A": "01110 10001 10001 11111 10001 10001 10001", "B": "11110 10001 10001 11110 10001 10001 11110",
    "C": "01110 10001 10000 10000 10000 10001 01110", "D": "11110 10001 10001 10001 10001 10001 11110",
    "E": "11111 10000 10000 11110 10000 10000 11111", "F": "11111 10000 10000 11110 10000 10000 10000",
    "G": "01110 10001 10000 10111 10001 10001 01110", "H": "10001 10001 10001 11111 10001 10001 10001",
    "I": "01110 00100 00100 00100 00100 00100 01110", "J": "00111 00010 00010 00010 00010 10010 01100",
    "K": "10001 10010 10100 11000 10100 10010 10001", "L": "10000 10000 10000 10000 10000 10000 11111",
    "M": "10001 11011 10101 10101 10001 10001 10001", "N": "10001 11001 10101 10011 10001 10001 10001",
    "O": "01110 10001 10001 10001 10001 10001 01110", "P": "11110 10001 10001 11110 10000 10000 10000",
    "Q": "01110 10001 10001 10001 10101 10010 01101", "R": "11110 10001 10001 11110 10100 10010 10001",
    "S": "01111 10000 10000 01110 00001 00001 11110", "T": "11111 00100 00100 00100 00100 00100 00100",
    "U": "10001 10001 10001 10001 10001 10001 01110", "V": "10001 10001 10001 10001 10001 01010 00100",
    "W": "10001 10001 10001 10101 10101 11011 10001", "X": "10001 01010 00100 00100 00100 01010 10001",
    "Y": "10001 01010 00100 00100 00100 00100 00100", "Z": "11111 00001 00010 00100 01000 10000 11111",
    "0": "01110 10001 10011 10101 11001 10001 01110", "1": "00100 01100 00100 00100 00100 00100 01110",
    "2": "01110 10001 00001 00110 01000 10000 11111", "3": "11110 00001 00001 01110 00001 00001 11110",
    "4": "00010 00110 01010 10010 11111 00010 00010", "5": "11111 10000 11110 00001 00001 10001 01110",
    "6": "01110 10000 10000 11110 10001 10001 01110", "7": "11111 00001 00010 00100 01000 01000 01000",
    "8": "01110 10001 10001 01110 10001 10001 01110", "9": "01110 10001 10001 01111 00001 00001 01110",
    "-": "00000 00000 00000 11111 00000 00000 00000", ".": "00000 00000 00000 00000 00000 01100 01100",
    ">": "10000 01000 00100 00010 00100 01000 10000", " ": "00000 00000 00000 00000 00000 00000 00000",
}


class Bitmap:
    def __init__(self, width, height, fill=0):
        self.width, self.height = width, height
        self.rows = [bytearray([fill]) * width for _ in range(height)]

    def rect(self, x, y, width, height, colour):
        for row in self.rows[y:y + height]:
            row[x:x + width] = bytes([colour]) * len(row[x:x + width])
        return self

    def frame(self, thickness, colour):
        self.rect(0, 0, self.width, thickness, colour)
        self.rect(0, self.height - thickness, self.width, thickness, colour)
        self.rect(0, 0, thickness, self.height, colour)
        return self.rect(self.width - thickness, 0, thickness, self.height, colour)

    def paste(self, other, x, y):
        for offset, row in enumerate(other.rows):
            self.rows[y + offset][x:x + other.width] = row
        return self

    def text(self, text, scale, colour):
        x = (self.width - (6 * len(text) - 1) * scale) // 2
        y = (self.height - 7 * scale) // 2
        for index, letter in enumerate(text):
            for row, bits in enumerate(_GLYPHS[letter].split()):
                for column, bit in enumerate(bits):
                    if bit == "1":
                        self.rect(x + (6 * index + column) * scale, y + row * scale, scale, scale, colour)
        return self


def run_lengths(bitmap):
    """The RLE coding shared by presentation and interactive graphics objects."""
    out = bytearray()
    for row in bitmap.rows:
        start = 0
        while start < len(row):
            colour, end = row[start], start + 1
            while end < len(row) and row[end] == colour and end - start < 16383:
                end += 1
            length = end - start
            if colour and length < 3:
                out += bytes([colour]) * length
            else:
                kind = 0x80 if colour else 0
                out += bytes([0, kind | length]) if length < 64 else bytes([0, kind | 0x40 | length >> 8, length & 255])
                out += bytes([colour]) if colour else b""
            start = end
        out += b"\0\0"
    return bytes(out)
