package java.lang.ref;

public class PhantomReference extends Reference {
    public PhantomReference(Object referent, ReferenceQueue q) {
        super(referent, q);
    }

    public Object get() {
        return null;
    }
}
