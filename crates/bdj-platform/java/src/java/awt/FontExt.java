package java.awt;

import java.io.File;
import java.io.FileInputStream;
import java.io.IOException;
import java.io.InputStream;
import java.util.Locale;

/** Members of Font. */
final class FontExt {
    private static final String LOGICAL = "|dialog|dialoginput|sansserif|serif|monospaced|default|";
    private static final String[] STYLES = {"plain", "bold", "italic", "bolditalic"};

    private FontExt() {}

    static void init(Font self, Font from) {
        self.name = from.name;
        self.style = from.style;
        self.size = from.size;
        self.pointSize = from.pointSize;
        self.face = from.face;
    }

    static Font deriveFont(Font self, int style) {
        return self.deriveFont(style, self.pointSize);
    }

    static Font deriveFont(Font self, float size) {
        Font out = new Font(self);
        out.pointSize = size;
        out.size = (int) (size + 0.5f);
        return out;
    }

    static Font deriveFont(Font self, int style, float size) {
        Font out = deriveFont(self, size);
        out.style = (style & ~(Font.BOLD | Font.ITALIC)) == 0 ? style : Font.PLAIN;
        if (out.style != self.style && self.face != 0) out.face = self.siblingFace(out.style);
        return out;
    }

    static Font createFont(int format, File file) throws FontFormatException, IOException {
        InputStream in = new FileInputStream(file);
        try {
            return createFont(format, in);
        } finally {
            in.close();
        }
    }

    static Font createFont(int format, InputStream in) throws FontFormatException, IOException {
        if (format != Font.TRUETYPE_FONT && format != Font.TYPE1_FONT) {
            throw new IllegalArgumentException("font format not recognized");
        }
        Font out = format == Font.TRUETYPE_FONT ? Font.read(all(in)) : null;
        if (out == null) throw new FontFormatException("the font cannot be read");
        return out;
    }

    private static byte[] all(InputStream in) throws IOException {
        byte[] data = new byte[1 << 16];
        int n = 0;
        while (true) {
            int got = in.read(data, n, data.length - n);
            if (got < 0) break;
            n += got;
            if (n == data.length) data = copy(data, n, 2 * n);
        }
        return copy(data, n, n);
    }

    private static byte[] copy(byte[] data, int used, int length) {
        byte[] out = new byte[length];
        System.arraycopy(data, 0, out, 0, used);
        return out;
    }

    static boolean canDisplay(Font self, char c) {
        return self.canDisplay((int) c);
    }

    static boolean canDisplay(Font self, int codePoint) {
        return self.glyph(codePoint) > 0;
    }

    static int canDisplayUpTo(Font self, String text) {
        return canDisplayUpTo(self, text.toCharArray(), 0, text.length());
    }

    /** The index of the first character without a glyph, or -1. */
    static int canDisplayUpTo(Font self, char[] text, int start, int limit) {
        for (int i = start; i < limit; i++) {
            char c = text[i];
            boolean pair = c >= 0xD800 && c < 0xDC00 && i + 1 < limit && text[i + 1] >= 0xDC00 && text[i + 1] < 0xE000;
            int code = pair ? 0x10000 + (c - 0xD800 << 10) + (text[i + 1] - 0xDC00) : c;
            if (!self.canDisplay(code)) return i;
            if (pair) i++;
        }
        return -1;
    }

    static float getSize2D(Font self) {
        return self.pointSize;
    }

    static String getFamily(Font self, Locale locale) {
        if (locale == null) throw new NullPointerException("null locale doesn't mean default");
        return self.getFamily();
    }

    static String getFontName(Font self) {
        if (isLogical(self)) return self.name + "." + STYLES[self.style];
        String style = self.faceStyle();
        return style.equals("") || style.equals("Regular") ? self.faceFamily() : self.faceFamily() + " " + style;
    }

    private static boolean isLogical(Font self) {
        return self.face == 0 && LOGICAL.indexOf("|" + self.name.toLowerCase() + "|") >= 0;
    }

    static String getFontName(Font self, Locale locale) {
        if (locale == null) throw new NullPointerException("null locale doesn't mean default");
        return self.getFontName();
    }

    static String getPSName(Font self) {
        if (isLogical(self)) return self.getFontName();
        String style = self.faceStyle();
        String family = without(self.faceFamily(), ' ');
        return style.equals("") || style.equals("Regular") ? family : family + "-" + without(style, ' ');
    }

    private static String without(String s, char c) {
        StringBuffer out = new StringBuffer();
        for (int i = 0; i < s.length(); i++) {
            if (s.charAt(i) != c) out.append(s.charAt(i));
        }
        return out.toString();
    }

    static int getMissingGlyphCode(Font self) {
        return 0;
    }

    static boolean hasLayoutAttributes(Font self) {
        return false;
    }

    static boolean hasUniformLineMetrics(Font self) {
        return false;
    }

    static boolean isTransformed(Font self) {
        return false;
    }

    static boolean hasUniformLineMetrics(FontMetrics self) {
        return self.font.hasUniformLineMetrics();
    }

    static boolean equals(Font self, Object o) {
        if (!(o instanceof Font)) return false;
        Font f = (Font) o;
        return self.name.equals(f.name) && self.style == f.style && self.size == f.size && self.pointSize == f.pointSize
            && self.face == f.face;
    }

    static int hashCode(Font self) {
        return self.name.hashCode() ^ self.style ^ self.size ^ self.face << 16;
    }

    static String toString(Font self) {
        return self.getClass().getName() + "[family=" + self.getFamily() + ",name=" + self.name + ",style="
            + STYLES[self.style] + ",size=" + self.size + "]";
    }
}
