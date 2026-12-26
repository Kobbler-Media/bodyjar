package exec;

/** Implements Colorable only through the subinterface Colored. */
public class DeepRed extends BlueShape implements Colored {
    public DeepRed(int legs) {
        super(legs);
    }

    @Override
    public int color() {
        return 3;
    }

    @Override
    public int shade() {
        return color() * 5;
    }
}