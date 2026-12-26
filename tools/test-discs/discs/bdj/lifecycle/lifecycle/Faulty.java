package lifecycle;

import javax.tv.xlet.Xlet;
import javax.tv.xlet.XletContext;
import javax.tv.xlet.XletStateChangeException;

/** Throws from the lifecycle method its first application parameter names. */
public class Faulty implements Xlet {
    private String where = "";

    private void fault(String here) throws XletStateChangeException {
        System.out.println("TRACE faulty " + where + " in " + here);
        if (where.equals(here + " unchecked")) {
            throw new IllegalStateException(where);
        }
        if (where.equals(here)) {
            throw new XletStateChangeException(where);
        }
    }

    public void initXlet(XletContext context) throws XletStateChangeException {
        Object parameters = context.getXletProperty("dvb.caller.parameters");
        if (!(parameters instanceof String[]) || ((String[]) parameters).length == 0) {
            parameters = context.getXletProperty(XletContext.ARGS);
        }
        where = ((String[]) parameters)[0];
        fault("init");
    }

    public void startXlet() throws XletStateChangeException {
        fault("start");
    }

    public void pauseXlet() {
    }

    public void destroyXlet(boolean unconditional) throws XletStateChangeException {
        fault("destroy");
    }
}
