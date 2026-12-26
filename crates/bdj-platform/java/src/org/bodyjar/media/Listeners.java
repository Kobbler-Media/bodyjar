package org.bodyjar.media;

import java.util.EventObject;
import java.util.Vector;
import javax.media.ControllerEvent;
import javax.media.ControllerListener;
import javax.media.GainChangeEvent;
import javax.media.GainChangeListener;
import javax.tv.media.MediaSelectEvent;
import javax.tv.media.MediaSelectListener;
import org.bluray.media.AngleChangeEvent;
import org.bluray.media.AngleChangeListener;
import org.bluray.media.PanningChangeEvent;
import org.bluray.media.PanningChangeListener;
import org.bluray.media.PiPStatusEvent;
import org.bluray.media.PiPStatusListener;
import org.bluray.media.PlaybackListener;
import org.bluray.media.PlaybackMarkEvent;
import org.bluray.media.PlaybackPlayItemEvent;
import org.bluray.media.UOMaskTableChangedEvent;
import org.bluray.media.UOMaskTableListener;
import org.bluray.media.UOMaskedEvent;
import org.dvb.media.SubtitleListener;
import org.dvb.media.VideoFormatEvent;
import org.dvb.media.VideoFormatListener;
import org.bodyjar.AppContext;
import org.bodyjar.Callback;

/** Listeners, each called on the media queue of the application that added it. */
final class Listeners {
    private final Vector entries = new Vector();

    private static final class Entry {
        final Object listener;
        final AppContext application = AppContext.current();

        Entry(Object listener) {
            this.listener = listener;
        }
    }

    private static final class Call extends Callback {
        private final Object listener;
        private final EventObject event;

        Call(Object listener, EventObject event) {
            this.listener = listener;
            this.event = event;
        }

        protected void call() {
            deliver(listener, event);
        }
    }

    void add(Object listener) {
        if (listener == null) return;
        synchronized (entries) {
            if (find(listener) < 0) entries.addElement(new Entry(listener));
        }
    }

    void remove(Object listener) {
        synchronized (entries) {
            int at = find(listener);
            if (at >= 0) entries.removeElementAt(at);
        }
    }

    private int find(Object listener) {
        for (int i = 0; i < entries.size(); i++) {
            if (((Entry) entries.elementAt(i)).listener == listener) return i;
        }
        return -1;
    }

    void post(EventObject event) {
        Object[] all;
        synchronized (entries) {
            all = entries.toArray();
        }
        for (int i = 0; i < all.length; i++) {
            Entry entry = (Entry) all[i];
            Call call = new Call(entry.listener, event);
            if (entry.application == null) call.run();
            else entry.application.postMedia(call);
        }
    }

    private static void deliver(Object to, EventObject event) {
        if (event instanceof ControllerEvent) ((ControllerListener) to).controllerUpdate((ControllerEvent) event);
        else if (event instanceof PlaybackMarkEvent) ((PlaybackListener) to).markReached((PlaybackMarkEvent) event);
        else if (event instanceof PlaybackPlayItemEvent) ((PlaybackListener) to).playItemReached((PlaybackPlayItemEvent) event);
        else if (event instanceof AngleChangeEvent) ((AngleChangeListener) to).angleChange((AngleChangeEvent) event);
        else if (event instanceof MediaSelectEvent) ((MediaSelectListener) to).selectionComplete((MediaSelectEvent) event);
        else if (event instanceof GainChangeEvent) ((GainChangeListener) to).gainChange((GainChangeEvent) event);
        else if (event instanceof PiPStatusEvent) ((PiPStatusListener) to).piPStatusChange((PiPStatusEvent) event);
        else if (event instanceof PanningChangeEvent) ((PanningChangeListener) to).panningChange((PanningChangeEvent) event);
        else if (event instanceof UOMaskedEvent) ((UOMaskTableListener) to).receiveUOMaskedEvent((UOMaskedEvent) event);
        else if (event instanceof UOMaskTableChangedEvent) ((UOMaskTableListener) to).receiveUOMaskTableChangedEvent((UOMaskTableChangedEvent) event);
        else if (event instanceof VideoFormatEvent) ((VideoFormatListener) to).receiveVideoFormatEvent((VideoFormatEvent) event);
        else ((SubtitleListener) to).subtitleStatusChanged(event);
    }
}
