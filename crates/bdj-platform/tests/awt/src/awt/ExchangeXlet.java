package awt;

import java.rmi.*;
import javax.tv.xlet.*;
import org.dvb.io.ixc.IxcRegistry;

/** Object sharing between applications. */
public class ExchangeXlet implements Xlet {
    public interface Greeter extends Remote {
        String greet(String name) throws RemoteException;
    }

    static class English implements Greeter {
        public String greet(String name) { return "hello " + name; }
    }

    static synchronized void log(String s) { System.out.println(s); }

    // The platform classes carry no throws clauses, so javac refuses to catch their checked types.
    static String kind(Exception e) { return e.getClass().getName(); }

    private XletContext context;

    public void initXlet(XletContext c) { context = c; }
    public void pauseXlet() {}
    public void destroyXlet(boolean b) {}

    public void startXlet() {
        try {
            if (Mode.next.equals("serve")) serve();
            else use();
        } catch (Throwable t) {
            log("failed " + t);
            t.printStackTrace();
        }
        log("ready");
    }

    private void serve() throws Exception {
        IxcRegistry.bind(context, "greeter", new English());
        try {
            IxcRegistry.bind(context, "greeter", new English());
        } catch (Exception e) {
            log(kind(e));
        }
        IxcRegistry.rebind(context, "greeter", new English());
        IxcRegistry.bind(context, "other", new English());
        IxcRegistry.unbind(context, "other");
        try {
            IxcRegistry.unbind(context, "other");
        } catch (Exception e) {
            log(kind(e));
        }
        try {
            IxcRegistry.bind(context, null, new English());
        } catch (NullPointerException e) {
            log("no name");
        }
    }

    private void use() throws Exception {
        String[] all = IxcRegistry.list(context);
        log("listed " + all.length);
        try {
            IxcRegistry.lookup(context, "greeter");
        } catch (IllegalArgumentException e) {
            log("bad path");
        }
        try {
            Greeter g = (Greeter) IxcRegistry.lookup(context, "/1/2/greeter");
            log("answer " + g.greet("you"));
        } catch (Exception e) {
            log("lookup " + kind(e));
        }
    }
}
