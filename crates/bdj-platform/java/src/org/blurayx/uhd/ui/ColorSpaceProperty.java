package org.blurayx.uhd.ui;

public class ColorSpaceProperty {
    public static final ColorSpaceProperty BT709 = new ColorSpaceProperty("BT.709");
    public static final ColorSpaceProperty BT2020 = new ColorSpaceProperty("BT.2020");

    private final String name;

    protected ColorSpaceProperty(String name) {
        if (name == null) throw new NullPointerException("name");
        this.name = name;
    }

    public String toString() {
        return getClass().getName() + "[" + name + "]";
    }
}
