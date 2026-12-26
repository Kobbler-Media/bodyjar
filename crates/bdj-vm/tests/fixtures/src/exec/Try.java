package exec;

/** Exception dispatch. javac cannot emit jsr/ret, so hand.rs covers that separately. */
public class Try {

    public static class Exc extends RuntimeException {}

    public static class SubExc extends Exc {}

    public static class RtExc extends RuntimeException {}

    public static class CloseExc extends RuntimeException {}

    public static class Res implements AutoCloseable {
        static int closes;
        final boolean boom;

        Res(boolean boom) {
            this.boom = boom;
        }

        public void close() {
            closes++;
            if (boom) {
                throw new CloseExc();
            }
        }
    }

    public static int basic() {
        try {
            throw new RtExc();
        } catch (RtExc e) {
            return 1;
        }
    }

    public static int hierarchy(int mode) {
        try {
            if (mode == 0) {
                throw new SubExc();
            }
            if (mode == 1) {
                throw new RtExc();
            }
            return 0;
        } catch (Exc e) {
            return 1;
        } catch (RuntimeException e) {
            return 2;
        }
    }

    public static int nested(int mode) {
        try {
            try {
                if (mode == 0) {
                    throw new SubExc();
                }
                if (mode == 1) {
                    throw new Exc();
                }
            } catch (SubExc e) {
                return 1;
            }
        } catch (Exc e) {
            return 10;
        }
        return 0;
    }

    public static int multiCatch(int mode) {
        try {
            if (mode == 0) {
                throw new SubExc();
            }
            if (mode == 1) {
                throw new CloseExc();
            }
            return 0;
        } catch (SubExc | CloseExc e) {
            return 1;
        }
    }

    public static int multiCatchNoMatch() {
        try {
            throw new Exc();
        } catch (SubExc | CloseExc e) {
            return 1;
        }
    }

    public static int finallyDup(int mode) {
        int r = 0;
        try {
            r = 1;
            if (mode == 2) {
                return 7;
            }
        } finally {
            r += 100;
        }
        return r;
    }

    public static int finallyDupThrow() {
        int r = 0;
        try {
            r = 1;
            throw new RtExc();
        } finally {
            r += 100;
        }
    }

    public static int finallyThrowNormal() {
        try {
            return 5;
        } finally {
            throw new CloseExc();
        }
    }

    public static int finallyThrowBody() {
        try {
            throw new SubExc();
        } finally {
            throw new CloseExc();
        }
    }

    public static int tryResource(int mode) {
        Res.closes = 0;
        int r = 0;
        try (Res res = new Res(mode == 2)) {
            if (mode == 1) {
                throw new RtExc();
            }
            r = 3;
        } catch (RtExc e) {
            return 10 + Res.closes;
        } catch (CloseExc e) {
            return 20 + Res.closes;
        }
        return 30 + r + Res.closes;
    }

    static int leaf(int mode) {
        if (mode == 1) {
            throw new SubExc();
        }
        return 1;
    }

    static int mid(int mode) {
        return leaf(mode) + 1;
    }

    public static int chain(int mode) {
        try {
            return mid(mode);
        } catch (Exc e) {
            return 100;
        }
    }

    public static int rethrow() {
        try {
            try {
                throw new SubExc();
            } catch (Exc e) {
                throw e;
            }
        } catch (SubExc e) {
            return 1;
        }
    }

    public static int athrowNull(int mode) {
        Throwable t = mode == 0 ? null : new RtExc();
        try {
            throw (RuntimeException) t;
        } catch (NullPointerException e) {
            return 1;
        } catch (RuntimeException e) {
            return 2;
        }
    }

    public static int catchThrowable() {
        try {
            throw new RtExc();
        } catch (Throwable t) {
            return 1;
        }
    }

    public static int uncaught() {
        throw new Exc();
    }

    public static int mirrorNativeThrow() {
        try {
            throw new ArithmeticException();
        } catch (ArithmeticException e) {
            return 1;
        }
    }

    static int traceLeaf() {
        throw new Exc();
    }

    public static int traceProbe() {
        return traceLeaf();
    }
}