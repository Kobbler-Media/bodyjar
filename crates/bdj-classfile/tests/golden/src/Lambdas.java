import java.util.*;
import java.util.function.*;
public class Lambdas {
    public static int applyTwice(IntFunction<Integer> f, int x) { return f.apply(f.apply(x)); }
    public List<String> mapNames(Collection<Integer> cs, Function<Integer, String> fn) {
        List<String> out = new ArrayList<>();
        cs.forEach(c -> out.add(fn.apply(c)));
        return out;
    }
    public Supplier<String> ref() { return String::new; }
    public String concat(String a, String b) { return a + b + "!" + 42; }
    public Runnable threadSafe(Runnable r) { return () -> { if (r != null) r.run(); }; }
}
