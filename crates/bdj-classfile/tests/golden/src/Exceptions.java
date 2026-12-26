public class Exceptions {
    public void throwsDeclared(int x) throws MyException, IllegalStateException {
        if (x < 0) throw new MyException("negative");
        if (x > 100) throw new IllegalStateException("huge");
    }
    public void rethrows() {
        try { throwsDeclared(-1); }
        catch (MyException e) { throw new RuntimeException(e); }
    }
}
