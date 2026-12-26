package java.awt;

/** Members of Color: hue, saturation and brightness, components and properties. */
final class ColorExt {
    private ColorExt() {}

    static int HSBtoRGB(float hue, float saturation, float brightness) {
        float h = (hue - (float) Math.floor(hue)) * 6;
        int sector = (int) h;
        float along = h - sector;
        float low = brightness * (1 - saturation);
        float falling = brightness * (1 - saturation * along);
        float rising = brightness * (1 - saturation * (1 - along));
        if (saturation == 0) return rgb(brightness, brightness, brightness);
        switch (sector) {
            case 0: return rgb(brightness, rising, low);
            case 1: return rgb(falling, brightness, low);
            case 2: return rgb(low, brightness, rising);
            case 3: return rgb(low, falling, brightness);
            case 4: return rgb(rising, low, brightness);
            default: return rgb(brightness, low, falling);
        }
    }

    private static int rgb(float r, float g, float b) {
        return 0xFF000000 | level(r) << 16 | level(g) << 8 | level(b);
    }

    private static int level(float v) {
        return (int) (v * 255 + 0.5f);
    }

    static float[] RGBtoHSB(int r, int g, int b, float[] hsb) {
        float[] out = hsb == null ? new float[3] : hsb;
        int max = Math.max(r, Math.max(g, b)), min = Math.min(r, Math.min(g, b));
        float range = max - min;
        float hue = 0;
        if (range != 0) {
            float toRed = (max - r) / range, toGreen = (max - g) / range, toBlue = (max - b) / range;
            if (r == max) hue = toBlue - toGreen;
            else if (g == max) hue = 2 + toRed - toBlue;
            else hue = 4 + toGreen - toRed;
            hue /= 6;
            if (hue < 0) hue += 1;
        }
        out[0] = hue;
        out[1] = max == 0 ? 0 : range / max;
        out[2] = max / 255f;
        return out;
    }

    static Color getHSBColor(float hue, float saturation, float brightness) {
        return new Color(HSBtoRGB(hue, saturation, brightness));
    }

    static Color getColor(String property) {
        return getColor(property, null);
    }

    static Color getColor(String property, int fallback) {
        return getColor(property, new Color(fallback));
    }

    static Color getColor(String property, Color fallback) {
        String value = System.getProperty(property);
        if (value == null) return fallback;
        try {
            return Color.decode(value);
        } catch (NumberFormatException e) {
            return fallback;
        }
    }

    static float[] getRGBColorComponents(Color self, float[] out) {
        float[] c = out == null ? new float[3] : out;
        c[0] = self.getRed() / 255f;
        c[1] = self.getGreen() / 255f;
        c[2] = self.getBlue() / 255f;
        return c;
    }

    static float[] getRGBComponents(Color self, float[] out) {
        float[] c = getRGBColorComponents(self, out == null ? new float[4] : out);
        c[3] = self.getAlpha() / 255f;
        return c;
    }

    static float[] getColorComponents(Color self, float[] out) {
        return getRGBColorComponents(self, out);
    }

    static float[] getComponents(Color self, float[] out) {
        return getRGBComponents(self, out);
    }

    static int getTransparency(Color self) {
        switch (self.getAlpha()) {
            case 255: return Transparency.OPAQUE;
            case 0: return Transparency.BITMASK;
            default: return Transparency.TRANSLUCENT;
        }
    }
}
