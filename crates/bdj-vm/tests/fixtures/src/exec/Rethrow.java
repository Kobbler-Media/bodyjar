package exec;

import java.util.Arrays;
import java.util.Collections;
import java.util.Comparator;
import java.util.HashMap;
import java.util.Hashtable;
import java.util.Vector;

/** Exceptions that Java code called by a native throws. */
public class Rethrow {
    static class Mine extends IllegalStateException {
        final int code;

        Mine(int code) {
            super("mine " + code);
            this.code = code;
        }
    }

    static final Mine SHARED = new Mine(7);

    static class Angry implements Comparator<Object> {
        public int compare(Object a, Object b) {
            throw SHARED;
        }

        public String toString() {
            throw SHARED;
        }

        public int hashCode() {
            throw SHARED;
        }

        public boolean equals(Object o) {
            throw SHARED;
        }
    }

    /** Throws through two natives: its comparator converts an object to text. */
    static class Nested implements Comparator<Object> {
        public int compare(Object a, Object b) {
            return String.valueOf(new Angry()).length();
        }
    }

    static void perform(int which) {
        Object[] two = {"b", "a"};
        switch (which) {
            case 0:
                new Hashtable<Object, Object>().put(new Angry(), "x");
                break;
            case 1:
                Arrays.sort(two, new Angry());
                break;
            case 2:
                Collections.sort(new Vector<Object>(Arrays.asList(two)), new Angry());
                break;
            case 3:
                String.valueOf(new Angry());
                break;
            case 4:
                new StringBuffer().append(new Angry());
                break;
            case 5:
                new HashMap<Object, Object>().put(new Angry(), "x");
                break;
            case 6:
                new Vector<Object>(Arrays.asList(two)).indexOf(new Angry());
                break;
            case 7:
                Arrays.sort(two, new Nested());
                break;
            default:
                throw new IllegalArgumentException();
        }
    }

    /** One digit per case: 1 for the very object thrown. */
    static String natives() {
        StringBuilder seen = new StringBuilder();
        for (int i = 0; i < 8; i++) {
            try {
                perform(i);
                seen.append('-');
            } catch (Mine e) {
                seen.append(e == SHARED ? '1' : '2');
            } catch (Throwable t) {
                seen.append('[').append(t.getClass().getName()).append(']');
            }
        }
        return seen.toString();
    }

    static class Thrower {
        void fail() {
            throw new Mine(42);
        }

        static void failStatic() {
            throw new Mine(42);
        }
    }

    static native void call(Thrower target);

    static int caught() {
        try {
            call(new Thrower());
            return 0;
        } catch (Mine e) {
            return e.getMessage().equals("mine 42") ? e.code : -1;
        }
    }

    static native void outer();

    /** Between two natives. */
    static void between() {
        call(new Thrower());
    }

    static int caughtNested() {
        try {
            outer();
            return 0;
        } catch (Mine e) {
            return e.getMessage().equals("mine 42") ? e.code : -1;
        }
    }

    public static void main(String[] args) {
        System.out.println(natives());
    }
}
