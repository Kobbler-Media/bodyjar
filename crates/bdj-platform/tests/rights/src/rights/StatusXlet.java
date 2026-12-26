package rights;

import javax.tv.xlet.Xlet;
import javax.tv.xlet.XletContext;
import javax.tv.xlet.XletStateChangeException;

/** An xlet that does nothing; it is the class that gets signed. */
public class StatusXlet implements Xlet {

    public StatusXlet() {
    }

    public void initXlet(XletContext ctx) throws XletStateChangeException {
    }

    public void startXlet() throws XletStateChangeException {
    }

    public void pauseXlet() {
    }

    public void destroyXlet(boolean unconditional) throws XletStateChangeException {
    }
}