import java.lang.annotation.*;
@Retention(RetentionPolicy.RUNTIME)
@Target({ElementType.TYPE, ElementType.METHOD, ElementType.FIELD, ElementType.PARAMETER})
@interface Marker { String value() default "none"; int count() default 1; Class<?> cls() default String.class; }

@Marker(value = "ann", count = 7, cls = Integer.class)
public class Annotated {
    @Marker(value = "field")
    private int annotatedField;
    @Deprecated
    @Marker(value = "method", count = 2, cls = Annotated.class)
    public void m(@Marker(value = "param") String s) {}
    @Marker(value = "enumarr")
    public void enums() { System.out.print(Color.RED); }
}
