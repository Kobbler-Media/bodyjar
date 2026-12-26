// Prints java.lang.Class behaviour and what javac emits for class constants and getClass().
public class Classy {
    static void row(String label, Object v) {
        System.out.println("jdk/class#" + label + " = " + v);
    }

    public static void main(String[] args) throws Exception {
        row("ldcIdentity", String.class == String.class);
        row("getNameString", String.class.getName());
        row("getNameNested", Nested.class.getName());
        row("getNameArray", int[].class.getName());
        row("getNameRefArray", String[].class.getName());
        row("getNamePrim", Integer.TYPE.getName());
        row("getNameVoid", void.class.getName());
        row("toStringString", String.class.toString());
        row("toStringArray", int[].class.toString());
        row("toStringPrim", Integer.TYPE.toString());
        row("getClassString", "x".getClass());
        row("getClassEqualsLdc", "x".getClass() == String.class);
        row("getClassObject", new Object().getClass());
        row("getClassArray", new int[0].getClass() == int[].class);
        row("getClassArrayName", new int[0].getClass().getName());
        row("getClassRefArrayName", new String[0].getClass().getName());
        row("getClassSubName", new Nested().getClass().getName());
        row("isArrayInt", int[].class.isArray());
        row("isArrayString", String.class.isArray());
        row("isInterfaceRunnable", Runnable.class.isInterface());
        row("isInterfaceString", String.class.isInterface());
        row("isPrimitiveInt", Integer.TYPE.isPrimitive());
        row("isPrimitiveString", String.class.isPrimitive());
        row("forName", Class.forName("java.lang.String") == String.class);
        row("forNameArray", Class.forName("[I") == int[].class);
        row("classIsClass", String.class.getClass() == Class.class);
    }

    static class Nested {}
}