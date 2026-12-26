package org.bodyjar.media;

import javax.media.Time;
import org.davic.media.MediaTimePositionChangedEvent;
import org.davic.media.MediaTimePositionControl;

/** The media time once more, under DAVIC's name. */
final class TimeSetting extends PlayerControl implements MediaTimePositionControl {
    private final DiscPlayer player;

    TimeSetting(DiscPlayer player) {
        this.player = player;
    }

    public Time getMediaTimePosition() {
        return player.getMediaTime();
    }

    public Time setMediaTimePosition(Time time) {
        player.setMediaTime(time);
        Time now = player.getMediaTime();
        int state = player.getState();
        player.post(new MediaTimePositionChangedEvent(player, state, state, state, now));
        return now;
    }
}
