package org.bluray.net;

import java.util.StringTokenizer;
import org.davic.net.InvalidLocatorException;
import org.davic.net.Locator;

/** A <code>bd://</code> address; bluray/net.rs reads the same grammar for the player. */
public class BDLocator extends Locator {
    public static final int NOTLOCATED = -1;

    protected String pathSegments;
    protected String disc;
    protected int primaryAudioNum = NOTLOCATED;
    protected int secondaryAudioNum = NOTLOCATED;
    protected int primaryVideoNum = NOTLOCATED;
    protected int secondaryVideoNum = NOTLOCATED;
    protected int textStreamNum = NOTLOCATED;
    protected int jar = NOTLOCATED;
    protected int mark = NOTLOCATED;
    protected int playItem = NOTLOCATED;
    protected int playList = NOTLOCATED;
    protected int sound = NOTLOCATED;
    protected int titleNum = NOTLOCATED;

    public BDLocator(String url) throws InvalidLocatorException {
        super(url);
        if (!url.startsWith("bd://")) throw invalid(url);
        String rest = url.substring(5);
        if (rest.startsWith("JAR:")) {
            if (rest.length() < 9) throw invalid(url);
            jar = number(rest.substring(4, 9), 10, 99999);
            if (rest.length() > 9) pathSegments = rest.substring(9);
        } else if (rest.startsWith("SOUND:")) {
            sound = number(rest.substring(6), 16, 127);
        } else {
            parse(rest);
        }
    }

    public BDLocator(String disc, int titleNum, int playList) throws InvalidLocatorException {
        this(disc, titleNum, playList, NOTLOCATED, NOTLOCATED, null);
    }

    public BDLocator(String disc, int titleNum, int jar, int sound) throws InvalidLocatorException {
        super(null);
        if (jar >= 0 && sound >= 0) throw invalid("both a JAR and a sound");
        setPlace(disc, titleNum);
        this.jar = checked(jar, 99999);
        this.sound = checked(sound, 127);
        url = getUrl();
    }

    public BDLocator(String disc, int titleNum, int playList, int playItem, int mark, String[] componentTags)
            throws InvalidLocatorException {
        super(null);
        setPlace(disc, titleNum);
        this.playList = checked(playList, 1999);
        this.playItem = checked(playItem, 998);
        this.mark = checked(mark, 998);
        if (componentTags != null) {
            for (int i = 0; i < componentTags.length; i++) {
                if (!setComponent(componentTags[i])) throw invalid(componentTags[i]);
            }
        }
        url = getUrl();
    }

    private static InvalidLocatorException invalid(String what) {
        return new InvalidLocatorException(what);
    }

    private static int checked(int value, int max) throws InvalidLocatorException {
        if (value < NOTLOCATED || value > max) throw invalid(Integer.toString(value));
        return value;
    }

    private static int number(String text, int radix, int max) throws InvalidLocatorException {
        try {
            int value = Integer.parseInt(text, radix);
            if (value >= 0 && value <= max) return value;
        } catch (NumberFormatException e) {
            // Falls through to the refusal.
        }
        throw invalid(text);
    }

    private void setPlace(String disc, int title) throws InvalidLocatorException {
        if (disc != null) {
            boolean good = disc.length() == 32;
            for (int i = 0; good && i < 32; i++) good = Character.digit(disc.charAt(i), 16) >= 0;
            if (!good) throw invalid(disc);
        }
        this.disc = disc;
        // First play and the top menu are not numbered titles.
        titleNum = title == 65534 || title == 65535 ? title : checked(title, 999);
    }

    private void parse(String text) throws InvalidLocatorException {
        StringTokenizer parts = new StringTokenizer(text, ".", true);
        boolean separated = true;
        while (parts.hasMoreTokens()) {
            String part = parts.nextToken();
            if (part.equals(".") == separated) throw invalid(text);
            separated = !separated;
            if (part.equals(".")) continue;
            if (playList >= 0) {
                parseInPlayList(part);
            } else if (part.startsWith("PLAYLIST:")) {
                playList = number(part.substring(9), 10, 1999);
            } else if (part.length() == 32) {
                setPlace(part, titleNum);
            } else if (part.length() <= 4) {
                setPlace(disc, number(part, 16, 65535));
            } else {
                throw invalid(text);
            }
        }
        if (separated) throw invalid(text);
    }

    private void parseInPlayList(String part) throws InvalidLocatorException {
        if (part.startsWith("ITEM:")) {
            playItem = number(part.substring(5), 10, 998);
        } else if (part.startsWith("MARK:")) {
            mark = number(part.substring(5), 10, 998);
        } else {
            StringTokenizer tags = new StringTokenizer(part, "&");
            while (tags.hasMoreTokens()) {
                if (!setComponent(tags.nextToken())) throw invalid(part);
            }
        }
    }

