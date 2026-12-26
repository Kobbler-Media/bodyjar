public class ControlFlow {
    int ifElse(int x) { if (x > 10) { return x * 2; } else if (x < 0) { return -x; } return 0; }
    int loops(int n) { int s = 0; for (int i = 0; i < n; i++) { s += i; } while (n > 0) { n--; } do { s++; } while (false); return s; }
    int switchInt(int x) { switch (x) { case 1: return 10; case 2: case 3: return 30; default: return -1; } }
    int tryCatch() { int r = 0; try { r = 100 / (2 - 2); } catch (ArithmeticException e) { r = -1; } catch (RuntimeException e) { r = -2; } finally { r += 7; } return r; }
}
