package org.havi.ui;

import java.io.IOException;
import java.net.URL;
import javax.media.Controller;
import javax.media.ControllerEvent;
import javax.media.ControllerListener;
import javax.media.EndOfMediaEvent;
import javax.media.Manager;
import javax.media.MediaLocator;
import javax.media.NoPlayerException;
import javax.media.Player;
import javax.media.Time;
import org.bodyjar.media.DiscPlayer;

/** A sound played by the media framework, always from its beginning. */
public class HSound {
    private Player player;
    private boolean looping;

    public HSound() {
    }

    public void load(String location) throws IOException, SecurityException {
        if (location == null) throw new NullPointerException();
        load(new MediaLocator(location.startsWith("bd:") ? location : "file:" + location));
    }

    public void load(URL contents) throws IOException, SecurityException {
        load(new MediaLocator(contents));
    }

    private void load(MediaLocator locator) throws IOException {
        dispose();
        try {
            use(Manager.createPlayer(locator));
        } catch (NoPlayerException e) {
            throw new IOException("no player for " + locator);
        }
    }

    /** Raw samples are recognised but stay silent: the platform only plays the disc's own sounds. */
    public void set(byte[] data) {
        dispose();
        if (!startsWith(data, "FORM") && !startsWith(data, "RIFF")) {
            throw new IllegalArgumentException("not a sound");
        }
        try {
            use(DiscPlayer.create(new MediaLocator("file:")));
        } catch (NoPlayerException e) {
            throw new IllegalArgumentException(e.toString());
        }
    }

    private static boolean startsWith(byte[] data, String magic) {
        if (data.length < magic.length()) return false;
        for (int i = 0; i < magic.length(); i++) {
            if (data[i] != magic.charAt(i)) return false;
        }
        return true;
    }

    private synchronized void use(final Player made) {
        player = made;
        made.addControllerListener(new ControllerListener() {
            public void controllerUpdate(ControllerEvent event) {
                if (event instanceof EndOfMediaEvent) again(made);
            }
        });
    }

    private synchronized void again(Player ended) {
        if (player == ended && looping) restart();
    }

    private void restart() {
        if (player.getState() == Controller.Started) player.stop();
        if (player.getState() >= Controller.Realized) player.setMediaTime(new Time(0));
        player.start();
    }

    private synchronized void begin(boolean repeat) {
        if (player == null) return;
        looping = repeat;
        restart();
    }

    public void play() {
        begin(false);
    }

    public void loop() {
        begin(true);
    }

    public synchronized void stop() {
        looping = false;
        if (player != null) player.stop();
    }

    public synchronized void dispose() {
        stop();
        if (player != null) player.close();
        player = null;
    }
}
