package java.text;

import java.io.Serializable;
import java.util.Map;
import java.util.Set;

public interface AttributedCharacterIterator extends CharacterIterator {
    class Attribute implements Serializable {
        public static final Attribute LANGUAGE = new Attribute("language");
        public static final Attribute READING = new Attribute("reading");
        public static final Attribute INPUT_METHOD_SEGMENT = new Attribute("input_method_segment");

        private final String name;

        protected Attribute(String name) {
            this.name = name;
        }

        public final boolean equals(Object o) {
            return super.equals(o);
        }

        public final int hashCode() {
            return super.hashCode();
        }

        public String toString() {
            return getClass().getName() + "(" + name + ")";
        }

        protected String getName() {
            return name;
        }
    }

    int getRunStart();

    int getRunStart(Attribute attribute);

    int getRunStart(Set attributes);

    int getRunLimit();

    int getRunLimit(Attribute attribute);

    int getRunLimit(Set attributes);

    Map getAttributes();

    Object getAttribute(Attribute attribute);

    Set getAllAttributeKeys();
}
