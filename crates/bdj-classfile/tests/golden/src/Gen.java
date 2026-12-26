import java.util.*;
public class Gen<T extends Comparable<T>, U> {
    private T value;
    private Map<String, List<U>> table;
    public Gen(T value) { this.value = value; }
    public T get() { return value; }
    public <V extends Number> List<V> convert(List<? extends V> in) {
        List<V> out = new ArrayList<>();
        for (V v : in) out.add(v);
        return out;
    }
    public static <K, V> Map<K, V> mapOf(K k, V v) { Map<K, V> m = new HashMap<>(); m.put(k, v); return m; }
}
