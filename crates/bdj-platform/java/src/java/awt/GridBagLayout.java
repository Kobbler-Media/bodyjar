package java.awt;

import java.util.Hashtable;

/** Places components in a grid whose rows and columns differ in size and take spare room by weight. */
public class GridBagLayout implements LayoutManager2, java.io.Serializable {
    protected static final int MAXGRIDSIZE = 512;
    protected static final int MINSIZE = 1;
    protected static final int PREFERREDSIZE = 2;

    protected Hashtable comptable = new Hashtable();
    protected GridBagConstraints defaultConstraints = new GridBagConstraints();
    protected GridBagLayoutInfo layoutInfo;
    public int[] columnWidths;
    public int[] rowHeights;
    public double[] columnWeights;
    public double[] rowWeights;

    public GridBagLayout() {}

    public void setConstraints(Component comp, GridBagConstraints constraints) {
        comptable.put(comp, constraints.clone());
    }

    public GridBagConstraints getConstraints(Component comp) {
        return (GridBagConstraints) lookupConstraints(comp).clone();
    }

    /** The constraints kept for a component, not a copy. */
    protected GridBagConstraints lookupConstraints(Component comp) {
        if (comptable.get(comp) == null) setConstraints(comp, defaultConstraints);
        return (GridBagConstraints) comptable.get(comp);
    }

    public void addLayoutComponent(String name, Component comp) {}

    public void addLayoutComponent(Component comp, Object constraints) {
        if (constraints instanceof GridBagConstraints) {
            setConstraints(comp, (GridBagConstraints) constraints);
        } else if (constraints != null) {
            throw new IllegalArgumentException("cannot add to layout: constraints must be a GridBagConstraint");
        }
    }

    public void removeLayoutComponent(Component comp) {
        comptable.remove(comp);
    }

    public Dimension preferredLayoutSize(Container parent) {
        return getMinSize(parent, getLayoutInfo(parent, PREFERREDSIZE));
    }

    public Dimension minimumLayoutSize(Container parent) {
        return getMinSize(parent, getLayoutInfo(parent, MINSIZE));
    }

    public Dimension maximumLayoutSize(Container target) {
        return new Dimension(Integer.MAX_VALUE, Integer.MAX_VALUE);
    }

    public float getLayoutAlignmentX(Container parent) {
        return 0.5f;
    }

    public float getLayoutAlignmentY(Container parent) {
        return 0.5f;
    }

    public void invalidateLayout(Container target) {}

    public void layoutContainer(Container parent) {
        arrangeGrid(parent);
    }

    public Point getLayoutOrigin() {
        return layoutInfo == null ? new Point() : new Point(layoutInfo.startX, layoutInfo.startY);
    }

    public int[][] getLayoutDimensions() {
        if (layoutInfo == null) return new int[2][0];
        int[][] out = {new int[layoutInfo.columns], new int[layoutInfo.rows]};
        System.arraycopy(layoutInfo.widths, 0, out[0], 0, layoutInfo.columns);
        System.arraycopy(layoutInfo.heights, 0, out[1], 0, layoutInfo.rows);
        return out;
    }

    public double[][] getLayoutWeights() {
        if (layoutInfo == null) return new double[2][0];
        double[][] out = {new double[layoutInfo.columns], new double[layoutInfo.rows]};
        System.arraycopy(layoutInfo.weightX, 0, out[0], 0, layoutInfo.columns);
        System.arraycopy(layoutInfo.weightY, 0, out[1], 0, layoutInfo.rows);
        return out;
    }

    /** The cell over a point. */
    public Point location(int x, int y) {
        if (layoutInfo == null) return new Point();
        return new Point(index(layoutInfo.widths, layoutInfo.columns, layoutInfo.startX, x),
            index(layoutInfo.heights, layoutInfo.rows, layoutInfo.startY, y));
    }

    private static int index(int[] sizes, int count, int start, int at) {
        int i = 0, edge = start;
        while (i < count && (edge += sizes[i]) <= at) i++;
        return i;
    }

