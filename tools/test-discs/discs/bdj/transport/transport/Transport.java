package transport;

import java.awt.Color;
import java.awt.Component;
import java.awt.Graphics;
import java.awt.event.KeyEvent;

import javax.media.ControllerEvent;
import javax.media.ControllerListener;
import javax.media.EndOfMediaEvent;
import javax.media.Player;
import javax.media.RateChangeEvent;
import javax.media.Time;

import org.bluray.media.PrimaryAudioControl;
import org.bluray.media.SubtitlingControl;
import org.bluray.ui.event.HRcEvent;
import org.dvb.event.EventManager;
import org.dvb.event.UserEvent;
import org.dvb.event.UserEventListener;
import org.dvb.event.UserEventRepository;

import testdisc.Film;
import testdisc.PixelText;
import testdisc.TestXlet;

/** A film whose pop-up pauses it, picks its tracks and leaves it for the disc's home page. */
public class Transport extends TestXlet implements UserEventListener, ControllerListener {
    private static final int FILM = 0;
    private static final int HOME = 1;
    private Player player;
    private int playing;
    private boolean paused;
    private boolean open;
    private int selected;

    private String[] items() {
        return playing == HOME
                ? new String[] {"PLAY"}
                : new String[] {paused ? "RESUME" : "PAUSE", "SUBS 2", "AUDIO 2", "HOME"};
    }

    protected Component content() {
        Component view = new Component() {
            public void paint(Graphics g) {
                if (!open) {
                    return;
                }
                String[] items = items();
                g.setColor(new Color(16, 24, 64, 200));
                g.fillRect(0, 60, 1920, 200);
                for (int i = 0; i < items.length; i++) {
                    boolean here = i == selected;
                    g.setColor(here ? new Color(250, 200, 40) : new Color(48, 72, 160));
                    g.fillRect(140 + 420 * i, 110, 360, 90);
                    g.setColor(here ? Color.black : Color.white);
                    PixelText.draw(g, items[i], 170 + 420 * i, 137, 5);
                }
            }
        };
        view.setBounds(0, 0, 1920, 1080);
        return view;
    }

    protected void test() throws Exception {
        UserEventRepository keys = new UserEventRepository("transport");
        keys.addAllArrowKeys();
        keys.addKey(KeyEvent.VK_ENTER);
        keys.addKey(HRcEvent.VK_POPUP_MENU);
        EventManager.getInstance().addUserEventListener(this, keys);
        play(FILM);
    }

    private void play(int playlist) throws Exception {
        if (player != null) {
            player.removeControllerListener(this);
            player.stop();
            player.close();
        }
        player = Film.open(playlist);
        player.addControllerListener(this);
        playing = playlist;
        paused = false;
        selected = 0;
        player.start();
        board.say(playlist == HOME ? "home" : "film");
        show(playlist == HOME);
    }

    public void controllerUpdate(ControllerEvent event) {
        if (event instanceof RateChangeEvent) {
            paused = ((RateChangeEvent) event).getRate() == 0;
            board.say(paused ? "paused" : "running");
            scene.repaint();
        } else if (event instanceof EndOfMediaEvent) {
            player.setMediaTime(new Time(0));
            player.start();
        }
    }

    public void userEventReceived(UserEvent event) {
        if (event.getType() != KeyEvent.KEY_PRESSED) {
            return;
        }
        int code = event.getCode();
        if (code == HRcEvent.VK_POPUP_MENU) {
            show(playing == HOME || !open);
        } else if (open && code == KeyEvent.VK_RIGHT) {
            select(Math.min(selected + 1, items().length - 1));
        } else if (open && code == KeyEvent.VK_LEFT) {
            select(Math.max(selected - 1, 0));
        } else if (open && code == KeyEvent.VK_ENTER) {
            try {
                choose();
            } catch (Exception problem) {
                board.fail("choice", problem);
            }
        }
    }

    private void choose() throws Exception {
        if (playing == HOME) {
            play(FILM);
        } else if (selected == 0) {
            player.setRate(paused ? 1 : 0);
        } else if (selected == 1) {
            SubtitlingControl subtitles = (SubtitlingControl) player.getControl("org.bluray.media.SubtitlingControl");
            subtitles.selectSubtitle(2);
            subtitles.setSubtitling(true);
            show(false);
        } else if (selected == 2) {
            ((PrimaryAudioControl) player.getControl("org.bluray.media.PrimaryAudioControl")).selectStreamNumber(2);
            show(false);
        } else {
            play(HOME);
        }
    }

    private void select(int item) {
        selected = item;
        scene.repaint();
    }

    private void show(boolean visible) {
        open = visible;
        scene.repaint();
    }
}
