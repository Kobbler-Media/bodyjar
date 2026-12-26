package exec;

/** Members reached through a class that nothing has initialized. */
public class Inherit {
    static String log = "";

    static int note(String name) {
        log += name;
        return 5;
    }

    static class Top {
        static int counter = note("Top");
        int field = 1;

        void run() {
        }

        static String help() {
            return "helped";
        }
    }

    interface Root {
        int NOTED = note("Root");

        void act();
    }

    interface Leaf extends Root {
        int OWN = note("Leaf");
    }

    abstract static class Middle extends Top implements Leaf {
        static int own = note("Middle");
    }

    static class Concrete extends Middle {
        public void act() {
            log += "act";
        }
    }

    interface Shape {
        int sides();

        default int corners() {
            return this.sides();
        }
    }

    abstract static class Plain implements Shape {
        int twice() {
            return 2 * this.sides();
        }
    }

    static class Square extends Plain {
        public int sides() {
            return 4;
        }

        int outer() {
            return super.corners() + 1;
        }

        public String toString() {
            return "square";
        }
    }

    static class Orphan extends Gone {
    }

    static class Gone {
    }

    static class Lost implements Missing {
    }

    interface Missing {
    }

    static Middle middle;
    static Leaf leaf;
    static Plain plain;
    static Shape shape;
    static int[] ints;
    static String[] strings;

    static String test(int which) {
        String result;
        try {
            switch (which) {
                case 0:
                    middle.run();
                    result = "ran";
                    break;
                case 1:
                    leaf.act();
                    result = "acted";
                    break;
                case 2:
                    middle.act();
                    result = "acted";
                    break;
                case 3:
                    result = Middle.help();
                    break;
                case 4:
                    result = "" + middle.field;
                    break;
                case 5:
                    middle.field = 2;
                    result = "stored";
                    break;
                case 6:
                    result = "" + Middle.counter;
                    break;
                case 7:
                    Middle.counter = 9;
                    result = "" + Top.counter;
                    break;
                case 8:
                    result = "" + Middle.NOTED;
                    break;
                case 9:
                    result = "" + new Orphan();
                    break;
                case 10:
                    result = "" + new Lost();
                    break;
                case 11:
                    middle = new Concrete();
                    middle.act();
                    middle.run();
                    result = "acted";
                    break;
                case 12:
                    plain = new Square();
                    result = plain.sides() + " " + plain.twice();
                    break;
                case 13:
                    result = "" + plain.sides();
                    break;
                case 14:
                    ints = new int[] {3, 4};
                    int[] copy = ints.clone();
                    ints[0] = 9;
                    result = copy.length + " " + copy[0] + " " + (copy.getClass() == ints.getClass());
                    break;
                case 15:
                    strings = new String[] {"x", "y"};
                    String[][] nested = {strings};
                    result = strings.clone()[1] + nested.clone()[0][0] + (nested.clone()[0] == strings);
                    break;
                case 16:
                    result = "" + ints.clone();
                    break;
                case 17:
                    shape = new Square();
                    result = shape.toString() + shape.equals(shape) + shape.equals(null)
                            + (shape.hashCode() == shape.hashCode()) + shape.getClass().getName();
                    break;
                case 18:
                    result = shape.toString();
                    break;
                case 19:
                    Square square = new Square();
                    plain = square;
                    result = plain.corners() + " " + square.corners() + " " + square.outer();
                    break;
                case 20:
                    result = "" + plain.corners();
                    break;
                default:
                    return null;
            }
        } catch (NullPointerException e) {
            result = "null";
        } catch (NoClassDefFoundError e) {
            result = "no " + e.getMessage();
        }
        return result + " " + log;
    }

    public static void main(String[] args) {
        System.out.println(test(Integer.parseInt(args[0])));
    }
}
