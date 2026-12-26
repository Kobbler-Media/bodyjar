package lifecycle;

import org.dvb.application.AppID;
import org.dvb.application.AppProxy;
import org.dvb.application.AppsDatabase;

import testdisc.TestXlet;

/** Starts misbehaving neighbours one by one and reports the state each ends in; must itself keep running. */
public class Watcher extends TestXlet {
    private static final String[] CASES = {"init", "init unchecked", "start", "start unchecked", "destroy", "none"};

    private static int settle(AppProxy proxy) throws InterruptedException {
        int state = proxy.getState();
        for (int same = 0; same < 5;) {
            Thread.sleep(100);
            same = proxy.getState() == state ? same + 1 : 0;
            state = proxy.getState();
        }
        return state;
    }

    protected void test() throws Exception {
        AppsDatabase database = AppsDatabase.getAppsDatabase();
        for (int i = 0; i < CASES.length; i++) {
            AppProxy proxy = database.getAppProxy(new AppID(0x7fff0001, 0x4001 + i));
            proxy.start();
            int state = settle(proxy);
            System.out.println("EVENT state " + state);
            boolean running = state == AppProxy.STARTED;
            board.say(CASES[i] + " running " + running);
            if (running) {
                proxy.stop(true);
                state = settle(proxy);
                System.out.println("EVENT state " + state);
                board.say(CASES[i] + " stopped " + (state != AppProxy.STARTED));
            }
        }
    }
}
