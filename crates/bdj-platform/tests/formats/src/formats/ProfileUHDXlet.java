package formats;

// Reads the registers set when a UHD disc is opened.

import javax.tv.xlet.Xlet;
import javax.tv.xlet.XletContext;
import javax.tv.xlet.XletStateChangeException;

public class ProfileUHDXlet implements Xlet {

    public ProfileUHDXlet() {
    }

    public void initXlet(XletContext ctx) throws XletStateChangeException {
        ProfileProbe.run("p4k", new int[] { 31, 25, 26, 27, 28 });
    }

    public void startXlet() throws XletStateChangeException {
    }

    public void pauseXlet() {
    }

    public void destroyXlet(boolean force) throws XletStateChangeException {
    }
}