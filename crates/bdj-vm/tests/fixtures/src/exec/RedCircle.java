package exec;

public class RedCircle extends Circle implements Colorable {
    public RedCircle(int legs) {
        super(legs);
    }

    @Override
    public int color() {
        return 1;
    }

    @Override
    public int paint() {
        return color() + 2;
    }
}