package org.bodyjar.media;

import org.bluray.media.PlaybackControl;
import org.bluray.media.PlaybackListener;
import org.bluray.media.PlaybackMarkEvent;
import org.bluray.media.PlaybackPlayItemEvent;

/** Skipping to marks and play items. */
final class PlaybackSetting extends PlayerControl implements PlaybackControl {
    private static final int ENTRY = 1;
    private static final int LINK = 2;

    private final DiscPlayer player;
    private final Listeners listeners = new Listeners();

    PlaybackSetting(DiscPlayer player) {
        this.player = player;
    }

    public void addPlaybackControlListener(PlaybackListener listener) {
        listeners.add(listener);
    }

    public void removePlaybackControlListener(PlaybackListener listener) {
        listeners.remove(listener);
    }

    private static void require(int number, int count) {
        if (number < 0 || number >= count) throw new IllegalArgumentException(Integer.toString(number));
    }

    public void skipToMark(int mark) {
        PlayListFacts facts = player.facts();
        require(mark, facts == null ? 0 : facts.markTypes.length);
        player.skip(-1, mark);
    }

    public void skipToPlayItem(int item) {
        PlayListFacts facts = player.facts();
        require(item, facts == null ? 0 : facts.playItems);
        player.skip(item, -1);
    }

    public boolean skipToNextMark(int type) {
        return skip(type, 1);
    }

    public boolean skipToPreviousMark(int type) {
        return skip(type, -1);
    }

    private boolean skip(int type, int direction) {
        if (type != ENTRY && type != LINK) throw new IllegalArgumentException(Integer.toString(type));
        PlayListFacts facts = player.facts();
        if (facts == null) return false;
        long now = player.getMediaNanoseconds() / 1000000;
        int count = facts.markTypes.length;
        for (int i = direction > 0 ? 0 : count - 1; i >= 0 && i < count; i += direction) {
            if (facts.markTypes[i] == type && (facts.markTimes[i] - now) * direction > 0) {
                player.skip(-1, i);
                return true;
            }
        }
        return false;
    }

    void markReached(int mark) {
        listeners.post(new PlaybackMarkEvent(this, mark));
    }

    void itemReached(int item) {
        listeners.post(new PlaybackPlayItemEvent(this, item));
    }
}
