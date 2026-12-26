package javax.media;

import java.awt.Component;

public interface CachingControl extends Control {
    long LENGTH_UNKNOWN = Long.MAX_VALUE;

    boolean isDownloading();

    long getContentLength();

    long getContentProgress();

    Component getProgressBarComponent();

    Component getControlComponent();
}
