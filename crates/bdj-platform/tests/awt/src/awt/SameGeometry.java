package awt;

import java.awt.*;

/** Prints what the geometry and colour classes answer; jdk/SameGeometry.txt holds a real JDK's output. */
public class SameGeometry {
    public static void main(String[] args) {
        run();
    }

    private static void log(String s) {
        System.out.println(s);
    }

    public static void run() {
        double[] at = {-3, 0, 1.5, 4, 9.75, 10, 13};
        Rectangle r = new Rectangle(1, 2, 9, 5);
        Shape[] shapes = {
            r, new Rectangle(4, 4, 0, 3), new Polygon(new int[] {0, 12, 12, 6, 0}, new int[] {0, 0, 10, 3, 10}, 5),
            new Polygon(new int[] {1, 9}, new int[] {1, 9}, 2),
        };
        for (int s = 0; s < shapes.length; s++) {
            StringBuffer in = new StringBuffer("shape " + s + " ");
            for (int i = 0; i < at.length; i++) {
                for (int j = 0; j < at.length; j++) {
                    in.append(shapes[s].contains(at[i], at[j]) ? 'x' : '.');
                    in.append(shapes[s].contains(at[i], at[j], 1.5, 2) ? 'x' : '.');
                    in.append(shapes[s].intersects(at[i], at[j], 2, 2.5) ? 'x' : '.');
                }
            }
            log(in.toString());
        }
        StringBuffer codes = new StringBuffer("outcodes");
        for (int i = 0; i < at.length; i++) codes.append(" " + r.outcode(at[i], at[at.length - 1 - i]));
        log(codes.toString());
        r.add(new Point(20, 1));
        log("" + r + r.getX() + " " + r.getY() + " " + r.getWidth() + " " + r.getHeight());
        r.setRect(1.5, -2.5, 3.2, 4.4);
        log("" + r);
        r.move(3, 4);
        r.resize(5, 6);
        log("" + r);
        Point p = new Point();
        p.setLocation(2.5, -2.5);
        log(p + " " + p.getX() + " " + p.getY());
        Dimension d = new Dimension();
        d.setSize(2.1, 3.0);
        log(d + " " + d.getWidth() + " " + d.getHeight());
        Insets insets = new Insets(1, 2, 3, 4);
        insets.set(5, 6, 7, 8);
        log("" + insets);
        Polygon poly = new Polygon(new int[] {0, 4, 4}, new int[] {0, 0, 4}, 3);
        log(poly.inside(3, 1) + " " + poly.contains(new Point(1, 3)) + " " + poly.getBoundingBox());
        poly.reset();
        poly.invalidate();
        log(poly.npoints + " " + poly.getBounds());
        colours();
    }

    private static void colours() {
        float[] levels = {0, 0.2f, 0.5f, 0.9f, 1};
        StringBuffer rgb = new StringBuffer("hsb");
        for (float hue = -1.25f; hue < 1.3f; hue += 0.15f) {
            for (int i = 1; i < levels.length; i++) {
                rgb.append(" " + Integer.toHexString(Color.HSBtoRGB(hue, levels[i], levels[levels.length - i])));
            }
        }
        log(rgb.toString());
        int[] samples = {0, 0xFFFFFF, 0xFF0000, 0x10FF20, 0x3040F0, 0x808080, 0xC08010, 0x20C0C1};
        for (int i = 0; i < samples.length; i++) {
            int v = samples[i];
            float[] hsb = Color.RGBtoHSB(v >> 16, v >> 8 & 0xFF, v & 0xFF, null);
            log(hsb[0] + " " + hsb[1] + " " + hsb[2] + " " + Color.getHSBColor(hsb[0], hsb[1], hsb[2]));
        }
        System.setProperty("same.colour", "0x102030");
        System.setProperty("same.bad", "red");
        log(Color.getColor("same.colour") + " " + Color.getColor("same.none") + " " + Color.getColor("same.bad", 7)
            + " " + Color.getColor("same.none", Color.pink));
        Color c = new Color(51, 102, 204, 153);
        log(list(c.getRGBComponents(null)) + list(c.getRGBColorComponents(null)) + list(c.getComponents(new float[4]))
            + list(c.getColorComponents(null)));
        log(c.getTransparency() + " " + Color.red.getTransparency() + " " + new Color(0, true).getTransparency());
    }

    private static String list(float[] v) {
        String out = "[";
        for (int i = 0; i < v.length; i++) out += v[i] + " ";
        return out + "]";
    }
}
