package org.bodyjar.media;

import org.bluray.media.PrimaryAudioControl;
import org.bluray.media.SecondaryAudioControl;

/** Which audio stream plays. */
abstract class AudioSetting extends StreamSetting {
    private final int register;
    private final int mask;

    private AudioSetting(DiscPlayer player, String kind, int register, int mask) {
        super(player, kind);
        this.register = register;
        this.mask = mask;
    }

    static final class Primary extends AudioSetting implements PrimaryAudioControl {
        Primary(DiscPlayer player) {
            super(player, "A1", Transport.AUDIO, ~0);
        }
    }

    static final class Secondary extends AudioSetting implements SecondaryAudioControl {
        Secondary(DiscPlayer player) {
            super(player, "A2", Transport.SECONDARY, 0xff);
        }
    }

    public int getCurrentStreamNumber() {
        return Transport.register(register) & mask;
    }

    void choose(int number) {
        Transport.setRegister(register, number, mask);
    }

    int languageRegister() {
        return Transport.AUDIO_LANGUAGE;
    }
}
