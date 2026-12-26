package playback;

import javax.tv.xlet.Xlet;
import javax.tv.xlet.XletContext;
import javax.tv.xlet.XletStateChangeException;

import org.bluray.bdplus.Status;
import org.bluray.bdplus.StatusListener;
import org.bluray.system.RegisterAccess;

/** Register reads, writes and status listener modes, picked by the launch argument. */
public class RegisterXlet implements Xlet {

    private XletContext ctx;

    public static void print(String s) {
        System.out.println(s);
    }

    public void initXlet(XletContext context) throws XletStateChangeException {
        ctx = context;
        print("init");
    }

    public void pauseXlet() {
    }

    public void destroyXlet(boolean force) throws XletStateChangeException {
        print("destroy force=" + force);
    }

    public void startXlet() throws XletStateChangeException {
        String[] args = (String[]) ctx.getXletProperty(XletContext.ARGS);
        String mode = (args != null && args.length > 0) ? args[0] : "";
        print("start");
        try {
            if ("parity".equals(mode)) {
                parity();
            } else if ("psr102".equals(mode)) {
                psr102();
            } else if ("reentrant".equals(mode)) {
                reentrant();
            } else if ("emit".equals(mode)) {
                emit();
            } else {
                print("unknown-mode:" + mode);
            }
        } catch (RuntimeException e) {
            print("caught:runtime");
        }
        print("done");
    }

    private void parity() {
        RegisterAccess ra = RegisterAccess.getInstance();
        print("psr0=" + ra.getPSR(0));
        print("psr2=" + ra.getPSR(2));
        print("psr4=" + ra.getPSR(4));
        print("psr15=" + ra.getPSR(15));
        print("psr20=" + ra.getPSR(20));
        print("psr31=" + ra.getPSR(31));
        print("psr48=" + ra.getPSR(48));
        print("psr127=" + ra.getPSR(127));
        ra.setGPR(10, 0x1234);
        print("gpr=" + ra.getGPR(10));
        ra.setPSR(4, 7);
        print("psr4w=" + ra.getPSR(4));
        Status st = Status.getInstance();
        st.set(42);
        print("status=" + st.get());
    }

    private void psr102() {
        RegisterAccess ra = RegisterAccess.getInstance();
        Status st = Status.getInstance();
        st.addListener(new StatusListener() {
            public void receive(int data) {
                print("psr102:" + data);
            }
        });
        ra.setPSR(102, 77);
        print("after");
    }

    private void reentrant() {
        final RegisterAccess ra = RegisterAccess.getInstance();
        Status st = Status.getInstance();
        st.addListener(new StatusListener() {
            public void receive(int data) {
                print("re:" + data);
                ra.setPSR(7, 5);
                print("re-psr4=" + ra.getPSR(4));
            }
        });
        ra.setPSR(102, 77);
        print("after-fanout");
    }

    private void emit() {
        RegisterAccess ra = RegisterAccess.getInstance();
        Status st = Status.getInstance();
        ra.setPSR(6, 800);
        ra.setPSR(5, 2);
        ra.setPSR(5, 2);
        ra.setPSR(8, 1234);
        ra.setPSR(9, 1);
        st.send(42);
        print("emitted");
    }
}