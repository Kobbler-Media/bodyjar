package org.bodyjar.media;

import javax.media.ClockStartedError;
import javax.media.ConnectionErrorEvent;
import javax.media.Control;
import javax.media.ControllerErrorEvent;
import javax.media.MediaLocator;
import javax.media.NoPlayerException;
import javax.media.Player;
import javax.media.Time;
import javax.tv.locator.Locator;
import org.bluray.media.InvalidPlayListException;
import org.bluray.net.BDLocator;
import org.davic.net.InvalidLocatorException;

/** The player of a playlist. One at a time has the disc: cueing takes it from the one before. */
public final class DiscPlayer extends BasePlayer {
    // BdjEvent numbers, navigator.rs.
    private static final int PLAY_ITEM = 5;
    private static final int MARK = 7;
    private static final int END = 9;
    private static final int RATE = 11;
    private static final int ANGLE = 12;
    private static final int AUDIO = 13;
    private static final int SUBTITLE = 14;
    private static final int SECONDARY = 15;
    private static final int MASKED = 17;

    private static final float RATE_UNIT = 90000;

    private static DiscPlayer holder;

    private final PlaybackSetting playback = new PlaybackSetting(this);
    private final AngleSetting angle = new AngleSetting(this);
    private final OperationsSetting operations = new OperationsSetting();
    private final SubtitleSetting subtitles = new SubtitleSetting(this);
    private final PictureInPicture secondary = new PictureInPicture(this);
    private final StreamSelection selection = new StreamSelection(this);

    private BDLocator source;
    private PlayListFacts facts;
    /** Where playback goes on once it starts again. */
    private long position;

    private DiscPlayer(BDLocator source, PlayListFacts facts) {
        this.source = source;
        this.facts = facts;
        setControls(new Control[] {
            playback, new PlayListSetting(this), angle, operations, subtitles, selection, secondary,
            new AudioSetting.Primary(this), new AudioSetting.Secondary(this),
            new GainSetting.Overall(), new GainSetting.Primary(), new GainSetting.Secondary(), new Panning(),
            new MainVideo(this), new VideoFormat(this), new TimeSetting(this), new AudioMetadata(),
        });
    }

    /** A player for a playlist or sound, or a silent one for media other than the disc's. */
    public static Player create(MediaLocator locator) throws NoPlayerException {
        String url = locator.toExternalForm();
        if (!url.startsWith("bd:")) return new SoundPlayer(-1);
        try {
            BDLocator place = new BDLocator(url);
            if (place.isSoundItem()) return new SoundPlayer(place.getSoundId());
            if (place.isPlayListItem()) return new DiscPlayer(place, PlayListFacts.of(place.getPlayListId()));
        } catch (InvalidLocatorException e) {
            // Refused below.
        }
        throw new NoPlayerException("nothing to play at " + url);
    }

    /** The player that has the disc, or null. */
    public static Player presenting() {
        synchronized (Transport.LOCK) {
            return holder;
        }
    }

    /** What the player that has the disc plays, or null. */
    public static BDLocator presented() {
        synchronized (Transport.LOCK) {
            return holder == null ? null : holder.source;
        }
    }

    ControllerErrorEvent cue() {
        if (holder == this) return null;
        if (holder != null) holder.deallocate();
        chooseStreams();
        int item = source.getPlayItemId() > 0 ? source.getPlayItemId() : -1;
        int mark = source.getMarkId() > 0 ? source.getMarkId() : -1;
        boolean placed = position == 0 && (item >= 0 || mark >= 0);
        long time = placed ? -1 : position / 1000000;
        if (facts == null || !Transport.select(source.getPlayListId(), placed ? item : -1, placed ? mark : -1, time)) {
            return new ConnectionErrorEvent(this, "no playlist at " + source);
        }
        holder = this;
        Transport.hold(this);
        return null;
    }

