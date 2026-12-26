package profiles;

// Probes what a BD-ROM profile 1.0 player offers.

import javax.tv.xlet.Xlet;
import javax.tv.xlet.XletContext;
import javax.tv.xlet.XletStateChangeException;

public class Profile10Xlet implements Xlet {

    public Profile10Xlet() {
    }

    public void initXlet(XletContext ctx) throws XletStateChangeException {
        ProfileProbe.run("p10");
    }

    public void startXlet() throws XletStateChangeException {
    }

    public void pauseXlet() {
    }

    public void destroyXlet(boolean force) throws XletStateChangeException {
    }
}