package java.awt;

/** Places components in rows, like words. */
public class FlowLayout implements LayoutManager, java.io.Serializable {
    public static final int LEFT = 0;
    public static final int CENTER = 1;
    public static final int RIGHT = 2;
    public static final int LEADING = 3;
    public static final int TRAILING = 4;

    private int align;
    private int hgap;
    private int vgap;

    public FlowLayout() {
        this(CENTER);
    }

    public FlowLayout(int align) {
        this(align, 5, 5);
    }

    public FlowLayout(int align, int hgap, int vgap) {
        this.align = align;
        this.hgap = hgap;
        this.vgap = vgap;
    }

    public int getAlignment() {
        return align;
    }

    public void setAlignment(int align) {
        this.align = align;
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

    public void addLayoutComponent(String name, Component comp) {}

    public void removeLayoutComponent(Component comp) {}

    public Dimension preferredLayoutSize(Container target) {
        return size(target, true);
    }

    public Dimension minimumLayoutSize(Container target) {
        return size(target, false);
    }

    private Dimension size(Container target, boolean preferred) {
        int width = 0, height = 0, shown = 0;
        for (int i = 0; i < target.getComponentCount(); i++) {
            Component c = target.getComponent(i);
            if (!c.isVisible()) continue;
            Dimension d = preferred ? c.getPreferredSize() : c.getMinimumSize();
            width += d.width;
            height = Math.max(height, d.height);
            shown++;
        }
        Insets in = target.getInsets();
        return new Dimension(width + Math.max(shown - 1, 0) * hgap + 2 * hgap + in.left + in.right,
            height + 2 * vgap + in.top + in.bottom);
    }

    public void layoutContainer(Container target) {
        Insets in = target.getInsets();
        int left = in.left + hgap, room = target.getWidth() - in.left - in.right - 2 * hgap;
        int y = in.top + vgap;
        int first = 0, rowWidth = 0, rowHeight = 0;
        int n = target.getComponentCount();
        for (int i = 0; i < n; i++) {
            Component c = target.getComponent(i);
            if (!c.isVisible()) continue;
            Dimension d = c.getPreferredSize();
            c.setSize(d.width, d.height);
            if (rowWidth > 0 && rowWidth + d.width > room) {
                place(target, first, i, left, room - rowWidth, y, rowHeight);
                y += rowHeight + vgap;
                first = i;
                rowWidth = 0;
                rowHeight = 0;
            }
            rowWidth += (rowWidth > 0 ? hgap : 0) + d.width;
            rowHeight = Math.max(rowHeight, d.height);
        }
        place(target, first, n, left, room - rowWidth, y, rowHeight);
    }

    /** Lines up the children from one index to another as a row with some spare width. */
    private void place(Container target, int from, int to, int left, int spare, int y, int height) {
        int x = left;
        if (align == CENTER) x += spare / 2;
        else if (align == RIGHT || align == TRAILING) x += spare;
        for (int i = from; i < to; i++) {
            Component c = target.getComponent(i);
            if (!c.isVisible()) continue;
            c.setLocation(x, y + (height - c.getHeight()) / 2);
            x += c.getWidth() + hgap;
        }
    }

    public String toString() {
        String[] names = {"left", "center", "right", "left", "right"};
        String name = align >= 0 && align < names.length ? ",align=" + names[align] : "";
        return getClass().getName() + "[hgap=" + hgap + ",vgap=" + vgap + name + "]";
    }
}
