package javax.tv.xlet;

// Compile-time stub; the platform supplies the real class.
public interface Xlet {
    void initXlet(XletContext context) throws XletStateChangeException;
    void destroyXlet(boolean force) throws XletStateChangeException;
    void startXlet() throws XletStateChangeException;
    void pauseXlet();
}