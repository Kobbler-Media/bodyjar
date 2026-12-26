package org.bluray.media;

import org.davic.media.AudioLanguageControl;
import org.davic.media.LanguageNotAvailableException;
import org.davic.media.NotAuthorizedException;

public interface AudioControl extends AudioLanguageControl {
    int[] listAvailableStreamNumbers();

    int getCurrentStreamNumber();

    void selectStreamNumber(int number) throws StreamNotAvailableException;

    String[] listAvailableLanguages();

    String getCurrentLanguage();

    String selectDefaultLanguage() throws NotAuthorizedException;

    void selectLanguage(String language) throws LanguageNotAvailableException, NotAuthorizedException;
}