    protected GridBagLayoutInfo getLayoutInfo(Container parent, int sizeflag) {
        GridBagLayoutInfo.Cell[] all = new GridBagLayoutInfo.Cell[parent.getComponentCount()];
        int n = 0;
        for (int i = 0; i < all.length; i++) {
            Component c = parent.getComponent(i);
            if (!c.isVisible()) continue;
            Dimension size = sizeflag == PREFERREDSIZE ? c.getPreferredSize() : c.getMinimumSize();
            all[n++] = new GridBagLayoutInfo.Cell(c, lookupConstraints(c), size);
        }
        GridBagLayoutInfo.Cell[] cells = new GridBagLayoutInfo.Cell[n];
        System.arraycopy(all, 0, cells, 0, n);
        GridBagPlacement grid = new GridBagPlacement(cells, columnWidths == null ? 0 : columnWidths.length,
            rowHeights == null ? 0 : rowHeights.length);
        GridBagLayoutInfo info = new GridBagLayoutInfo(grid.columns, grid.rows, cells);
        if (columnWidths != null) System.arraycopy(columnWidths, 0, info.widths, 0, columnWidths.length);
        if (rowHeights != null) System.arraycopy(rowHeights, 0, info.heights, 0, rowHeights.length);
        copyWeights(columnWeights, info.weightX);
        copyWeights(rowWeights, info.weightY);
        measure(info);
        return info;
    }

    private static void copyWeights(double[] from, double[] to) {
        if (from != null) System.arraycopy(from, 0, to, 0, Math.min(from.length, to.length));
    }

    /** Grows rows and columns until every component fits, those covering the fewest first. */
    private static void measure(GridBagLayoutInfo info) {
        int most = Math.max(info.widths.length, info.heights.length);
        for (int span = 1; span <= most; span++) {
            for (int i = 0; i < info.cells.length; i++) {
                GridBagLayoutInfo.Cell cell = info.cells[i];
                GridBagConstraints c = cell.constraints;
                if (cell.width == span) {
                    raise(info.weightX, cell.x, span, c.weightx);
                    raise(info.widths, info.weightX, cell.x, span,
                        cell.size.width + c.ipadx + c.insets.left + c.insets.right);
                }
                if (cell.height == span) {
                    raise(info.weightY, cell.y, span, c.weighty);
                    raise(info.heights, info.weightY, cell.y, span,
                        cell.size.height + c.ipady + c.insets.top + c.insets.bottom);
                }
            }
        }
    }

    /** Raises the sum of weights in proportion; what is left over goes to the last one. */
    private static void raise(double[] weights, int from, int count, double wanted) {
        double left = sum(weights, from, count), missing = wanted - left;
        if (missing <= 0) return;
        for (int i = from; i < from + count && left > 0; i++) {
            double weight = weights[i], share = weight * missing / left;
            weights[i] += share;
            missing -= share;
            left -= weight;
        }
        weights[from + count - 1] += missing;
    }

    /** Raises the sum of sizes by weight; what is left over goes to the last one. */
    private static void raise(int[] sizes, double[] weights, int from, int count, int wanted) {
        int missing = wanted - sum(sizes, from, count);
        if (missing <= 0) return;
        double left = sum(weights, from, count);
        for (int i = from; i < from + count && left > 0; i++) {
            int share = (int) (weights[i] * missing / left);
            sizes[i] += share;
            missing -= share;
            left -= weights[i];
        }
        sizes[from + count - 1] += missing;
    }

    private static int sum(int[] values, int from, int count) {
        int out = 0;
        for (int i = from; i < from + count; i++) out += values[i];
        return out;
    }

    private static double sum(double[] values, int from, int count) {
        double out = 0;
        for (int i = from; i < from + count; i++) out += values[i];
        return out;
    }

    protected Dimension getMinSize(Container parent, GridBagLayoutInfo info) {
        Insets in = parent.getInsets();
        return new Dimension(sum(info.widths, 0, info.columns) + in.left + in.right,
            sum(info.heights, 0, info.rows) + in.top + in.bottom);
    }

