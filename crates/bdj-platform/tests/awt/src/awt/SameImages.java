package awt;

import java.awt.*;
import java.awt.image.*;
import java.util.Hashtable;

/** Prints what image classes compute; jdk/SameImages.txt holds a real JDK's output. */
public class SameImages {
    private static int seed = 4711;

    public static void main(String[] args) throws Exception {
        run();
        System.exit(0);
    }

    private static void log(String s) {
        System.out.println(s);
    }

    private static int random() {
        seed = seed * 1103515245 + 12345;
        return seed >>> 8;
    }

    private static int[] noise(int n, int mask, int set) {
        int[] out = new int[n];
        for (int i = 0; i < n; i++) out[i] = random() * 257 & mask | set;
        return out;
    }

    private static String hex(int[] values) {
        StringBuffer out = new StringBuffer();
        for (int i = 0; values != null && i < values.length; i++) out.append(i == 0 ? "" : " ").append(Integer.toHexString(values[i]));
        return out.toString();
    }

    private static String list(float[] values) {
        StringBuffer out = new StringBuffer();
        for (int i = 0; i < values.length; i++) out.append(" " + Math.round(values[i] * 1000));
        return out.toString();
    }

    /** Logs everything a producer sends. */
    private static class Log implements ImageConsumer {
        final boolean pixels;

        Log(boolean pixels) { this.pixels = pixels; }

        public void setDimensions(int w, int h) { log("dimensions " + w + "x" + h); }
        public void setProperties(Hashtable p) { log("properties " + p.get("croprect") + p.get("rescale")); }
        public void setColorModel(ColorModel m) { log("model " + m.getPixelSize()); }
        public void setHints(int hints) { log("hints " + hints); }
        public void imageComplete(int status) { log("complete " + status); }

        public void setPixels(int x, int y, int w, int h, ColorModel m, byte[] p, int off, int scan) {
            int[] out = new int[pixels ? w * h : 0];
            for (int i = 0; i < out.length; i++) out[i] = p[off + i / w * scan + i % w] & 0xFF;
            log("bytes " + x + "," + y + "," + w + "," + h + " " + hex(out));
        }

        public void setPixels(int x, int y, int w, int h, ColorModel m, int[] p, int off, int scan) {
            int[] out = new int[pixels ? w * h : 0];
            for (int i = 0; i < out.length; i++) out[i] = p[off + i / w * scan + i % w];
            log("ints " + x + "," + y + "," + w + "," + h + " " + hex(out));
        }
    }

    public static void run() throws Exception {
        models();
        producers();
        scales();
        grabbers();
        types();
        observers();
        System.out.flush();
    }

    private static void model(String name, ColorModel m, int[] pixels) {
        log(name + " " + m.getPixelSize() + " " + m.getNumComponents() + m.getNumColorComponents() + " " + m.getTransparency()
            + m.hasAlpha() + m.isAlphaPremultiplied() + m.getTransferType() + " " + m.equals(ColorModel.getRGBdefault()));
        for (int i = 0; i < pixels.length; i++) {
            int p = pixels[i];
            int[] c = m.getComponents(p, null, 0);
            Object made = m.getDataElements(m.getRGB(p), null);
            log(" " + Integer.toHexString(p) + " " + Integer.toHexString(m.getRGB(p)) + " " + m.getRed(p) + "," + m.getGreen(p)
                + "," + m.getBlue(p) + "," + m.getAlpha(p) + " " + hex(c) + " " + Integer.toHexString(m.getDataElement(c, 0))
                + " " + (m.getRGB(made) == m.getRGB(p)) + list(m.getNormalizedComponents(c, 0, null, 0)));
        }
    }

