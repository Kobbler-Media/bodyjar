package org.bluray.system;

public class RegisterAccess {
    public static final int PSR_AUDIO_STN = 1;
    public static final int PSR_PG_TXTST_STN = 2;
    public static final int PSR_ANGLE_NR = 3;
    public static final int PSR_TITLE_NR = 4;
    public static final int PSR_CHAPTER_NR = 5;
    public static final int PSR_PLAYLIST_ID = 6;
    public static final int PSR_PLAYITEM_ID = 7;

    public static native RegisterAccess getInstance();

    public native int getGPR(int num);

    public native int getPSR(int num);

    public native void setGPR(int num, int value);

    public native void setPSR(int num, int value);
}
