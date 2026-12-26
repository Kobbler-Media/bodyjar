package org.dvb.media;

import org.davic.media.SubtitlingLanguageControl;

public interface SubtitlingEventControl extends SubtitlingLanguageControl {
    void addSubtitleListener(SubtitleListener subtitleListener);

    void removeSubtitleListener(SubtitleListener subtitleListener);
}
