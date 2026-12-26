package java.awt;

/** Members of Point, Dimension, Insets and Rectangle. */
final class GeomExt {
    private static final int LEFT = 1, TOP = 2, RIGHT = 4, BOTTOM = 8;

    private GeomExt() {}

    static double getX(Point self) {
        return self.x;
    }

    static double getY(Point self) {
        return self.y;
    }

    static void setLocation(Point self, double x, double y) {
        self.x = (int) Math.floor(x + 0.5);
        self.y = (int) Math.floor(y + 0.5);
    }

    static double getWidth(Dimension self) {
        return self.width;
    }

    static double getHeight(Dimension self) {
        return self.height;
    }

    static void setSize(Dimension self, double width, double height) {
        self.width = (int) Math.ceil(width);
        self.height = (int) Math.ceil(height);
    }

    static void set(Insets self, int top, int left, int bottom, int right) {
        self.top = top;
        self.left = left;
        self.bottom = bottom;
        self.right = right;
    }

    static double getX(Rectangle self) {
        return self.x;
    }

    static double getY(Rectangle self) {
        return self.y;
    }

    static double getWidth(Rectangle self) {
        return self.width;
    }

    static double getHeight(Rectangle self) {
        return self.height;
    }

    static void add(Rectangle self, Point p) {
        self.add(p.x, p.y);
    }

    static void move(Rectangle self, int x, int y) {
        self.setLocation(x, y);
    }

    static void resize(Rectangle self, int width, int height) {
        self.setSize(width, height);
    }

    static int outcode(Rectangle self, double x, double y) {
        int out = 0;
        if (self.width <= 0) out |= LEFT | RIGHT;
        else if (x < self.x) out |= LEFT;
        else if (x > self.x + (double) self.width) out |= RIGHT;
        if (self.height <= 0) out |= TOP | BOTTOM;
        else if (y < self.y) out |= TOP;
        else if (y > self.y + (double) self.height) out |= BOTTOM;
        return out;
    }

    static void setRect(Rectangle self, double x, double y, double width, double height) {
        int left = (int) Math.floor(x), top = (int) Math.floor(y);
        int w = width < 0 ? (int) Math.floor(width) : (int) (Math.ceil(x + width) - left);
        int h = height < 0 ? (int) Math.floor(height) : (int) (Math.ceil(y + height) - top);
        self.setBounds(left, top, w, h);
    }

    static boolean contains(Rectangle self, double x, double y) {
        return x >= self.x && y >= self.y
            && x < self.x + (double) self.width && y < self.y + (double) self.height;
    }

    static boolean contains(Rectangle self, double x, double y, double width, double height) {
        return !self.isEmpty() && width > 0 && height > 0 && x >= self.x && y >= self.y
            && x + width <= self.x + (double) self.width && y + height <= self.y + (double) self.height;
    }

    static boolean intersects(Rectangle self, double x, double y, double width, double height) {
        return !self.isEmpty() && width > 0 && height > 0
            && x + width > self.x && y + height > self.y
            && x < self.x + (double) self.width && y < self.y + (double) self.height;
    }
}
