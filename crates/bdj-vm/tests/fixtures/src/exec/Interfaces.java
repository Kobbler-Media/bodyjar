package exec;

/** Questions about default and static interface methods and nested arrays a JVM has a definite answer to. */
public class Interfaces {
    interface Top {
        default String who() { return "Top"; }
        static String made() { return "made"; }
    }
    interface Side extends Top { }
    interface Mid extends Top {
        default String who() { return "Mid"; }
    }
    interface Low extends Mid {
        default String who() { return "Low<" + Mid.super.who(); }
    }

    static class TopMid implements Top, Mid { }
    static class MidTop implements Mid, Top { }
    static class SideMid implements Side, Mid { }
    static class MidSide implements Mid, Side { }
    static class SideLowMid implements Side, Low, Mid { }
    static class Again extends MidTop implements Top { }
    static class Base implements Top { }
    static class Under extends Base implements Mid { }
    static class Own extends Under implements Side {
        public String who() { return "Own<" + super.who(); }
    }
    static class Asks implements Side {
        public String who() { return "Asks<" + Side.super.who(); }
    }

    static String all() {
        TopMid a = new TopMid();
        MidTop b = new MidTop();
        SideMid c = new SideMid();
        MidSide d = new MidSide();
        SideLowMid e = new SideLowMid();
        Again f = new Again();
        Under g = new Under();
        Own h = new Own();
        Asks k = new Asks();
        String direct = a.who() + " " + b.who() + " " + c.who() + " " + d.who() + " " + e.who() + " " + f.who() + " "
            + g.who() + " " + h.who() + " " + k.who();
        Top[] tops = {a, b, c, d, e, f, g, h, k};
        String through = "";
        for (int i = 0; i < tops.length; i++) through += " " + tops[i].who();
        return direct + "," + through;
    }

    static String arrays() {
        int[][][] ints = new int[2][3][];
        ints[1][2] = new int[] {7};
        Object[][][][] objects = new Object[1][2][][];
        return ints.length + " " + ints[0].length + " " + ints[0][0] + " " + ints[1][2][0] + " "
            + objects[0].length + " " + objects[0][1];
    }

    public static String test(int question) {
        switch (question) {
            case 0: return all();
            case 1: return Top.made();
            default: return arrays();
        }
    }

    public static void main(String[] args) {
        for (int i = 0; i < 3; i++) System.out.println(test(i));
    }
}
