package formats;

// Reads the registers set when a 3D disc is opened.

import javax.tv.xlet.Xlet;
import javax.tv.xlet.XletContext;
import javax.tv.xlet.XletStateChangeException;

public class Profile3DXlet implements Xlet {

    public Profile3DXlet() {
    }

    public void initXlet(XletContext ctx) throws XletStateChangeException {
        ProfileProbe.run("p3d", new int[] { 31, 21, 22, 23, 24 });
    }

    public void startXlet() throws XletStateChangeException {
    }

    public void pauseXlet() {
    }

    public void destroyXlet(boolean force) throws XletStateChangeException {
    }
}