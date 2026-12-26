package testdisc;

import java.awt.Graphics;

/** A 5x7 font drawn as rectangles, so frames do not depend on any player's fonts. */
public final class PixelText {
    private static final String LETTERS = "ABCDEFGHIJKLMNOPQRSTUVWXYZ0123456789-.:/=,+ ";
    private static final String[] ROWS = {
        "0E11111F111111", "1E11111E11111E", "0E11101010110E", "1E11111111111E", "1F10101E10101F", "1F10101E101010",
        "0E11101711110E", "1111111F111111", "0E04040404040E", "0702020202120C", "11121418141211", "1010101010101F",
        "111B1515111111", "11191513111111", "0E11111111110E", "1E11111E101010", "0E11111115120D", "1E11111E141211",
        "0F10100E01011E", "1F040404040404", "1111111111110E", "11111111110A04", "11111115151B11", "110A0404040A11",
        "110A0404040404", "1F01020408101F", "0E11131519110E", "040C040404040E", "0E11010608101F", "1E01010E01011E",
        "02060A121F0202", "1F101E0101110E", "0E10101E11110E", "1F010204080808", "0E11110E11110E", "0E11110F01010E",
        "0000001F000000", "00000000000C0C", "000C0C000C0C00", "01010204081010", "00001F001F0000", "00000000040408",
        "0004041F040400", "00000000000000",
    };

    private PixelText() {
    }

    public static int width(String text, int scale) {
        return text.length() * 6 * scale;
    }

    public static void draw(Graphics g, String text, int x, int y, int scale) {
        String upper = text.toUpperCase();
        for (int i = 0; i < upper.length(); i++) {
            int letter = LETTERS.indexOf(upper.charAt(i));
            String rows = ROWS[letter < 0 ? LETTERS.length() - 1 : letter];
            for (int row = 0; row < 7; row++) {
                int bits = Integer.parseInt(rows.substring(2 * row, 2 * row + 2), 16);
                for (int column = 0; column < 5; column++) {
                    if ((bits & 16 >> column) != 0) {
                        g.fillRect(x + (6 * i + column) * scale, y + row * scale, scale, scale);
                    }
                }
            }
        }
    }
}
