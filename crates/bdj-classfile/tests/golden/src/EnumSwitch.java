public class EnumSwitch {
    public String describe(Color c) {
        String s;
        switch (c) { case RED: s = "stop"; break; case GREEN: s = "go"; break; case BLUE: s = "cold"; break; default: s = "unknown"; }
        return s;
    }
    public int ordinalSwitch(int i) { switch (i) { case 0: return Color.RED.ordinal(); default: return -1; } }
}
