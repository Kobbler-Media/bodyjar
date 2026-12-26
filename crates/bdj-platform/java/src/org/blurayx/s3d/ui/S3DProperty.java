package org.blurayx.s3d.ui;

public class S3DProperty {
    public static final S3DProperty ONE_PLANE = new S3DProperty("ONE_PLANE");
    public static final S3DProperty TWO_PLANES = new S3DProperty("TWO_PLANES");
    public static final S3DProperty TWOD_OUTPUT = new S3DProperty("TWOD_OUTPUT");

    private final String name;

    protected S3DProperty(String name) {
        if (name == null) throw new NullPointerException("name");
        this.name = name;
    }

    public String toString() {
        return getClass().getName() + "[" + name + "]";
    }
}
