package javax.tv.service;

public interface RatingDimension {
    String getDimensionName();

    short getNumberOfLevels();

    String[] getRatingLevelDescription(short value) throws SIException;
}
