package java.lang.reflect;

/** The runtime enforces no access checks, so the flag is only remembered. */
public class AccessibleObject {
    private boolean accessible;

    protected AccessibleObject() {}

    public void setAccessible(boolean flag) {
        accessible = flag;
    }

    public boolean isAccessible() {
        return accessible;
    }
}
