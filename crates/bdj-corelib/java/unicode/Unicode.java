import java.io.ByteArrayOutputStream;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.ArrayList;
import java.util.List;
import java.util.function.IntUnaryOperator;

/** Writes the character properties behind java.lang.Character: {@code java Unicode.java ../../src/unicode.bin}. */
class Unicode {
    static final ByteArrayOutputStream OUT = new ByteArrayOutputStream();
    static final int END = Character.MAX_CODE_POINT + 1;

    static void number(int n) {
        for (; (n & ~127) != 0; n >>>= 7) {
            OUT.write(n & 127 | 128);
        }
        OUT.write(n);
    }

    static int properties(int c) {
        return Character.getType(c) | (Character.isMirrored(c) ? 32 : 0) | Character.getDirectionality(c) + 1 << 6;
    }

    static boolean fits(int[] run, int c, int offset) {
        return offset == run[3] && (c - run[1] == run[2] || run[0] == run[1] && c - run[1] == 2);
    }

    /**
     * Runs of code points as start, last, stride (1 or 2) and what is added to each to give its value, for those
     * where it is not {@code none}.
     */
    static void offsets(IntUnaryOperator value, IntUnaryOperator none) {
        List<int[]> runs = new ArrayList<>();
        int[] run = {-9, -9, 1, 0};
        for (int c = 0; c < END; c++) {
            int v = value.applyAsInt(c);
            if (v == none.applyAsInt(c)) {
                continue;
            }
            if (fits(run, c, v - c)) {
                run[2] = c - run[1];
                run[1] = c;
            } else {
                runs.add(run = new int[] {c, c, 1, v - c});
            }
        }
        number(runs.size());
        int last = 0;
        for (int[] r : runs) {
            number(r[0] - last);
            number(r[1] - r[0] << 1 | r[2] - 1);
            number(r[3] << 1 ^ r[3] >> 31);
            last = r[0];
        }
    }

    public static void main(String[] args) throws Exception {
        List<int[]> runs = new ArrayList<>();
        for (int c = 0; c < END; c++) {
            if (runs.isEmpty() || runs.getLast()[1] != properties(c)) {
                runs.add(new int[] {c, properties(c)});
            }
        }
        number(runs.size());
        int last = 0;
        for (int[] r : runs) {
            number(r[0] - last);
            number(r[1]);
            last = r[0];
        }
        offsets(Character::getNumericValue, c -> -1);
        offsets(Character::toUpperCase, c -> c);
        offsets(Character::toLowerCase, c -> c);
        offsets(Character::toTitleCase, Character::toUpperCase);
        Files.write(Path.of(args[0]), OUT.toByteArray());
    }
}