    private boolean setComponent(String tag) throws InvalidLocatorException {
        int colon = tag.indexOf(':');
        if (colon < 0) return false;
        String kind = tag.substring(0, colon);
        int n = number(tag.substring(colon + 1), 10, Integer.MAX_VALUE);
        if (kind.equals("A1")) primaryAudioNum = n;
        else if (kind.equals("A2")) secondaryAudioNum = n;
        else if (kind.equals("V1")) primaryVideoNum = n;
        else if (kind.equals("V2")) secondaryVideoNum = n;
        else if (kind.equals("P")) textStreamNum = n;
        else return false;
        return true;
    }

    private static String join(String[] kinds, int[] numbers, String separator) {
        StringBuffer out = new StringBuffer();
        for (int i = 0; i < kinds.length; i++) {
            if (numbers[i] <= 0) continue;
            if (out.length() > 0) out.append(separator);
            out.append(kinds[i]).append(':').append(numbers[i]);
        }
        return out.toString();
    }

    private static String five(int n) {
        String digits = Integer.toString(n);
        return "00000".substring(Math.min(5, digits.length())) + digits;
    }

    protected String getUrl() {
        StringBuffer out = new StringBuffer("bd://");
        boolean item = jar >= 0 || playList >= 0 || sound >= 0;
        if (disc != null && disc.length() > 0) {
            out.append(disc);
            if (titleNum >= 0) out.append('.');
        }
        if (titleNum >= 0) {
            out.append(Integer.toString(titleNum, 16));
            if (item) out.append('.');
        }
        if (jar >= 0) {
            out.append("JAR:").append(five(jar));
            if (pathSegments != null) out.append(pathSegments);
        } else if (playList >= 0) {
            out.append("PLAYLIST:").append(five(playList));
            if (playItem >= 0) out.append(".ITEM:").append(five(playItem));
            if (mark >= 0) out.append(".MARK:").append(five(mark));
            String tags = join(new String[] {"A1", "A2", "V1", "V2", "P"}, new int[] {
                primaryAudioNum, secondaryAudioNum, primaryVideoNum, secondaryVideoNum, textStreamNum}, "&");
            if (tags.length() > 0) out.append('.').append(tags);
        } else if (sound >= 0) {
            out.append("SOUND:").append(Integer.toString(sound, 16));
        }
        return out.toString();
    }

    public int hashCode() {
        return url.hashCode();
    }

    public boolean equals(Object other) {
        return other != null && other.getClass() == getClass() && url.equals(((BDLocator) other).url);
    }

    public boolean isJarFileItem() {
        return jar >= 0;
    }

    public boolean isPlayListItem() {
        return playList >= 0;
    }

    public boolean isSoundItem() {
        return sound >= 0;
    }

    public int getComponentTagsCount() {
        return getComponentTags().length;
    }

    public String[] getComponentTags() {
        if (!isPlayListItem()) return new String[0];
        StringTokenizer tags = new StringTokenizer(join(new String[] {"V1", "A1", "V2", "A2", "P"}, new int[] {
            primaryVideoNum, primaryAudioNum, secondaryVideoNum, secondaryAudioNum, textStreamNum}, "&"), "&");
        String[] out = new String[tags.countTokens()];
        for (int i = 0; i < out.length; i++) out[i] = tags.nextToken();
        return out;
    }

    public String getDiscId() {
        return disc;
    }

    public int getTitleNumber() {
        return titleNum;
    }

    public int getJarFileId() {
        return jar;
    }

    public String getPathSegments() {
        return pathSegments;
    }

    public int getSoundId() {
        return sound;
    }

    public int getPlayListId() {
        return playList;
    }

    public int getMarkId() {
        return mark;
    }

    public int getPlayItemId() {
        return playItem;
    }

    public int getPrimaryAudioStreamNumber() {
        return primaryAudioNum;
    }

    public int getSecondaryAudioStreamNumber() {
        return secondaryAudioNum;
    }

    public int getPrimaryVideoStreamNumber() {
        return primaryVideoNum;
    }

    public int getSecondaryVideoStreamNumber() {
        return secondaryVideoNum;
    }

    public int getPGTextStreamNumber() {
        return textStreamNum;
    }

    public void setPlayListId(int id) {
        if (id < 0) return;
        playList = id;
        url = getUrl();
    }

    public void setMarkId(int id) {
        if (id < 0) return;
        mark = id;
        url = getUrl();
    }

    public void setPlayItemId(int id) {
        if (id < 0) return;
        playItem = id;
        url = getUrl();
    }

    public void setPrimaryAudioStreamNumber(int num) {
        if (num < 0) return;
        primaryAudioNum = num;
        url = getUrl();
    }

    public void setSecondaryAudioStreamNumber(int num) {
        if (num < 0) return;
        secondaryAudioNum = num;
        url = getUrl();
    }

    public void setPrimaryVideoStreamNumber(int num) {
        if (num < 0) return;
        primaryVideoNum = num;
        url = getUrl();
    }

    public void setSecondaryVideoStreamNumber(int num) {
        if (num < 0) return;
        secondaryVideoNum = num;
        url = getUrl();
    }

    public void setPGTextStreamNumber(int num) {
        if (num < 0) return;
        textStreamNum = num;
        url = getUrl();
    }
}
