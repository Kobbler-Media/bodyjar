package java.awt;

/** A layout manager that takes a constraint object with each component. */
public interface LayoutManager2 extends LayoutManager {
    void addLayoutComponent(Component comp, Object constraints);

    Dimension maximumLayoutSize(Container target);

    float getLayoutAlignmentX(Container target);

    float getLayoutAlignmentY(Container target);

    void invalidateLayout(Container target);
}
