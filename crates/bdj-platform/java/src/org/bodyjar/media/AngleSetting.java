package org.bodyjar.media;

import org.bluray.media.AngleChangeEvent;
import org.bluray.media.AngleChangeListener;
import org.bluray.media.AngleControl;
import org.bluray.media.InvalidAngleException;

/** Which angle shows. */
final class AngleSetting extends PlayerControl implements AngleControl {
    private static final int HIGHEST = 9;

    private final DiscPlayer player;
    private final Listeners listeners = new Listeners();

    AngleSetting(DiscPlayer player) {
        this.player = player;
    }

    public int getCurrentAngle() {
        return Transport.register(Transport.ANGLE);
    }

    public int getAvailableAngles() {
        PlayListFacts facts = player.facts();
        return facts == null ? -1 : Math.max(1, facts.angles);
    }

    public void selectDefaultAngle() {
        Transport.angle(1);
    }

    public void selectAngle(int angle) throws InvalidAngleException {
        PlayListFacts facts = player.facts();
        int highest = facts == null || facts.angles == 0 ? HIGHEST : facts.angles;
        if (angle < 1 || angle > highest || !Transport.angle(angle)) throw new InvalidAngleException("angle " + angle);
    }

    public void addAngleChangeListener(AngleChangeListener listener) {
        listeners.add(listener);
    }

    public void removeAngleChangeListener(AngleChangeListener listener) {
        listeners.remove(listener);
    }

    void changed(int angle) {
        listeners.post(new AngleChangeEvent(this, angle));
    }
}
