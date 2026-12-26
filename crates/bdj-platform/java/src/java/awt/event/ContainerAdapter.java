package java.awt.event;

/** Does nothing on every ContainerEvent. */
public abstract class ContainerAdapter implements ContainerListener {
    public void componentAdded(ContainerEvent e) {}
    public void componentRemoved(ContainerEvent e) {}
}
