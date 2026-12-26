package basics;

import javax.tv.xlet.Xlet;
import javax.tv.xlet.XletContext;
import javax.tv.xlet.XletStateChangeException;

/** An xlet whose destroyXlet throws. */
public class ThrowingDestroyXlet implements Xlet {

    public void initXlet(XletContext context) throws XletStateChangeException {
        System.out.println("throwing-init");
    }

    public void startXlet() throws XletStateChangeException {
        System.out.println("throwing-start");
    }

    public void pauseXlet() {
    }

    public void destroyXlet(boolean force) throws XletStateChangeException {
        System.out.println("throwing-destroy");
        throw new RuntimeException("destroy boom");
    }
}
