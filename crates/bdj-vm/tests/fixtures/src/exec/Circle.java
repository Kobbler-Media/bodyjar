package exec;

public class Circle extends Shape {
    private final int tag = 42;

    public Circle(int legs) {
        super(legs);
    }

    @Override
    public int describe() {
        return super.describe() + 1;
    }

    @Override
    public Circle self() {
        return this;
    }

    private int hidden() {
        return 100;
    }

    public int hiddenView() {
        return hidden();
    }

    public int tagView() {
        return tag;
    }
}