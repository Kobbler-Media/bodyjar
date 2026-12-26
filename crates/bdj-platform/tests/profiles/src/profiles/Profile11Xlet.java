package profiles;

// Probes what a BD-ROM profile 1.1 player offers.

import javax.tv.xlet.Xlet;
import javax.tv.xlet.XletContext;
import javax.tv.xlet.XletStateChangeException;

public class Profile11Xlet implements Xlet {

    public Profile11Xlet() {
    }

    public void initXlet(XletContext ctx) throws XletStateChangeException {
        ProfileProbe.run("p11");
    }

    public void startXlet() throws XletStateChangeException {
    }

    public void pauseXlet() {
    }

    public void destroyXlet(boolean force) throws XletStateChangeException {
    }
}