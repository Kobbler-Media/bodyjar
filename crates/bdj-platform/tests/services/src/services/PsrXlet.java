package services;

import javax.tv.xlet.Xlet;
import javax.tv.xlet.XletContext;
import javax.tv.xlet.XletStateChangeException;

import org.bluray.bdplus.Status;
import org.bluray.bdplus.StatusListener;
import org.bluray.system.RegisterAccess;

/** Exercises the player registers and prints what an app can observe. */
public class PsrXlet implements Xlet {
    private XletContext ctx;

    public static void print(String s) {
        System.out.println(s);
    }

    public void initXlet(XletContext context) throws XletStateChangeException {
        ctx = context;
        print("ps:init");
    }

    public void pauseXlet() {
    }

    public void destroyXlet(boolean force) throws XletStateChangeException {
    }

    public void startXlet() throws XletStateChangeException {
        print("ps:start");
        try {
            RegisterAccess ra = RegisterAccess.getInstance();
            print("ps:psr31:" + Integer.toHexString(ra.getPSR(31)));
            print("ps:def:0=" + ra.getPSR(0)
                    + " 1=" + Integer.toHexString(ra.getPSR(1))
                    + " 4=" + Integer.toHexString(ra.getPSR(4))
                    + " 13=" + Integer.toHexString(ra.getPSR(13)));
            print("ps:gpr-default:" + ra.getGPR(100));
            ra.setGPR(100, 0x2a);
            print("ps:gpr-roundtrip:" + ra.getGPR(100));
            ra.setPSR(31, 0x0011_2233);
            print("ps:psr31-refused:" + Integer.toHexString(ra.getPSR(31)));
            ra.setPSR(13, 5);
            print("ps:psr13-refused:" + Integer.toHexString(ra.getPSR(13)));
            ra.setPSR(4, 7);
            print("ps:psr4-wrote:" + ra.getPSR(4));
            Status st = Status.getInstance();
            st.addListener(new StatusListener() {
                public void receive(int data) {
                    print("ps:psr102:" + data);
                }
            });
            ra.setPSR(102, 77);
        } catch (RuntimeException e) {
            print("ps:caught:runtime");
        }
        print("ps:done");
    }
}