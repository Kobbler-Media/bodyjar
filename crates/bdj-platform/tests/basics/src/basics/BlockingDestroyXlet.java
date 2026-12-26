package basics;

import javax.tv.xlet.Xlet;
import javax.tv.xlet.XletContext;
import javax.tv.xlet.XletStateChangeException;

/** A destroy that lasts until the test lets it finish. */
public class BlockingDestroyXlet implements Xlet {
    private static boolean released;

    public static synchronized void release() {
        released = true;
        BlockingDestroyXlet.class.notifyAll();
    }

    private static synchronized void awaitRelease() throws InterruptedException {
        while (!released) BlockingDestroyXlet.class.wait();
    }

    public void initXlet(XletContext context) throws XletStateChangeException {
    }

    public void startXlet() throws XletStateChangeException {
    }

    public void pauseXlet() {
    }

    public void destroyXlet(boolean force) throws XletStateChangeException {
        System.out.println("blocking-destroy");
        try {
            awaitRelease();
        } catch (InterruptedException e) {
            Thread.currentThread().interrupt();
        }
        System.out.println("blocking-destroy-done");
    }
}
