package keys;

import java.awt.event.KeyEvent;
import java.awt.event.KeyListener;

import org.davic.resources.ResourceClient;
import org.davic.resources.ResourceProxy;
import org.dvb.event.EventManager;
import org.dvb.event.UserEvent;
import org.dvb.event.UserEventListener;
import org.dvb.event.UserEventRepository;

import org.havi.ui.event.HRcEvent;

import testdisc.TestXlet;

/** The same keys seen by an AWT listener, a shared repository and an exclusive repository; BLUE ends the test. */
public class Keys extends TestXlet implements KeyListener, UserEventListener, ResourceClient {
    private final StringBuffer awt = new StringBuffer();
    private final StringBuffer shared = new StringBuffer();
    private final StringBuffer exclusive = new StringBuffer();

    protected void test() throws InterruptedException {
        scene.addKeyListener(this);
        scene.requestFocus();
        UserEventRepository anyone = new UserEventRepository("shared");
        anyone.addAllArrowKeys();
        anyone.addAllNumericKeys();
        EventManager.getInstance().addUserEventListener(this, anyone);

        UserEventRepository ours = new UserEventRepository("exclusive");
        ours.addAllColourKeys();
        boolean granted = EventManager.getInstance().addUserEventListener(new UserEventListener() {
            public void userEventReceived(UserEvent event) {
                if (event.getType() == KeyEvent.KEY_PRESSED) {
                    exclusive.append(" " + event.getCode());
                }
            }
        }, this, ours);
        board.say("exclusive granted " + granted);
        while (exclusive.indexOf("" + HRcEvent.VK_COLORED_KEY_3) < 0) {
            Thread.sleep(50);
        }
        // The routes run on different threads, so only the order within each is defined.
        Thread.sleep(500);
        board.say("shared" + shared);
        board.say("awt" + awt);
        board.say("exclusive" + exclusive);
    }

    public void userEventReceived(UserEvent event) {
        if (event.getType() == KeyEvent.KEY_PRESSED) {
            shared.append(" " + event.getCode());
        }
    }

    public void keyPressed(KeyEvent event) {
        awt.append(" " + event.getKeyCode());
    }

    public void keyReleased(KeyEvent event) {
    }

    public void keyTyped(KeyEvent event) {
    }

    public boolean requestRelease(ResourceProxy proxy, Object data) {
        return false;
    }

    public void release(ResourceProxy proxy) {
    }

    public void notifyRelease(ResourceProxy proxy) {
    }
}
