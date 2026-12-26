package org.bodyjar.media;

import java.util.Vector;
import org.bodyjar.DiscTitles;

/** What does not change about a playlist. */
final class PlayListFacts {
    private static final int FIELDS = 5;

    /** One stream a play item offers; its position in the table is its number. */
    static final class Stream {
        final String coding;
        final String language;

        Stream(String coding, String language) {
            this.coding = coding;
            this.language = language;
        }
    }

    final int id;
    final long duration;
    final int playItems;
    /** 0 if the disc does not say. */
    final int angles;
    final int[] markTypes;
    final long[] markTimes;

    private final String[][] streams;

    private PlayListFacts(int id, long[] numbers) {
        this.id = id;
        duration = numbers[0];
        playItems = (int) numbers[1];
        angles = (int) numbers[2];
        int marks = (numbers.length - 3) / 2;
        markTypes = new int[marks];
        markTimes = new long[marks];
        for (int i = 0; i < marks; i++) {
            markTypes[i] = (int) numbers[3 + 2 * i];
            markTimes[i] = numbers[4 + 2 * i];
        }
        streams = new String[playItems][];
    }

    static PlayListFacts of(int id) {
        long[] numbers = id < 0 ? null : Transport.describe(id);
        return numbers == null ? null : new PlayListFacts(id, numbers);
    }

    /** The streams of a play item, by the tag BD locators use; null if the disc does not say. */
    Stream[] streams(int item, String kind) {
        if (item < 0 || item >= playItems) return null;
        synchronized (streams) {
            if (streams[item] == null) streams[item] = DiscTitles.streams(id, item);
        }
        String[] all = streams[item];
        if (all.length == 0) return null;
        Vector found = new Vector();
        for (int at = 0; at < all.length; at += FIELDS) {
            if (all[at].equals(kind)) found.addElement(new Stream(all[at + 2], all[at + 3]));
        }
        return (Stream[]) found.toArray(new Stream[found.size()]);
    }
}
