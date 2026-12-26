package popup;

import java.awt.Color;
import java.awt.Component;
import java.awt.Graphics;
import java.awt.event.KeyEvent;

import javax.media.Player;
import javax.media.Time;

import org.bluray.ui.event.HRcEvent;
import org.dvb.event.EventManager;
import org.dvb.event.UserEvent;
import org.dvb.event.UserEventListener;
import org.dvb.event.UserEventRepository;

import testdisc.Film;
import testdisc.PixelText;
import testdisc.TestXlet;

/** The usual film overlay: nothing on screen until the popup key, then a bar that can seek or close. */
public class PopupMenu extends TestXlet implements UserEventListener {
    private static final String[] ITEMS = {"PLAY", "CHAPTER 2", "CLOSE"};
    private Player player;
    private boolean open;
    private int selected;

    protected Component content() {
        Component view = new Component() {
            public void paint(Graphics g) {
                if (!open) {
                    return;
                }
                g.setColor(new Color(16, 24, 64, 200));
                g.fillRect(0, 880, 1920, 200);
                for (int i = 0; i < ITEMS.length; i++) {
                    boolean here = i == selected;
                    g.setColor(here ? new Color(250, 200, 40) : new Color(48, 72, 160));
                    g.fillRect(200 + 540 * i, 930, 440, 90);
                    g.setColor(here ? Color.black : Color.white);
                    PixelText.draw(g, ITEMS[i], 230 + 540 * i, 957, 5);
                }
            }
        };
        view.setBounds(0, 0, 1920, 1080);
        return view;
    }

    protected void test() throws Exception {
        UserEventRepository keys = new UserEventRepository("popup");
        keys.addAllArrowKeys();
        keys.addKey(KeyEvent.VK_ENTER);
        keys.addKey(HRcEvent.VK_POPUP_MENU);
        EventManager.getInstance().addUserEventListener(this, keys);
        player = Film.open(0);
        player.start();
    }

    public void userEventReceived(UserEvent event) {
        if (event.getType() != KeyEvent.KEY_PRESSED) {
            return;
        }
        int code = event.getCode();
        if (code == HRcEvent.VK_POPUP_MENU) {
            show(!open);
        } else if (open && code == KeyEvent.VK_RIGHT) {
            select(Math.min(selected + 1, ITEMS.length - 1));
        } else if (open && code == KeyEvent.VK_LEFT) {
            select(Math.max(selected - 1, 0));
        } else if (open && code == KeyEvent.VK_ENTER) {
            board.say("chose " + ITEMS[selected]);
            if (selected == 1) {
                player.setMediaTime(new Time(6.0));
            }
            show(false);
        }
    }

    private void select(int item) {
        selected = item;
        board.say("item " + item);
        scene.repaint();
    }

    private void show(boolean visible) {
        open = visible;
        board.say(visible ? "open" : "closed");
        scene.repaint();
    }
}
