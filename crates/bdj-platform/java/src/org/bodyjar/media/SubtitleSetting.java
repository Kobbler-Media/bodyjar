package org.bodyjar.media;

import org.bluray.media.StreamNotAvailableException;
import org.bluray.media.SubtitleStyleNotAvailableException;
import org.bluray.media.SubtitlingControl;
import org.bluray.media.TextSubtitleNotAvailableException;
import org.bluray.ti.CodingType;
import org.dvb.media.SubtitleAvailableEvent;
import org.dvb.media.SubtitleListener;
import org.dvb.media.SubtitleNotAvailableEvent;
import org.dvb.media.SubtitleNotSelectedEvent;
import org.dvb.media.SubtitleSelectedEvent;

/** Which subtitles show, and whether they do. */
final class SubtitleSetting extends StreamSetting implements SubtitlingControl {
    private static final int SHOWN = 0x80000000;
    private static final int OF_SECONDARY_VIDEO = 0x40000000;
    private static final int NUMBER = 0xfff;
    private static final int LAST_STYLE = 25;
    private static final int PLAYER_STYLE = 255;

    private final Listeners listeners = new Listeners();

    SubtitleSetting(DiscPlayer player) {
        super(player, "P");
    }

    public int getCurrentStreamNumber() {
        return Transport.register(Transport.SUBTITLE) & NUMBER;
    }

    void choose(int number) {
        Transport.setRegister(Transport.SUBTITLE, number, NUMBER);
    }

    int languageRegister() {
        return Transport.SUBTITLE_LANGUAGE;
    }

    public void selectSubtitle(int number) throws StreamNotAvailableException {
        selectStreamNumber(number);
    }

    private static boolean isSet(int flag) {
        return (Transport.register(Transport.SUBTITLE) & flag) != 0;
    }

    private static boolean set(int flag, boolean on) {
        boolean before = isSet(flag);
        Transport.setRegister(Transport.SUBTITLE, on ? flag : 0, flag);
        return before;
    }

    public boolean isSubtitlingOn() {
        return isSet(SHOWN);
    }

    public boolean setSubtitling(boolean on) {
        return set(SHOWN, on);
    }

    public boolean isPipSubtitleMode() {
        return isSet(OF_SECONDARY_VIDEO);
    }

    public boolean setPipSubtitleMode(boolean on) {
        return set(OF_SECONDARY_VIDEO, on);
    }

    public CodingType getCurrentSubtitleType() {
        PlayListFacts.Stream stream = current();
        if (stream == null) return null;
        return stream.coding.equals("TEXT_SUBTITLE") ? CodingType.TEXT_SUBTITLE : CodingType.PRESENTATION_GRAPHICS;
    }

    private void requireText() throws TextSubtitleNotAvailableException {
        if (getCurrentSubtitleType() != CodingType.TEXT_SUBTITLE) throw new TextSubtitleNotAvailableException();
    }

    private static void requireStyle(int style) throws SubtitleStyleNotAvailableException {
        if (style < 1 || style > LAST_STYLE && style != PLAYER_STYLE) throw new SubtitleStyleNotAvailableException();
    }

    public void setSubtitleStyle(int style)
            throws TextSubtitleNotAvailableException, SubtitleStyleNotAvailableException {
        requireStyle(style);
        requireText();
        Transport.setRegister(Transport.SUBTITLE_STYLE, style, ~0);
    }

    public int getSubtitleStyle() throws TextSubtitleNotAvailableException, SubtitleStyleNotAvailableException {
        requireText();
        int style = Transport.register(Transport.SUBTITLE_STYLE);
        requireStyle(style);
        return style;
    }

    public void addSubtitleListener(SubtitleListener listener) {
        listeners.add(listener);
    }

    public void removeSubtitleListener(SubtitleListener listener) {
        listeners.remove(listener);
    }

    void changed(int register) {
        if ((register & SHOWN) != 0) listeners.post(new SubtitleSelectedEvent(this));
        else listeners.post(new SubtitleNotSelectedEvent(this));
    }

    void itemReached() {
        if (streams().length > 0) listeners.post(new SubtitleAvailableEvent(this));
        else listeners.post(new SubtitleNotAvailableEvent(this));
    }
}
