package exec;

public interface Colored extends Colorable {
    default int shade() {
        return color() + 3;
    }
}