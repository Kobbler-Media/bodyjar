package java.awt;

/** Gives a component each edge of the container and one the middle. */
public class BorderLayout implements LayoutManager2, java.io.Serializable {
    public static final String NORTH = "North";
    public static final String SOUTH = "South";
    public static final String EAST = "East";
    public static final String WEST = "West";
    public static final String CENTER = "Center";
    public static final String BEFORE_FIRST_LINE = "First";
    public static final String AFTER_LAST_LINE = "Last";
    public static final String BEFORE_LINE_BEGINS = "Before";
    public static final String AFTER_LINE_ENDS = "After";
    public static final String PAGE_START = BEFORE_FIRST_LINE;
    public static final String PAGE_END = AFTER_LAST_LINE;
    public static final String LINE_START = BEFORE_LINE_BEGINS;
    public static final String LINE_END = AFTER_LINE_ENDS;

    private static final String[] ABSOLUTE = {NORTH, SOUTH, WEST, EAST, CENTER};
    private static final String[] RELATIVE = {PAGE_START, PAGE_END, LINE_START, LINE_END};

    private int hgap;
    private int vgap;
    private final Component[] absolute = new Component[ABSOLUTE.length];
    /** What a relative constraint placed; it covers the absolute one on the same side. */
    private final Component[] relative = new Component[RELATIVE.length];

    public BorderLayout() {}

    public BorderLayout(int hgap, int vgap) {
        this.hgap = hgap;
        this.vgap = vgap;
    }

    public int getHgap() {
        return hgap;
    }

    public void setHgap(int hgap) {
        this.hgap = hgap;
    }

    public int getVgap() {
        return vgap;
    }

    public void setVgap(int vgap) {
        this.vgap = vgap;
    }

    public void addLayoutComponent(Component comp, Object constraints) {
        if (constraints != null && !(constraints instanceof String)) {
            throw new IllegalArgumentException("cannot add to layout: constraint must be a string (or null)");
        }
        addLayoutComponent((String) constraints, comp);
    }

    public void addLayoutComponent(String name, Component comp) {
        String where = name == null ? CENTER : name;
        int i = indexOf(ABSOLUTE, where);
        if (i >= 0) {
            absolute[i] = comp;
            return;
        }
        i = indexOf(RELATIVE, where);
        if (i < 0) throw new IllegalArgumentException("cannot add to layout: unknown constraint: " + name);
        relative[i] = comp;
    }

    private static int indexOf(Object[] all, Object wanted) {
        for (int i = 0; i < all.length; i++) {
            if (all[i] != null && all[i].equals(wanted)) return i;
        }
        return -1;
    }

    public void removeLayoutComponent(Component comp) {
        for (int i = 0; i < absolute.length; i++) {
            if (absolute[i] == comp) absolute[i] = null;
        }
        for (int i = 0; i < relative.length; i++) {
            if (relative[i] == comp) relative[i] = null;
        }
    }

    public Component getLayoutComponent(Object constraints) {
        int i = indexOf(ABSOLUTE, constraints);
        if (i >= 0) return absolute[i];
        i = indexOf(RELATIVE, constraints);
        if (i < 0) throw new IllegalArgumentException("cannot get component: unknown constraint: " + constraints);
        return relative[i];
    }

    public Component getLayoutComponent(Container target, Object constraints) {
        int i = indexOf(ABSOLUTE, constraints);
        if (i < 0) throw new IllegalArgumentException("cannot get component: invalid constraint: " + constraints);
        return i < relative.length && relative[i] != null ? relative[i] : absolute[i];
    }

    public Object getConstraints(Component comp) {
        if (comp == null) return null;
        for (int i = 0; i < absolute.length; i++) {
            if (absolute[i] == comp) return ABSOLUTE[i];
        }
        for (int i = 0; i < relative.length; i++) {
            if (relative[i] == comp) return RELATIVE[i];
        }
        return null;
    }

    /** The visible component on a side. */
    private Component at(String side) {
        Component c = getLayoutComponent(null, side);
        return c != null && c.isVisible() ? c : null;
    }

    public Dimension preferredLayoutSize(Container target) {
        return size(target, true);
    }

    public Dimension minimumLayoutSize(Container target) {
        return size(target, false);
    }

    private static Dimension sizeOf(Component c, boolean preferred) {
        return preferred ? c.getPreferredSize() : c.getMinimumSize();
    }

    private Dimension size(Container target, boolean preferred) {
        Dimension out = new Dimension();
        String[] row = {EAST, WEST, CENTER};
        for (int i = 0; i < row.length; i++) {
            Component c = at(row[i]);
            if (c == null) continue;
            Dimension d = sizeOf(c, preferred);
            out.width += d.width + (row[i] == CENTER ? 0 : hgap);
            out.height = Math.max(out.height, d.height);
        }
        String[] column = {NORTH, SOUTH};
        for (int i = 0; i < column.length; i++) {
            Component c = at(column[i]);
            if (c == null) continue;
            Dimension d = sizeOf(c, preferred);
            out.width = Math.max(out.width, d.width);
            out.height += d.height + vgap;
        }
        Insets in = target.getInsets();
        out.width += in.left + in.right;
        out.height += in.top + in.bottom;
        return out;
    }

    public Dimension maximumLayoutSize(Container target) {
        return new Dimension(Integer.MAX_VALUE, Integer.MAX_VALUE);
    }

    public float getLayoutAlignmentX(Container target) {
        return 0.5f;
    }

    public float getLayoutAlignmentY(Container target) {
        return 0.5f;
    }

    public void invalidateLayout(Container target) {}

    public void layoutContainer(Container target) {
        Insets in = target.getInsets();
        int top = in.top, bottom = target.getHeight() - in.bottom;
        int left = in.left, right = target.getWidth() - in.right;
        Component c = at(NORTH);
        if (c != null) {
            int h = c.getPreferredSize().height;
            c.setBounds(left, top, right - left, h);
            top += h + vgap;
        }
        c = at(SOUTH);
        if (c != null) {
            int h = c.getPreferredSize().height;
            c.setBounds(left, bottom - h, right - left, h);
            bottom -= h + vgap;
        }
        c = at(EAST);
        if (c != null) {
            int w = c.getPreferredSize().width;
            c.setBounds(right - w, top, w, bottom - top);
            right -= w + hgap;
        }
        c = at(WEST);
        if (c != null) {
            int w = c.getPreferredSize().width;
            c.setBounds(left, top, w, bottom - top);
            left += w + hgap;
        }
        c = at(CENTER);
        if (c != null) c.setBounds(left, top, right - left, bottom - top);
    }

    public String toString() {
        return getClass().getName() + "[hgap=" + hgap + ",vgap=" + vgap + "]";
    }
}
