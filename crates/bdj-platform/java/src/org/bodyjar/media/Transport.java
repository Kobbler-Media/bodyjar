package org.bodyjar.media;

import javax.media.Player;

/** The disc's one playback position, as the players share it; bluray/transport.rs. Times are milliseconds. */
final class Transport {
    /** Held by a player while it changes state. Applications are never called with it held. */
    static final Object LOCK = new Object();

    static final int AUDIO = 1;
    static final int SUBTITLE = 2;
    static final int ANGLE = 3;
    static final int PLAY_ITEM = 7;
    static final int SECONDARY = 14;
    static final int AUDIO_LANGUAGE = 16;
    static final int SUBTITLE_LANGUAGE = 17;
    static final int SUBTITLE_STYLE = 25;

    private Transport() {
    }

    /** Duration, play items and angles, then the type and time of every mark; null without such a playlist. */
    static native long[] describe(int playList);

    /** Cue a playlist at a play item, a mark or a time, each -1 if not given. */
    static native boolean select(int playList, int playItem, int mark, long time);

    static native void play();

    static native void close();

    static native long time();

    static native void seek(int playItem, int mark, long time);

    static native boolean rate(float rate);

    static native boolean angle(int angle);

    static native long maskedOperations();

    static native boolean sound(int id);

    /** Milliseconds; 0 if the disc has no such sound. */
    static native int soundLength(int id);

    static native int register(int number);

    static native void setRegister(int number, int value, int mask);

    /** Part of the video and where on the screen it goes, as fractions: x, y, width and height of each. */
    static native void showVideo(float[] both);

    /** Keep a player until it is closed, by its title's end at the latest. */
    static native void hold(Player player);

    static native void release(Player player);
}