    private static void models() {
        int[] some = noise(4, -1, 0);
        model("default", ColorModel.getRGBdefault(), some);
        model("rgb", new DirectColorModel(24, 0xFF0000, 0xFF00, 0xFF), noise(3, 0xFFFFFF, 0));
        model("565", new DirectColorModel(16, 0xF800, 0x7E0, 0x1F), noise(6, 0xFFFF, 0));
        model("bit", new DirectColorModel(16, 0x7C00, 0x3E0, 0x1F, 0x8000), noise(6, 0xFFFF, 0));
        log("" + new DirectColorModel(16, 0xF800, 0x7E0, 0x1F) + ((DirectColorModel) ColorModel.getRGBdefault()).getAlphaMask());
        byte[] r = {0, 10, 20, -1}, g = {0, 100, -56, -1}, b = {0, 90, 33, -1}, a = {-1, 0, 100, -1};
        int[] all = {0, 1, 2, 3};
        model("index", new IndexColorModel(2, 4, r, g, b), all);
        model("clear", new IndexColorModel(2, 4, r, g, b, 1), all);
        model("alpha", new IndexColorModel(8, 4, r, g, b, a), all);
        model("packed", new IndexColorModel(8, 2, new byte[] {9, 1, 2, 3, 4, 5, 6}, 1, false), new int[] {0, 1});
        model("ints", new IndexColorModel(8, 2, new int[] {9, 0xFF112233, 0x445566}, 1, true, -1, 0), new int[] {0, 1});
        IndexColorModel m = new IndexColorModel(8, 4, r, g, b, 2);
        int[] colors = new int[4];
        m.getRGBs(colors);
        log(hex(colors) + " " + m.getMapSize() + m.getTransparentPixel() + m.isValid() + m.isValid(4) + m.isValid(3));
        int[] wanted = noise(12, -1, 0xFF000000);
        StringBuffer out = new StringBuffer();
        for (int i = 0; i < wanted.length; i++) {
            out.append(((byte[]) new IndexColorModel(2, 4, r, g, b).getDataElements(wanted[i], null))[0]);
        }
        log("nearest " + out);
        ColorModel own = new ColorModel(8) {
            public int getRed(int p) { return p; }
            public int getGreen(int p) { return p; }
            public int getBlue(int p) { return 0; }
            public int getAlpha(int p) { return 255; }
        };
        log("own " + Integer.toHexString(own.getRGB(0x7F)) + Integer.toHexString(own.getRGB(new byte[] {5}))
            + own.getPixelSize() + own.getTransferType() + own.getTransparency());
        try {
            own.getComponents(1, null, 0);
        } catch (UnsupportedOperationException e) {
            log("unsupported");
        }
        try {
            new IndexColorModel(17, 4, r, g, b);
        } catch (IllegalArgumentException e) {
            log(e.getMessage());
        }
    }

    private static final IndexColorModel PALETTE =
        new IndexColorModel(8, 3, new byte[] {0, -1, 0}, new byte[] {0, 0, -1}, new byte[] {-1, 0, 0});

    private static void producers() {
        byte[] bytes = {9, 0, 1, 2, 9, 2, 1, 0};
        MemoryImageSource indexed = new MemoryImageSource(3, 2, PALETTE, bytes, 1, 4);
        indexed.startProduction(new Log(true));
        int[] ints = noise(20, -1, 0);
        ImageProducer source = new MemoryImageSource(5, 4, ints, 0, 5);
        new FilteredImageSource(source, new CropImageFilter(1, 1, 3, 9)).startProduction(new Log(true));
        new FilteredImageSource(indexed, new CropImageFilter(-1, 1, 3, 2)).startProduction(new Log(true));
        class Swap extends RGBImageFilter {
            Swap(boolean index) { canFilterIndexColorModel = index; }
            public int filterRGB(int x, int y, int rgb) { return rgb & 0xFF00FF00 | rgb >> 16 & 0xFF | (rgb & 0xFF) << 16 | (x < 0 ? 0 : x); }
        }
        new FilteredImageSource(source, new Swap(false)).startProduction(new Log(true));
        new FilteredImageSource(indexed, new Swap(false)).startProduction(new Log(true));
        new FilteredImageSource(indexed, new Swap(true)).startProduction(new Log(true));

        MemoryImageSource moving = new MemoryImageSource(3, 2, new int[] {1, 2, 3, 4, 5, 6}, 0, 3);
        moving.setAnimated(true);
        Log watcher = new Log(true);
        moving.startProduction(watcher);
        log("consumer " + moving.isConsumer(watcher));
        moving.newPixels(1, 1, 5, 5);
        moving.newPixels(0, 0, 1, 1, false);
        moving.newPixels(9, 9, 1, 1);
        moving.setFullBufferUpdates(true);
        moving.newPixels(1, 1, 1, 1);
        moving.newPixels(new byte[] {0, 1, 2, 2, 1, 0}, PALETTE, 0, 3);
        moving.setAnimated(false);
        log("consumer " + moving.isConsumer(watcher));
        moving.newPixels();
    }

