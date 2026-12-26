package java.awt;

/** The grid a GridBagLayout worked out for a container. */
public class GridBagLayoutInfo implements java.io.Serializable {
    /** The grid proper; cells may lie beyond it, which neither counts in its size nor shares its spare room. */
    final int columns;
    final int rows;
    final int[] widths;
    final int[] heights;
    final double[] weightX;
    final double[] weightY;
    final Cell[] cells;
    int startX;
    int startY;

    GridBagLayoutInfo(int columns, int rows, Cell[] cells) {
        this.columns = columns;
        this.rows = rows;
        int right = columns, bottom = rows;
        for (int i = 0; i < cells.length; i++) {
            right = Math.max(right, cells[i].x + cells[i].width);
            bottom = Math.max(bottom, cells[i].y + cells[i].height);
        }
        widths = new int[right];
        heights = new int[bottom];
        weightX = new double[right];
        weightY = new double[bottom];
        this.cells = cells;
    }

    /** A visible component, its size and the cells it covers. */
    static final class Cell {
        final Component component;
        final GridBagConstraints constraints;
        final Dimension size;
        int x;
        int y;
        int width;
        int height;

        Cell(Component component, GridBagConstraints constraints, Dimension size) {
            this.component = component;
            this.constraints = constraints;
            this.size = size;
        }
    }
}
