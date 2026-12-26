package exec;

public class Square extends Shape {
    public long area;

    public Square(int legs) {
        super(legs);
        this.area = (long) legs * legs;
    }

    @Override
    public int describe() {
        return (int) (area % 1000);
    }

    public void mutate() {
        this.area += 7;
        this.legs = 3;
    }

    public int both() {
        return (int) (area & 0xff) * 100 + legs;
    }
}