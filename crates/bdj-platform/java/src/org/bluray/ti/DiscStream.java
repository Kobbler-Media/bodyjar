package org.bluray.ti;

import java.util.Date;
import javax.tv.locator.Locator;
import javax.tv.service.Service;
import javax.tv.service.ServiceInformationType;
import javax.tv.service.navigation.StreamType;
import org.bluray.net.BDLocator;
import org.davic.net.InvalidLocatorException;

/** One stream of a play item. */
public class DiscStream implements TitleComponent {
    private static final CodingType[] CODINGS = {
        CodingType.DOLBY_AC3_AUDIO, CodingType.DOLBY_DIGITAL_PLUS_AUDIO, CodingType.DOLBY_LOSSLESS_AUDIO,
        CodingType.DTS_AUDIO, CodingType.DTS_HD_AUDIO_EXCEPT_XLL, CodingType.DTS_HD_AUDIO_LBR,
        CodingType.DTS_HD_AUDIO_XLL, CodingType.INTERACTIVE_GRAPHICS, CodingType.LPCM_AUDIO,
        CodingType.MPEG2_VIDEO, CodingType.MPEG4_AVC_VIDEO, CodingType.PRESENTATION_GRAPHICS,
        CodingType.SMPTE_VC1_VIDEO, CodingType.TEXT_SUBTITLE,
    };

    private final DiscPlayItem item;
    // The locator tag of the stream's group; IG for menus, which no locator names.
    private final String kind;
    private final int number;
    private final CodingType coding;
    private final String language;
    private final int subPath;

    DiscStream(DiscPlayItem item, String kind, int number, String coding, String language, int subPath) {
        this.item = item;
        this.kind = kind;
        this.number = number;
        this.coding = coding(coding);
        this.language = language;
        this.subPath = subPath;
    }

    private static CodingType coding(String name) {
        for (int i = 0; i < CODINGS.length; i++) {
            if (CODINGS[i].toString().equals(name)) return CODINGS[i];
        }
        return null;
    }

    public String getName() {
        Locator locator = getLocator();
        return locator == null ? null : locator.toExternalForm();
    }

    public String getAssociatedLanguage() {
        return language;
    }

    public StreamType getStreamType() {
        switch (kind.charAt(0)) {
            case 'V': return StreamType.VIDEO;
            case 'A': return StreamType.AUDIO;
            case 'P': return StreamType.SUBTITLES;
            default: return StreamType.DATA;
        }
    }

    public Service getService() {
        return item.getTitle();
    }

    public Locator getLocator() {
        if (kind.equals("IG")) return null;
        try {
            return new BDLocator(null, -1, item.getPlayListId(), item.getPlayItemId(), -1,
                new String[] {kind + ":" + number});
        } catch (InvalidLocatorException e) {
            return null;
        }
    }

    public CodingType getCodingType() {
        return coding;
    }

    public int getStreamNumber() {
        return number;
    }

    public int getSubPathId() {
        return subPath;
    }

    public ServiceInformationType getServiceInformationType() {
        return TitleInformationType.BD_ROM;
    }

    /** The disc does not say when it was made. */
    public Date getUpdateTime() {
        return null;
    }
}