    private void chooseStreams() {
        choose(Transport.AUDIO, source.getPrimaryAudioStreamNumber(), 0, ~0);
        choose(Transport.SUBTITLE, source.getPGTextStreamNumber(), 0, 0xfff);
        choose(Transport.SECONDARY, source.getSecondaryAudioStreamNumber(), 0, 0xff);
        choose(Transport.SECONDARY, source.getSecondaryVideoStreamNumber(), 8, 0xff00);
    }

    private static void choose(int register, int stream, int shift, int mask) {
        if (stream > 0) Transport.setRegister(register, stream << shift, mask);
    }

    void begin() {
        Transport.play();
        if (getRate() != 1) Transport.rate(getRate());
    }

    void halt() {
        position = now();
        free();
    }

    void free() {
        if (holder != this) return;
        holder = null;
        Transport.close();
    }

    long now() {
        return holder == this ? Transport.time() * 1000000 : position;
    }

    void moveTo(long nanoseconds) {
        if (holder == this) Transport.seek(-1, -1, nanoseconds / 1000000);
        else position = nanoseconds;
    }

    boolean changeRate(float wanted) {
        return Transport.rate(wanted);
    }

    public Time getDuration() {
        PlayListFacts known = facts;
        return known == null ? DURATION_UNKNOWN : new Time(known.duration * 1000000);
    }

    PlayListFacts facts() {
        return facts;
    }

    BDLocator source() {
        return source;
    }

    boolean hasDisc() {
        return holder == this;
    }

    /** The play item under way, or the one playback will begin with. */
    int playItem() {
        synchronized (Transport.LOCK) {
            return holder == this ? Transport.register(Transport.PLAY_ITEM) : Math.max(0, source.getPlayItemId());
        }
    }

    void select(BDLocator place) throws InvalidPlayListException {
        PlayListFacts chosen = PlayListFacts.of(place.getPlayListId());
        if (chosen == null) throw new InvalidPlayListException("no playlist at " + place);
        synchronized (Transport.LOCK) {
            if (getState() == Started) throw new ClockStartedError("playing");
            if (holder == this && position == 0 && place.toExternalForm().equals(source.toExternalForm())) return;
            boolean cued = getState() == Prefetched;
            if (holder == this) holder = null;
            source = place;
            facts = chosen;
            position = 0;
            if (cued && cue() != null) throw new InvalidPlayListException("cannot open " + place);
        }
    }

    void skip(int item, int mark) {
        synchronized (Transport.LOCK) {
            if (holder == this) {
                Transport.seek(item, mark, -1);
                return;
            }
            position = 0;
            try {
                source = new BDLocator(source.getDiscId(), source.getTitleNumber(), source.getPlayListId(), item, mark,
                    source.getComponentTags());
            } catch (InvalidLocatorException e) {
                throw new IllegalArgumentException(e.toString());
            }
        }
    }

    public Locator[] getServiceContentLocators() {
        return new Locator[] {source};
    }

    public boolean statusEvent(int event, int value) {
        synchronized (Transport.LOCK) {
            if (holder != this || isClosed()) return false;
            switch (event) {
                case PLAY_ITEM:
                    playback.itemReached(value);
                    operations.changed();
                    subtitles.itemReached();
                    selection.changed();
                    break;
                case MARK:
                    playback.markReached(value);
                    break;
                case END:
                    if (value == source.getPlayListId()) finish();
                    break;
                case RATE:
                    rateChanged(value / RATE_UNIT);
                    break;
                case ANGLE:
                    angle.changed(value);
                    break;
                case AUDIO:
                    selection.changed();
                    break;
                case SUBTITLE:
                    subtitles.changed(value);
                    selection.changed();
                    break;
                case SECONDARY:
                    secondary.changed(value);
                    selection.changed();
                    break;
                case MASKED:
                    operations.refused(value);
                    break;
                default:
            }
            return true;
        }
    }

    /** Starting again plays it again, from wherever the application moves it to in between. */
    private void finish() {
        if (getState() != Started) return;
        position = getDuration().getNanoseconds();
        ended();
        position = 0;
        holder = null;
    }
}
