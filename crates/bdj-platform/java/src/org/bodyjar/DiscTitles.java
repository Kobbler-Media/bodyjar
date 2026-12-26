package org.bodyjar;

/** What the disc's index, playlists and BD-J objects say about its titles; bluray/facts.rs. */
public final class DiscTitles {
    private DiscTitles() {
    }

    /** Every title number, First Playback last. */
    public static native int[] numbers();

    public static native boolean exists(int title);

    /** The name of the title's TitleType constant, or null. */
    public static native String type(int title);

    public static native boolean autostartsPlayList(int title);

    public static native int[] playLists(int title);

    public static native int playItems(int playList);

    /** Width and height of a play item's video, or null. */
    public static native int[] videoSize(int playList, int playItem);

    /** A play item's streams, five strings each: kind, number, coding type, language, sub-path. */
    public static native String[] streams(int playList, int playItem);
}