    private static void scales() {
        int[] ints = noise(35, -1, 0);
        ImageProducer source = new MemoryImageSource(7, 5, ints, 0, 7);
        int[][] sizes = {{3, 2}, {14, 5}, {4, 11}, {-1, 3}, {5, -1}, {-1, -1}, {1, 1}};
        for (int i = 0; i < sizes.length; i++) {
            int w = sizes[i][0], h = sizes[i][1];
            new FilteredImageSource(source, new ReplicateScaleFilter(w, h)).startProduction(new Log(true));
            PixelGrabber g = new PixelGrabber(new FilteredImageSource(source, new AreaAveragingScaleFilter(w, h)), 0, 0, -1, -1, null, 0, 0);
            log("average " + grab(g) + " " + hex((int[]) g.getPixels()));
        }
        byte[] bytes = {0, 1, 2, 2, 1, 0};
        new FilteredImageSource(new MemoryImageSource(3, 2, PALETTE, bytes, 0, 3), new ReplicateScaleFilter(2, 3)).startProduction(new Log(true));
        BufferedImage image = new BufferedImage(7, 5, BufferedImage.TYPE_INT_ARGB);
        image.setRGB(0, 0, 7, 5, ints, 0, 7);
        int[] hints = {Image.SCALE_DEFAULT, Image.SCALE_FAST, Image.SCALE_SMOOTH, Image.SCALE_REPLICATE, Image.SCALE_AREA_AVERAGING};
        for (int i = 0; i < hints.length; i++) {
            PixelGrabber g = new PixelGrabber(image.getScaledInstance(4, 3, hints[i]), 0, 0, -1, -1, true);
            // A JDK reports these as finished frames, not as finished images.
            grab(g);
            log("scaled " + hints[i] + " " + g.getWidth() + "x" + g.getHeight() + " " + hex((int[]) g.getPixels()));
        }
        try {
            new ReplicateScaleFilter(0, 4);
        } catch (IllegalArgumentException e) {
            log(e.getMessage());
        }
    }

    private static String grab(PixelGrabber g) {
        try {
            return g.grabPixels() + " " + g.getWidth() + "x" + g.getHeight() + " " + g.getStatus() + " " + g.getColorModel().getPixelSize();
        } catch (InterruptedException e) {
            return "interrupted";
        }
    }

    private static void grabbers() {
        ImageProducer indexed = new MemoryImageSource(3, 2, PALETTE, new byte[] {0, 1, 2, 2, 1, 0}, 0, 3);
        int[] into = new int[12];
        log("part " + grab(new PixelGrabber(indexed, 1, 0, 3, 2, into, 2, 4)) + " " + hex(into));
        PixelGrabber g = new PixelGrabber(indexed, 0, 0, -1, -1, null, 0, 0);
        log("before " + g.getWidth() + g.getStatus() + g.getPixels());
        log("rgb " + grab(g) + " " + hex((int[]) g.getPixels()));
        g = new PixelGrabber(new ImageProducer() {
            public void addConsumer(ImageConsumer c) { c.imageComplete(ImageConsumer.IMAGEERROR); }
            public boolean isConsumer(ImageConsumer c) { return false; }
            public void removeConsumer(ImageConsumer c) {}
            public void startProduction(ImageConsumer c) { addConsumer(c); }
            public void requestTopDownLeftRightResend(ImageConsumer c) {}
        }, 0, 0, -1, -1, null, 0, 0);
        log("error " + grab(g));
        g.abortGrabbing();
        log("aborted " + g.status());
    }