    protected void arrangeGrid(Container parent) {
        if (parent.getComponentCount() == 0 && (columnWidths == null || columnWidths.length == 0)
                && (rowHeights == null || rowHeights.length == 0)) {
            return;
        }
        GridBagLayoutInfo info = getLayoutInfo(parent, PREFERREDSIZE);
        Dimension size = getMinSize(parent, info);
        if (parent.getWidth() < size.width || parent.getHeight() < size.height) {
            info = getLayoutInfo(parent, MINSIZE);
            size = getMinSize(parent, info);
        }
        layoutInfo = info;
        Insets in = parent.getInsets();
        info.startX = in.left + spread(info.widths, info.weightX, info.columns, parent.getWidth(), size.width) / 2;
        info.startY = in.top + spread(info.heights, info.weightY, info.rows, parent.getHeight(), size.height) / 2;
        for (int i = 0; i < info.cells.length; i++) {
            GridBagLayoutInfo.Cell cell = info.cells[i];
            Rectangle r = new Rectangle(info.startX + sum(info.widths, 0, cell.x),
                info.startY + sum(info.heights, 0, cell.y),
                sum(info.widths, cell.x, cell.width), sum(info.heights, cell.y, cell.height));
            fit(cell.constraints, cell.size, r);
            r = clip(r);
            if (r.width <= 0 || r.height <= 0) cell.component.setBounds(0, 0, 0, 0);
            else cell.component.setBounds(r.x, r.y, r.width, r.height);
        }
    }

    /** Cuts off what lies left of or above the container. */
    private static Rectangle clip(Rectangle r) {
        int x = Math.max(r.x, 0), y = Math.max(r.y, 0);
        return new Rectangle(x, y, r.x + r.width - x, r.y + r.height - y);
    }

    /** Shares the room beyond a total out by weight and returns what nobody took. */
    private static int spread(int[] sizes, double[] weights, int count, int room, int total) {
        double weight = sum(weights, 0, count);
        if (weight <= 0) return room - total;
        int spare = room - total, left = spare;
        for (int i = 0; i < count; i++) {
            int share = (int) (spare * weights[i] / weight);
            // A row or column cannot shrink below nothing.
            if (sizes[i] + share < 0) share = -sizes[i];
            sizes[i] += share;
            left -= share;
        }
        return left;
    }

    protected void adjustForGravity(GridBagConstraints constraints, Rectangle r) {
        Dimension size = new Dimension();
        for (int i = 0; layoutInfo != null && i < layoutInfo.cells.length; i++) {
            if (layoutInfo.cells[i].constraints == constraints) size = layoutInfo.cells[i].size;
        }
        fit(constraints, size, r);
    }

    /** Narrows the area of a component's cells to where the component itself goes. */
    private static void fit(GridBagConstraints c, Dimension size, Rectangle r) {
        r.x += c.insets.left;
        r.width -= c.insets.left + c.insets.right;
        r.y += c.insets.top;
        r.height -= c.insets.top + c.insets.bottom;
        int spareX = 0, spareY = 0;
        if (c.fill != GridBagConstraints.HORIZONTAL && c.fill != GridBagConstraints.BOTH) {
            spareX = Math.max(r.width - size.width - c.ipadx, 0);
        }
        if (c.fill != GridBagConstraints.VERTICAL && c.fill != GridBagConstraints.BOTH) {
            spareY = Math.max(r.height - size.height - c.ipady, 0);
        }
        r.width -= spareX;
        r.height -= spareY;
        r.x += share(spareX, side(c.anchor, "|18|17|16|23|21|25|512|1280|2048|", "|12|13|14|24|22|26|768|1536|2304|"));
        r.y += share(spareY, side(c.anchor, "|11|12|18|19|23|24|1024|1280|1536|", "|14|15|16|20|25|26|1792|2048|2304|"));
    }

    private static int side(int anchor, String start, String end) {
        String key = "|" + anchor + "|";
        return start.indexOf(key) >= 0 ? 0 : end.indexOf(key) >= 0 ? 2 : 1;
    }

    private static int share(int spare, int side) {
        return side == 0 ? 0 : side == 2 ? spare : spare / 2;
    }

    protected void ArrangeGrid(Container parent) {
        arrangeGrid(parent);
    }

    protected GridBagLayoutInfo GetLayoutInfo(Container parent, int sizeflag) {
        return getLayoutInfo(parent, sizeflag);
    }

    protected Dimension GetMinSize(Container parent, GridBagLayoutInfo info) {
        return getMinSize(parent, info);
    }

    protected void AdjustForGravity(GridBagConstraints constraints, Rectangle r) {
        adjustForGravity(constraints, r);
    }

    public String toString() {
        return getClass().getName();
    }
}
