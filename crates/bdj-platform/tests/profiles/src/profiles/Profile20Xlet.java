package profiles;

// Probes what a BD-ROM profile 2.0 player offers.

import javax.tv.xlet.Xlet;
import javax.tv.xlet.XletContext;
import javax.tv.xlet.XletStateChangeException;

public class Profile20Xlet implements Xlet {

    public Profile20Xlet() {
    }

    public void initXlet(XletContext ctx) throws XletStateChangeException {
        ProfileProbe.run("p20");
    }

    public void startXlet() throws XletStateChangeException {
    }

    public void pauseXlet() {
    }

    public void destroyXlet(boolean force) throws XletStateChangeException {
    }
}