package org.davic.media;

import javax.media.Control;

public interface FreezeControl extends Control {
    void freeze() throws MediaFreezeException;

    void resume() throws MediaFreezeException;
}
