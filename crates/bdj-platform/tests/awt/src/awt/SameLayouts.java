package awt;

import java.awt.*;

/** Prints how layout managers place components; jdk/SameLayouts.txt holds a real JDK's output. */
public class SameLayouts {
    private static int seed = 12345;

    public static void main(String[] args) {
        run();
    }

    private static void log(String s) {
        System.out.println(s);
    }

    private static int random(int below) {
        seed = seed * 1103515245 + 12345;
        return (seed >>> 16) % below;
    }

    private static class Item extends Component {
        private final Dimension min, pref;

        Item(int w, int h) {
            pref = new Dimension(w, h);
            min = new Dimension(w / 2, h / 2);
        }

        public Dimension getPreferredSize() { return pref; }
        public Dimension getMinimumSize() { return min; }
    }

    private static class Box extends Container {
        private final Insets insets;

        Box(LayoutManager layout, Insets insets) {
            this.insets = insets;
            setLayout(layout);
        }

        public Insets getInsets() { return insets; }
    }

    private static Item item() {
        return new Item(10 + random(60), 10 + random(40));
    }

    private static String size(Dimension d) {
        return d.width + "x" + d.height;
    }

    private static void show(String name, Container box, int w, int h) {
        StringBuffer out = new StringBuffer(name + " " + size(box.getPreferredSize()) + " " + size(box.getMinimumSize()));
        box.setSize(w, h);
        box.doLayout();
        for (int i = 0; i < box.getComponentCount(); i++) {
            Rectangle b = box.getComponent(i).getBounds();
            out.append(" " + b.x + "," + b.y + "," + b.width + "," + b.height + (box.getComponent(i).isVisible() ? "" : "-"));
        }
        log(out.toString());
    }

    public static void run() {
        borders();
        flows();
        cards();
        for (int i = 0; i < 150; i++) gridBag(i);
        gridBagMembers();
    }

    private static void borders() {
        String[] sides = {
            BorderLayout.NORTH, BorderLayout.SOUTH, BorderLayout.EAST, BorderLayout.WEST, BorderLayout.CENTER,
            BorderLayout.PAGE_START, BorderLayout.LINE_END,
        };
        for (int set = 1; set < 128; set += 9) {
            BorderLayout layout = new BorderLayout(random(5), random(5));
            Box box = new Box(layout, new Insets(1, 2, 3, 4));
            for (int i = 0; i < sides.length; i++) {
                if ((set & 1 << i) != 0) box.add(item(), sides[i]);
            }
            show("border " + set, box, 200, 150);
        }
        BorderLayout layout = new BorderLayout();
        layout.setHgap(3);
        layout.setVgap(4);
        Box box = new Box(layout, new Insets(0, 0, 0, 0));
        Item north = item(), first = item();
        box.add(north, "North");
        box.add(first, "First");
        log(layout + " " + layout.getHgap() + layout.getVgap() + " " + (layout.getLayoutComponent("North") == north)
            + (layout.getLayoutComponent(box, "North") == first) + layout.getConstraints(first) + layout.getConstraints(box));
        box.remove(first);
        log("" + (layout.getLayoutComponent(box, "North") == north) + layout.getLayoutComponent("First")
            + size(layout.maximumLayoutSize(box)) + layout.getLayoutAlignmentX(box));
        try {
            box.add(item(), "Nowhere");
        } catch (IllegalArgumentException e) {
            log(e.getMessage());
        }
    }

    private static void flows() {
        for (int align = 0; align < 5; align++) {
            FlowLayout layout = new FlowLayout(align, random(6), random(6));
            Box box = new Box(layout, new Insets(2, 3, 4, 5));
            show("flow empty", box, 100, 100);
            for (int i = 0; i < 9; i++) box.add(item()).setVisible(i % 4 != 2);
            show("flow " + layout, box, 160, 200);
        }
        FlowLayout flow = new FlowLayout();
        flow.setAlignment(FlowLayout.RIGHT);
        flow.setHgap(1);
        flow.setVgap(2);
        log(flow + " " + flow.getAlignment() + flow.getHgap() + flow.getVgap());
        GridLayout grid = new GridLayout();
        log("" + grid);
        grid.setColumns(3);
        grid.setRows(0);
        grid.setHgap(2);
        grid.setVgap(3);
        log(grid + " " + grid.getColumns() + grid.getRows() + grid.getHgap() + grid.getVgap());
        Box box = new Box(grid, new Insets(1, 1, 1, 1));
        for (int i = 0; i < 7; i++) box.add(item());
        show("grid", box, 2 + 3 * 20 + 4, 2 + 3 * 10 + 6);
        try {
            grid.setColumns(0);
        } catch (IllegalArgumentException e) {
            log(e.getMessage());
        }
    }

