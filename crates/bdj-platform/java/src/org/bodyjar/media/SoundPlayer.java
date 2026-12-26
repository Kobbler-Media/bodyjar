package org.bodyjar.media;

import javax.media.Control;
import javax.media.ControllerErrorEvent;
import javax.media.Time;

/** One of the disc's interactive sounds, or silence for media the platform does not play. */
final class SoundPlayer extends BasePlayer {
    /** Keeps a looped sound of unknown length from spinning. */
    private static final int SHORTEST = 100;

    private final int id;
    private final int length;
    private Thread playing;

    SoundPlayer(int id) {
        this.id = id;
        length = Math.max(SHORTEST, id < 0 ? 0 : Transport.soundLength(id));
        setControls(new Control[] {new GainSetting.Overall()});
    }

    ControllerErrorEvent cue() {
        return null;
    }

    /** The host does the playing and does not report its end, so that is worked out here. */
    void begin() {
        if (id >= 0) Transport.sound(id);
        final Thread clock = new Thread("sound") {
            public void run() {
                try {
                    Thread.sleep(length);
                } catch (Exception e) {
                    return;
                }
                synchronized (Transport.LOCK) {
                    if (playing == this) ended();
                }
            }
        };
        playing = clock;
        clock.setDaemon(true);
        clock.start();
    }

    void halt() {
        if (playing != null) playing.interrupt();
        playing = null;
    }

    void free() {
    }

    long now() {
        return 0;
    }

    void moveTo(long nanoseconds) {
    }

    public Time getDuration() {
        return new Time(length * 1000000L);
    }
}
