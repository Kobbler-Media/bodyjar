package org.havi.ui;

public class HSceneFactory {
    private static final HSceneFactory INSTANCE = new HSceneFactory();

    public static HSceneFactory getInstance() { return INSTANCE; }
    public HScene getDefaultHScene() { return new HScene(); }
}