    private static void cards() {
        CardLayout layout = new CardLayout(2, 3);
        Box box = new Box(layout, new Insets(1, 1, 1, 1));
        for (int i = 0; i < 4; i++) box.add(item(), "card" + i);
        show("cards " + layout, box, 100, 80);
        String[] steps = {"next", "previous", "previous", "last", "next", "first", "card2", "none"};
        for (int i = 0; i < steps.length; i++) {
            if (steps[i] == "next") layout.next(box);
            else if (steps[i] == "previous") layout.previous(box);
            else if (steps[i] == "last") layout.last(box);
            else if (steps[i] == "first") layout.first(box);
            else layout.show(box, steps[i]);
            show(steps[i], box, 100, 80);
        }
        box.remove(2);
        show("removed", box, 100, 80);
        try {
            layout.next(new Container());
        } catch (IllegalArgumentException e) {
            log(e.getMessage());
        }
    }

    private static void gridBag(int round) {
        GridBagLayout layout = new GridBagLayout();
        Box box = new Box(layout, new Insets(random(4), random(4), random(4), random(4)));
        boolean relative = round % 3 == 0;
        int n = 1 + random(9);
        for (int i = 0; i < n; i++) {
            GridBagConstraints c = new GridBagConstraints();
            c.gridx = relative || random(5) == 0 ? -1 : random(5);
            c.gridy = relative || random(5) == 0 ? -1 : random(5);
            c.gridwidth = random(3) == 0 ? random(4) - 1 : 1 + random(2);
            c.gridheight = random(4) == 0 ? random(4) - 1 : 1;
            c.weightx = random(3) == 0 ? random(4) * 0.5 : 0;
            c.weighty = random(3) == 0 ? random(4) * 0.5 : 0;
            c.fill = random(4);
            c.anchor = 10 + random(17);
            c.insets = new Insets(random(5), random(5), random(5), random(5));
            c.ipadx = random(6);
            c.ipady = random(6);
            box.add(item(), c);
            box.getComponent(i).setVisible(random(8) != 0);
        }
        if (round % 7 == 0) {
            layout.columnWidths = new int[] {30, 0, 50, 5, 5, 5, 60};
            layout.rowWeights = new double[] {0, 1};
        }
        int extent = 60 + random(400);
        show("bag " + round, box, extent, 40 + random(400));
        Point origin = layout.getLayoutOrigin(), cell = layout.location(extent / 2, 30);
        StringBuffer out = new StringBuffer(origin.x + "," + origin.y + " " + cell.x + "," + cell.y);
        int[][] sizes = layout.getLayoutDimensions();
        double[][] weights = layout.getLayoutWeights();
        for (int i = 0; i < 2; i++) {
            for (int j = 0; j < sizes[i].length; j++) {
                out.append(" " + sizes[i][j] + "/" + Math.round(weights[i][j] * 1000));
            }
            out.append(" |");
        }
        log(out.toString());
    }

    private static void gridBagMembers() {
        GridBagLayout layout = new GridBagLayout();
        Item one = item();
        GridBagConstraints c = new GridBagConstraints(1, 2, 3, 4, 0.5, 0.25, 11, 2, new Insets(1, 2, 3, 4), 5, 6);
        layout.setConstraints(one, c);
        c.insets.top = 99;
        GridBagConstraints kept = layout.getConstraints(one);
        log(kept.gridx + " " + kept.gridheight + " " + kept.weighty + " " + kept.insets + " " + kept.ipady + " "
            + layout.getConstraints(item()).gridwidth + " " + layout.getLayoutDimensions()[1].length);
        try {
            layout.addLayoutComponent(one, "text");
        } catch (IllegalArgumentException e) {
            log(e.getMessage());
        }
    }
}
