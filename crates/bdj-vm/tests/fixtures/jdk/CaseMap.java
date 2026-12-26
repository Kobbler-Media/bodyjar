// Prints the JDK's per-character and String case mappings.
public class CaseMap {
    static void row(String label, String v) {
        System.out.println("jdk/case#" + label + " = " + v);
    }

    static String pairs(int lo, int hi, boolean upper) {
        StringBuilder b = new StringBuilder();
        for (int c = lo; c <= hi; c++) {
            if (b.length() > 0) b.append(' ');
            char ch = (char) c;
            char out = upper ? Character.toUpperCase(ch) : Character.toLowerCase(ch);
            b.append(String.format("%04X:%04X", c, (int) out));
        }
        return b.toString();
    }

    public static void main(String[] args) {
        String[][] ranges = {
            {"0041", "005A", "asciiUpper"},
            {"0061", "007A", "asciiLower"},
            {"00C0", "00FF", "latin1"},
            {"0100", "017F", "latinExtA"},
            {"0386", "03CE", "greek"},
            {"0400", "040F", "cyrillicA"},
            {"0410", "042F", "cyrillicB"},
            {"0430", "044F", "cyrillicC"},
            {"0450", "045F", "cyrillicD"},
        };
        for (String[] r : ranges) {
            int lo = Integer.parseInt(r[0], 16);
            int hi = Integer.parseInt(r[1], 16);
            row("upper" + r[2], pairs(lo, hi, true));
            row("lower" + r[2], pairs(lo, hi, false));
        }
        StringBuilder up = new StringBuilder();
        StringBuilder lower = new StringBuilder();
        int[] specials = {
            0x00D7,
            0x00F7,
            0x00DF,
            0x00FF,
            0x0130,
            0x0131,
            0x0138,
            0x013F, 0x0140,
            0x0145, 0x0149,
            0x0178, 0x0179, 0x017F,
            0x03C2, 0x03A3,
            0x212B,
        };
        for (int c : specials) {
            char ch = (char) c;
            up.append(String.format("%04X:%04X ", c, (int) Character.toUpperCase(ch)));
            lower.append(String.format("%04X:%04X ", c, (int) Character.toLowerCase(ch)));
        }
        row("upperSpecials", up.toString().trim());
        row("lowerSpecials", lower.toString().trim());
        row("upperLatin1", "àéîõüß".toUpperCase());
        row("lowerLatin1", "ÀÉÎÕÜ".toLowerCase());
        row("upperGreek", "αβσςΣ".toUpperCase());
        row("lowerGreekCtx", "ΑΒΣ".toLowerCase());
        row("lowerGreekSimple", "ΣΣ".toLowerCase());
        row("upperCyrillic", "абгд".toUpperCase());
        row("lowerCyrillic", "АБГД".toLowerCase());
        row("upperExtA", "āăąćĉċďđňōūž".toUpperCase());
        row("lowerExtA", "ĀĂĄĆĈĊĎŅŌŪŽ".toLowerCase());
        row("upperLigature", "ﬁ".toUpperCase());
        row("upperDotlessI", "ı".toUpperCase());
        row("lowerIdot", "İ".toLowerCase());
        row("upperSharpS", "ß".toUpperCase());
        row("locale", java.util.Locale.getDefault().toString());
        row("trUpperI", "i".toUpperCase(java.util.Locale.forLanguageTag("tr")));
        row("oovArmenian", "Ա".toUpperCase() + " " + "ա".toUpperCase());
        row("oovExtB", "ƁḂẛ".toUpperCase());
    }
}