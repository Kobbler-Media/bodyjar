package org.bodyjar.media;

import org.bluray.media.StreamNotAvailableException;
import org.davic.media.LanguageNotAvailableException;
import org.davic.media.NotAuthorizedException;

/** A choice among the streams of one kind; the choice itself is in a player register. */
abstract class StreamSetting extends PlayerControl {
    final DiscPlayer player;
    private final String kind;

    StreamSetting(DiscPlayer player, String kind) {
        this.player = player;
        this.kind = kind;
    }

    public abstract int getCurrentStreamNumber();

    abstract void choose(int number);

    /** The register with the language the user prefers. */
    abstract int languageRegister();

    PlayListFacts.Stream[] streams() {
        PlayListFacts facts = player.facts();
        PlayListFacts.Stream[] known = facts == null ? null : facts.streams(player.playItem(), kind);
        return known == null ? new PlayListFacts.Stream[0] : known;
    }

    PlayListFacts.Stream current() {
        PlayListFacts.Stream[] all = streams();
        int number = getCurrentStreamNumber();
        return number < 1 || number > all.length ? null : all[number - 1];
    }

    public int[] listAvailableStreamNumbers() {
        int[] numbers = new int[streams().length];
        for (int i = 0; i < numbers.length; i++) numbers[i] = i + 1;
        return numbers;
    }

    public void selectStreamNumber(int number) throws StreamNotAvailableException {
        PlayListFacts facts = player.facts();
        PlayListFacts.Stream[] known = facts == null ? null : facts.streams(player.playItem(), kind);
        if (number < 1 || known != null && number > known.length) throw new StreamNotAvailableException();
        choose(number);
    }

    public String[] listAvailableLanguages() {
        PlayListFacts.Stream[] all = streams();
        String[] languages = new String[all.length];
        for (int i = 0; i < all.length; i++) languages[i] = all[i].language;
        return languages;
    }

    public String getCurrentLanguage() {
        PlayListFacts.Stream stream = current();
        return stream == null ? "" : stream.language;
    }

    public void selectLanguage(String language) throws LanguageNotAvailableException, NotAuthorizedException {
        PlayListFacts.Stream[] all = streams();
        for (int i = 0; i < all.length; i++) {
            if (all[i].language.equals(language)) {
                choose(i + 1);
                return;
            }
        }
        throw new LanguageNotAvailableException(language);
    }

    public String selectDefaultLanguage() throws NotAuthorizedException {
        int code = Transport.register(languageRegister());
        String language = new String(new char[] {
            (char) (code >> 16 & 0xff), (char) (code >> 8 & 0xff), (char) (code & 0xff)});
        try {
            selectLanguage(language);
        } catch (LanguageNotAvailableException e) {
            throw new NotAuthorizedException(language);
        }
        return language;
    }
}
