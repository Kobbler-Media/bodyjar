package exec;

public class Shape {
    protected int legs;

    public Shape(int legs) {
        this.legs = legs;
    }

    public int describe() {
        return legs;
    }

    public Shape self() {
        return this;
    }
}