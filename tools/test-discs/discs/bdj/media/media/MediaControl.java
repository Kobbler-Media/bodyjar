package media;

import javax.media.ControllerEvent;
import javax.media.ControllerListener;
import javax.media.EndOfMediaEvent;
import javax.media.Player;
import javax.media.StartEvent;
import javax.media.StopEvent;
import javax.media.Time;

import org.bluray.media.PlayListChangeControl;
import org.bluray.media.PlaybackControl;
import org.bluray.media.PlaybackListener;
import org.bluray.media.PlaybackMarkEvent;
import org.bluray.media.PlaybackPlayItemEvent;
import org.bluray.net.BDLocator;

import testdisc.Film;
import testdisc.TestXlet;

/** Start, seek, stop, mark skips, playlist change and end of media through JMF. */
public class MediaControl extends TestXlet implements ControllerListener, PlaybackListener {
    private int ended;

    private static void sleep(int milliseconds) throws InterruptedException {
        Thread.sleep(milliseconds);
    }

    private static boolean between(Player player, double low, double high) {
        double seconds = player.getMediaTime().getSeconds();
        return seconds >= low && seconds <= high;
    }

    protected void test() throws Exception {
        Player player = Film.open(0);
        player.addControllerListener(this);
        PlaybackControl marks = (PlaybackControl) player.getControl("org.bluray.media.PlaybackControl");
        marks.addPlaybackControlListener(this);
        board.say("duration " + Math.round(player.getDuration().getSeconds()));
        player.start();
        sleep(1500);
        board.say("running " + between(player, 0.5, 2.5));
        player.setMediaTime(new Time(5.0));
        sleep(500);
        board.say("seeked " + between(player, 4.0, 7.0));
        marks.skipToMark(1);
        sleep(500);
        board.say("marked " + between(player, 1.0, 4.0));
        player.stop();
        double stopped = player.getMediaTime().getSeconds();
        sleep(600);
        board.say("held " + (Math.abs(player.getMediaTime().getSeconds() - stopped) < 0.2));

        PlayListChangeControl change =
                (PlayListChangeControl) player.getControl("org.bluray.media.PlayListChangeControl");
        change.selectPlayList(new BDLocator("bd://PLAYLIST:00001"));
        board.say("playlist " + change.getCurrentPlayList().getPlayListId());
        synchronized (this) {
            ended = 0;
        }
        player.start();
        synchronized (this) {
            long limit = System.currentTimeMillis() + 10000;
            while (ended == 0 && System.currentTimeMillis() < limit) {
                wait(500);
            }
            board.say("ended " + (ended > 0));
        }
        player.close();
    }

    public void controllerUpdate(ControllerEvent event) {
        if (event instanceof StartEvent || event instanceof StopEvent) {
            System.out.println("EVENT " + event.getClass().getName());
        }
        if (event instanceof EndOfMediaEvent) {
            synchronized (this) {
                ended++;
                notifyAll();
            }
        }
    }

    public void markReached(PlaybackMarkEvent event) {
        System.out.println("EVENT mark " + event.getMark());
    }

    public void playItemReached(PlaybackPlayItemEvent event) {
        System.out.println("EVENT item " + event.getPlayItem());
    }
}
