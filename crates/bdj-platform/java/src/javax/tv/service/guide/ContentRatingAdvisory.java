package javax.tv.service.guide;

import javax.tv.service.SIException;

public interface ContentRatingAdvisory {
    String[] getDimensionNames();

    short getRatingLevel(String string) throws SIException;

    String getRatingLevelText(String string) throws SIException;

    String getDisplayText();

    boolean exceeds();
}
