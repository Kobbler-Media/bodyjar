package java.awt;

/** Divides a container into equal cells. */
public class GridLayout implements LayoutManager, java.io.Serializable {
    private int rows;
    private int cols;
    private int hgap;
    private int vgap;

    public GridLayout() {
        this(1, 0);
    }

    public GridLayout(int rows, int cols) {
        this(rows, cols, 0, 0);
    }

    public GridLayout(int rows, int cols, int hgap, int vgap) {
        check(rows, cols);
        this.rows = rows;
        this.cols = cols;
        this.hgap = hgap;
        this.vgap = vgap;
    }

    private static void check(int rows, int cols) {
        if (rows == 0 && cols == 0) throw new IllegalArgumentException("rows and cols cannot both be zero");
    }

    public int getRows() {
        return rows;
    }

    public void setRows(int rows) {
        check(rows, cols);
        this.rows = rows;
    }

    public int getColumns() {
        return cols;
    }

    public void setColumns(int cols) {
        check(rows, cols);
        this.cols = cols;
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

    /** The columns and rows the children need; a row count wins over a column count. */
    private Dimension grid(Container parent) {
        int n = parent.getComponentCount();
        return rows > 0 ? new Dimension((n + rows - 1) / rows, rows) : new Dimension(cols, (n + cols - 1) / cols);
    }

    public Dimension preferredLayoutSize(Container parent) {
        return size(parent, true);
    }

    public Dimension minimumLayoutSize(Container parent) {
        return size(parent, false);
    }

    private Dimension size(Container parent, boolean preferred) {
        Dimension grid = grid(parent);
        int w = 0, h = 0;
        for (int i = 0; i < parent.getComponentCount(); i++) {
            Component c = parent.getComponent(i);
            Dimension d = preferred ? c.getPreferredSize() : c.getMinimumSize();
            w = Math.max(w, d.width);
            h = Math.max(h, d.height);
        }
        Insets in = parent.getInsets();
        return new Dimension(in.left + in.right + grid.width * w + (grid.width - 1) * hgap,
            in.top + in.bottom + grid.height * h + (grid.height - 1) * vgap);
    }

    public void layoutContainer(Container parent) {
        int n = parent.getComponentCount();
        if (n == 0) return;
        Insets in = parent.getInsets();
        Dimension grid = grid(parent);
        int w = (parent.getWidth() - in.left - in.right - (grid.width - 1) * hgap) / grid.width;
        int h = (parent.getHeight() - in.top - in.bottom - (grid.height - 1) * vgap) / grid.height;
        for (int i = 0; i < n; i++) {
            int col = i % grid.width, row = i / grid.width;
            parent.getComponent(i).setBounds(in.left + col * (w + hgap), in.top + row * (h + vgap), w, h);
        }
    }

    public String toString() {
        return getClass().getName() + "[hgap=" + hgap + ",vgap=" + vgap + ",rows=" + rows + ",cols=" + cols + "]";
    }
}
