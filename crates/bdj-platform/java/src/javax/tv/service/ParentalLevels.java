package javax.tv.service;

/** The player's parental level, 0 to 254. */
public class ParentalLevels implements RatingDimension {
    public static final String dimensionName = "BD_ROM_PARENTAL_LOCK";

    private static final short LEVELS = 255;

    public String getDimensionName() {
        return dimensionName;
    }

    public short getNumberOfLevels() {
        return LEVELS;
    }

    public String[] getRatingLevelDescription(short level) throws SIException {
        if (level < 0 || level >= LEVELS) throw new SIException("no rating level " + level);
        String text = Integer.toString(level);
        return new String[] {text, text};
    }
}
