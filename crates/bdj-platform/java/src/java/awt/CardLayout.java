package java.awt;

import java.util.Vector;

/** Shows one component of a container at a time. */
public class CardLayout implements LayoutManager2, java.io.Serializable {
    private int hgap;
    private int vgap;
    /** Pairs of a name and its component. */
    private final Vector cards = new Vector();

    public CardLayout() {}

    public CardLayout(int hgap, int vgap) {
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
            throw new IllegalArgumentException("cannot add to layout: constraint must be a string");
        }
        addLayoutComponent(constraints == null ? "" : (String) constraints, comp);
    }

    public void addLayoutComponent(String name, Component comp) {
        if (!cards.isEmpty()) comp.setVisible(false);
        for (int i = 0; i < cards.size(); i++) {
            Object[] card = (Object[]) cards.elementAt(i);
            if (card[0].equals(name)) {
                card[1] = comp;
                return;
            }
        }
        cards.addElement(new Object[] {name, comp});
    }

    public void removeLayoutComponent(Component comp) {
        for (int i = 0; i < cards.size(); i++) {
            if (((Object[]) cards.elementAt(i))[1] != comp) continue;
            Container parent = comp.getParent();
            if (comp.isVisible() && parent != null) next(parent);
            cards.removeElementAt(i);
            return;
        }
    }

    public Dimension preferredLayoutSize(Container parent) {
        return size(parent, true);
    }

    public Dimension minimumLayoutSize(Container parent) {
        return size(parent, false);
    }

    private Dimension size(Container parent, boolean preferred) {
        int w = 0, h = 0;
        for (int i = 0; i < parent.getComponentCount(); i++) {
            Component c = parent.getComponent(i);
            Dimension d = preferred ? c.getPreferredSize() : c.getMinimumSize();
            w = Math.max(w, d.width);
            h = Math.max(h, d.height);
        }
        Insets in = parent.getInsets();
        return new Dimension(in.left + in.right + w + 2 * hgap, in.top + in.bottom + h + 2 * vgap);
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
        Insets in = parent.getInsets();
        int n = parent.getComponentCount();
        for (int i = 0; i < n; i++) {
            parent.getComponent(i).setBounds(hgap + in.left, vgap + in.top,
                parent.getWidth() - 2 * hgap - in.left - in.right,
                parent.getHeight() - 2 * vgap - in.top - in.bottom);
        }
        if (n > 0 && shown(parent) < 0) parent.getComponent(0).setVisible(true);
    }

    private void check(Container parent) {
        if (parent.getLayout() != this) throw new IllegalArgumentException("wrong parent for CardLayout");
    }

    private static int shown(Container parent) {
        for (int i = 0; i < parent.getComponentCount(); i++) {
            if (parent.getComponent(i).isVisible()) return i;
        }
        return -1;
    }

    private static void turn(Container parent, int to) {
        int from = shown(parent);
        if (from >= 0) parent.getComponent(from).setVisible(false);
        parent.getComponent(to).setVisible(true);
        parent.validate();
    }

    public void first(Container parent) {
        check(parent);
        if (parent.getComponentCount() > 0) turn(parent, 0);
    }

    public void next(Container parent) {
        check(parent);
        int n = parent.getComponentCount();
        if (n > 0) turn(parent, (shown(parent) + 1) % n);
    }

    public void previous(Container parent) {
        check(parent);
        int n = parent.getComponentCount();
        if (n > 0) turn(parent, Math.max(shown(parent), 0) == 0 ? n - 1 : shown(parent) - 1);
    }

    public void last(Container parent) {
        check(parent);
        if (parent.getComponentCount() > 0) turn(parent, parent.getComponentCount() - 1);
    }

    public void show(Container parent, String name) {
        check(parent);
        for (int i = 0; i < cards.size(); i++) {
            Object[] card = (Object[]) cards.elementAt(i);
            Component c = (Component) card[1];
            if (!card[0].equals(name)) continue;
            for (int j = 0; j < parent.getComponentCount(); j++) {
                if (parent.getComponent(j) == c && !c.isVisible()) turn(parent, j);
            }
            return;
        }
    }

    public String toString() {
        return getClass().getName() + "[hgap=" + hgap + ",vgap=" + vgap + "]";
    }
}
