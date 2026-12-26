package org.bluray.media;

import org.bluray.ti.CodingType;
import org.davic.media.LanguageNotAvailableException;
import org.davic.media.NotAuthorizedException;
import org.dvb.media.SubtitlingEventControl;

public interface SubtitlingControl extends SubtitlingEventControl {
    String selectDefaultLanguage() throws NotAuthorizedException;

    void selectLanguage(String language) throws LanguageNotAvailableException, NotAuthorizedException;

    void selectStreamNumber(int number) throws StreamNotAvailableException;

    void selectSubtitle(int subtitle) throws StreamNotAvailableException;

    boolean setPipSubtitleMode(boolean mode);

    void setSubtitleStyle(int style) throws TextSubtitleNotAvailableException, SubtitleStyleNotAvailableException;

    String getCurrentLanguage();

    String[] listAvailableLanguages();

    int getCurrentStreamNumber();

    int[] listAvailableStreamNumbers();

    CodingType getCurrentSubtitleType();

    int getSubtitleStyle() throws TextSubtitleNotAvailableException, SubtitleStyleNotAvailableException;

    boolean isPipSubtitleMode();
}
