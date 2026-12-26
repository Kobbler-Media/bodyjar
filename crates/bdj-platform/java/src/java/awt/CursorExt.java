package java.awt;

/** Members of Cursor. */
final class CursorExt {
    private static final String[] NAMES = {
        "Default", "Crosshair", "Text", "Wait", "Southwest Resize", "Southeast Resize", "Northwest Resize",
        "Northeast Resize", "North Resize", "South Resize", "West Resize", "East Resize", "Hand", "Move",
    };

    private CursorExt() {}

    static void init(Cursor self, int type) {
        if (type < 0 || type >= NAMES.length) throw new IllegalArgumentException("illegal cursor type");
        self.type = type;
    }

    static synchronized Cursor getPredefinedCursor(int type) {
        if (type < 0 || type >= NAMES.length) throw new IllegalArgumentException("illegal cursor type");
        if (Cursor.predefined == null) Cursor.predefined = new Cursor[NAMES.length];
        if (Cursor.predefined[type] == null) Cursor.predefined[type] = new Cursor(type);
        return Cursor.predefined[type];
    }

    static Cursor getDefaultCursor() {
        return Cursor.getPredefinedCursor(Cursor.DEFAULT_CURSOR);
    }

    static void init(Cursor self, String name) {
        self.type = Cursor.CUSTOM_CURSOR;
        self.name = name;
    }

    static String getName(Cursor self) {
        if (self.name != null || self.type < 0) return self.name;
        return NAMES[self.type] + " Cursor";
    }

    /** No cursor is installed on a player. */
    static Cursor getSystemCustomCursor(String name) {
        return null;
    }

    static String toString(Cursor self) {
        return self.getClass().getName() + "[" + self.getName() + "]";
    }
}