    private static void types() {
        int[] colors = noise(8, -1, 0);
        colors[0] = 0x00FF8000;
        for (int type = BufferedImage.TYPE_INT_RGB; type <= BufferedImage.TYPE_BYTE_INDEXED; type++) {
            boolean grey = type == BufferedImage.TYPE_BYTE_GRAY || type == BufferedImage.TYPE_USHORT_GRAY;
            boolean multiplied = type == BufferedImage.TYPE_INT_ARGB_PRE || type == BufferedImage.TYPE_4BYTE_ABGR_PRE;
            BufferedImage image = new BufferedImage(4, 2, type);
            String blank = Integer.toHexString(image.getRGB(3, 1));
            image.setRGB(0, 0, 4, 2, colors, 0, 4);
            // Multiplied and grey pixels lose precision differently.
            log("type " + type + " " + blank + " " + (grey || multiplied ? "" : hex(image.getRGB(0, 0, 4, 2, null, 0, 4))) + " "
                + image.getTransparency() + image.isAlphaPremultiplied() + image.getMinX() + image.getMinY() + image.getSources()
                + image.getPropertyNames() + (image.getProperty("x") == Image.UndefinedProperty));
            Graphics2D g = image.createGraphics();
            g.setColor(new Color(200, 100, 50));
            g.fillRect(0, 0, 2, 2);
            g.dispose();
            if (!grey && !multiplied) log(" drawn " + hex(image.getRGB(0, 0, 4, 1, null, 0, 4)));
        }
        IndexColorModel four = new IndexColorModel(2, 4, new int[] {0xFF000000, 0xFFFF0000, 0xFF00FF00, 0}, 0, true, -1, 0);
        BufferedImage image = new BufferedImage(4, 2, BufferedImage.TYPE_BYTE_BINARY, four);
        image.setRGB(0, 0, 0xFFEE1010);
        image.setRGB(1, 0, 0x00EE1010);
        log("palette " + hex(image.getRGB(0, 0, 4, 1, null, 0, 4)) + " " + (image.getColorModel() == four) + image.getTransparency()
            + image.getSubimage(0, 0, 2, 1).getType() + image.getAccelerationPriority());
        try {
            new BufferedImage(1, 1, BufferedImage.TYPE_INT_RGB, four);
        } catch (IllegalArgumentException e) {
            log("no palette");
        }
        try {
            new BufferedImage(1, 1, 99);
        } catch (IllegalArgumentException e) {
            log(e.getMessage());
        }
    }

    /** Hears when an image has loaded, or cannot. */
    private static class Ear implements ImageObserver {
        private String heard = "";

        public synchronized boolean imageUpdate(Image i, int flags, int x, int y, int w, int h) {
            if ((flags & (ALLBITS | ERROR)) == 0) return true;
            heard += (flags & ALLBITS) != 0 ? " all " + w + "x" + h : " error";
            notifyAll();
            return false;
        }

        synchronized String listen(long most) throws InterruptedException {
            if (heard.length() == 0) wait(most);
            return heard.length() == 0 ? " nothing" : heard;
        }
    }

    /** What an observer hears that asks once the image has had all the time to load, and then asks again. */
    private static void observe(String name, Image image) throws InterruptedException {
        Toolkit tk = Toolkit.getDefaultToolkit();
        for (int i = 0; i < 50 && (tk.checkImage(image, -1, -1, null) & (ImageObserver.ALLBITS | ImageObserver.ERROR)) == 0; i++) {
            Thread.sleep(10);
        }
        for (int i = 0; i < 2; i++) {
            Ear ear = new Ear();
            boolean ready = tk.prepareImage(image, -1, -1, ear);
            log(name + " " + ready + ear.listen(ready ? 100 : 5000));
        }
    }

    private static final byte[] PNG = {
        -119, 80, 78, 71, 13, 10, 26, 10, 0, 0, 0, 13, 73, 72, 68, 82, 0, 0, 0, 3, 0, 0, 0, 2, 8, 2, 0, 0, 0, 18, 22, -15, 77,
        0, 0, 0, 16, 73, 68, 65, 84, 120, -38, 99, -8, -49, -64, 0, 65, 12, 112, 22, 0, 65, -46, 5, -5, 111, -15, 22, -57, 0, 0, 0, 0, 73, 69, 78, 68, -82, 66, 96, -126,
    };

    private static void observers() throws InterruptedException {
        Toolkit tk = Toolkit.getDefaultToolkit();
        Image loaded = tk.createImage(PNG);
        observe("bytes", loaded);
        loaded.flush();
        observe("flushed", loaded);
        observe("broken", tk.createImage(new byte[] {1, 2, 3}));
        observe("made", tk.createImage(new MemoryImageSource(3, 2, new int[6], 0, 3)));
        BufferedImage buffer = new BufferedImage(3, 2, BufferedImage.TYPE_INT_ARGB);
        observe("scaled", buffer.getScaledInstance(6, 4, Image.SCALE_FAST));
        observe("buffer", buffer);
    }
}
