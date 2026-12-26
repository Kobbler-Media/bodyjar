package java.awt;

/** Members of Polygon beyond building and drawing it. */
final class PolygonExt {
    private PolygonExt() {}

    static void reset(Polygon self) {
        self.npoints = 0;
        self.bounds = null;
    }

    static void invalidate(Polygon self) {
        self.bounds = null;
    }

    static Rectangle getBoundingBox(Polygon self) {
        return self.getBounds();
    }

    static boolean inside(Polygon self, int x, int y) {
        return self.contains((double) x, (double) y);
    }

    static boolean contains(Polygon self, Point p) {
        return self.contains(p.x, p.y);
    }

    /** Whether a ray to the left of the point crosses the outline an odd number of times. */
    static boolean contains(Polygon self, double x, double y) {
        boolean inside = false;
        for (int i = 0, j = self.npoints - 1; i < self.npoints; j = i++) {
            double x0 = self.xpoints[j], y0 = self.ypoints[j];
            double x1 = self.xpoints[i], y1 = self.ypoints[i];
            if (y0 > y != y1 > y && x >= x0 + (y - y0) * (x1 - x0) / (y1 - y0)) inside = !inside;
        }
        return inside;
    }

    static boolean contains(Polygon self, double x, double y, double w, double h) {
        return w > 0 && h > 0 && self.contains(x + w / 2, y + h / 2) && !crosses(self, x, y, w, h);
    }

    static boolean intersects(Polygon self, double x, double y, double w, double h) {
        return w > 0 && h > 0 && self.npoints > 0
            && (crosses(self, x, y, w, h) || self.contains(x + w / 2, y + h / 2));
    }

    /** Whether an edge runs through the open rectangle. */
    private static boolean crosses(Polygon self, double x, double y, double w, double h) {
        for (int i = 0, j = self.npoints - 1; i < self.npoints; j = i++) {
            double x0 = self.xpoints[j], y0 = self.ypoints[j];
            double dx = self.xpoints[i] - x0, dy = self.ypoints[i] - y0;
            double[] span = {0, 1};
            if (within(span, x0, dx, x, x + w) && within(span, y0, dy, y, y + h)) return true;
        }
        return false;
    }

    /** Narrows the part of an edge to where one coordinate lies strictly between two limits. */
    private static boolean within(double[] span, double start, double delta, double low, double high) {
        if (delta == 0) return start > low && start < high;
        double a = (low - start) / delta, b = (high - start) / delta;
        span[0] = Math.max(span[0], Math.min(a, b));
        span[1] = Math.min(span[1], Math.max(a, b));
        return span[0] < span[1];
    }
}
