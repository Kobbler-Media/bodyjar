import java.lang.annotation.*;
import java.util.*;
@Retention(RetentionPolicy.RUNTIME)
@Target({ElementType.TYPE_USE, ElementType.TYPE_PARAMETER})
@interface TU { String value() default ""; }

public class TypeAnno<@TU K extends List<@TU String>> {
    public @TU List<@TU String> method(@TU Map<String, @TU int[]> p) throws @TU MyException {
        @TU Object o = new @TU ArrayList<>();
        return null;
    }
}
