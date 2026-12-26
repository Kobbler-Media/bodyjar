package org.davic.media;

import javax.media.Control;

public interface LanguageControl extends Control {
    String[] listAvailableLanguages();

    void selectLanguage(String string) throws LanguageNotAvailableException, NotAuthorizedException;

    String getCurrentLanguage();

    String selectDefaultLanguage() throws NotAuthorizedException;
}
