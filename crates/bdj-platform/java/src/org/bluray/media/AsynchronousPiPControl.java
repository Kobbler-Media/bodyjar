package org.bluray.media;

import javax.media.Time;

public interface AsynchronousPiPControl extends PiPControl {
    void start();

    void stop();

    void pause();

    boolean resume();

    Time getElapsedTime();
}
