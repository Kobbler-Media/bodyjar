package java.awt;

/** Finds the cells of components whose constraints leave their place or extent open. */
final class GridBagPlacement {
    int columns;
    int rows;

    private final GridBagLayoutInfo.Cell[] cells;
    /** The first free column of each row and row of each column. */
    private int[] freeColumn = new int[0];
    private int[] freeRow = new int[0];
    /** The row or column relative components continue in, or -1. */
    private int row = -1;
    private int column = -1;

    GridBagPlacement(GridBagLayoutInfo.Cell[] cells, int minColumns, int minRows) {
        this.cells = cells;
        // The extent of "the rest" is known only once everything else has a place.
        run(false);
        columns = Math.max(columns, minColumns);
        rows = Math.max(rows, minRows);
        freeColumn = new int[0];
        freeRow = new int[0];
        row = column = -1;
        run(true);
    }

    private void run(boolean sized) {
        for (int i = 0; i < cells.length; i++) place(cells[i], sized);
    }

    private void place(GridBagLayoutInfo.Cell cell, boolean sized) {
        GridBagConstraints c = cell.constraints;
        int x = c.gridx, y = c.gridy, w = c.gridwidth, h = c.gridheight;
        if (!sized) {
            w = Math.max(w, 1);
            h = Math.max(h, 1);
        }
        if (x < 0 && y < 0) {
            if (row >= 0) y = row;
            else if (column >= 0) x = column;
            else y = 0;
        }
        if (x < 0) {
            h = extent(h, rows - y);
            x = Math.max(furthest(freeColumn, y, h) - x - 1, 0);
        } else if (y < 0) {
            w = extent(w, columns - x);
            y = Math.max(furthest(freeRow, x, w) - y - 1, 0);
        }
        w = extent(w, columns - x);
        h = extent(h, rows - y);
        if (!sized) {
            columns = Math.max(columns, x + w);
            rows = Math.max(rows, y + h);
        }
        freeColumn = fill(freeColumn, y, h, x + w);
        freeRow = fill(freeRow, x, w, y + h);
        if (c.gridwidth == GridBagConstraints.REMAINDER && c.gridheight == GridBagConstraints.REMAINDER) {
            row = column = -1;
        }
        if (c.gridheight == GridBagConstraints.REMAINDER && row < 0) column = x + w;
        else if (c.gridwidth == GridBagConstraints.REMAINDER && column < 0) row = y + h;
        cell.x = x;
        cell.y = y;
        cell.width = w;
        cell.height = h;
    }

    /** A positive extent, or what "the rest" and "all but the last" leave. */
    private static int extent(int wanted, int left) {
        return wanted > 0 ? wanted : Math.max(wanted + left, 1);
    }

    private static int furthest(int[] free, int from, int count) {
        int out = 0;
        for (int i = from; i < from + count && i < free.length; i++) out = Math.max(out, free[i]);
        return out;
    }

    private static int[] fill(int[] free, int from, int count, int value) {
        int[] out = free;
        if (from + count > free.length) {
            out = new int[from + count];
            System.arraycopy(free, 0, out, 0, free.length);
        }
        for (int i = from; i < from + count; i++) out[i] = value;
        return out;
    }
}
