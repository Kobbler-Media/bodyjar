package javax.media;

public interface GainControl extends Control {
    void setMute(boolean value);

    boolean getMute();

    float setDB(float value);

    float getDB();

    float setLevel(float value);

    float getLevel();

    void addGainChangeListener(GainChangeListener gainChangeListener);

    void removeGainChangeListener(GainChangeListener gainChangeListener);
}
