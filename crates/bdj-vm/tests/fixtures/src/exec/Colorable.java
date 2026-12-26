package exec;

public interface Colorable {
    int color();

    default int paint() {
        return color() * 10;
    }
}