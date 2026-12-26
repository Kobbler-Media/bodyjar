package org.bodyjar.media;

import java.awt.Component;

/** What every control of a player shares: none has a component of its own. */
public abstract class PlayerControl {
    public Component getControlComponent() {
        return null;
    }
}
