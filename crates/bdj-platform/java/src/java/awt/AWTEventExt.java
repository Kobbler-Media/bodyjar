package java.awt;

/** What an event says about itself. */
final class AWTEventExt {
    private AWTEventExt() {}

    static String paramString(AWTEvent self) {
        return "";
    }

    static String toString(AWTEvent self) {
        Object source = self.getSource();
        String on = source instanceof Component ? ((Component) source).getName() : String.valueOf(source);
        return self.getClass().getName() + "[" + self.paramString() + "] on " + on;
    }
}
