package exec;

public class BlueShape extends Shape implements Colorable {
    public BlueShape(int legs) {
        super(legs);
    }

    @Override
    public int color() {
        return 2;
    }
}