package testdisc;

import javax.media.Manager;
import javax.media.Player;

import org.bluray.net.BDLocator;
import org.davic.media.MediaLocator;

/** Playlist playback through JMF. */
public final class Film {
    private Film() {
    }

    public static Player open(int playlist) throws Exception {
        String name = "0000" + playlist;
        Player player = Manager.createPlayer(new MediaLocator(new BDLocator("bd://PLAYLIST:" + name)));
        player.prefetch();
        return player;
    }
}
