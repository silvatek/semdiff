public class Main {
    public static int fib(int n) {
        if (n == 0) {
            return 0;
        }
        if (n == 1) {
            return 1;
        }
        int previous = 0;
        int current = 1;
        for (int i = 2; i <= n; i++) {
            int nextValue = previous + current;
            previous = current;
            current = nextValue;
        }
        return current;
    }

    // Print Fibonacci numbers.
    public static void main(String[] args) {
        int count = 10;
        if (args.length > 0) {
            try {
                int parsed = Integer.parseInt(args[0]);
                if (parsed > 0) {
                    count = parsed;
                }
            } catch (NumberFormatException ignored) {
                count = 10;
            }
        }
        for (int n = 0; n < count; n++) {
            System.out.printf("%d: %d%n", n, fib(n));
        }
    }

    public static void testFirstValues() {
        assert fib(0) == 0;
        assert fib(1) == 1;
        assert fib(2) == 1;
        assert fib(10) == 55;
    }

    // One line below is removed in v2.

    // One line below is changed in v2.
    // Count from one.

    // Two lines below are removed in v2.

    // Two lines are added below in v2.
    // This added line is first.
    // This added line is second.

    // Two lines below are changed in v2.
    // New first line.
    // New second line.

    // Report.java also calls the method above.

    // The next line is indented in v2.
    static void kept() {
        int value = 1;
    }

    // The next line gains trailing space in v2.
    static int trailing = 1; 

    // The next comment is indented in v2.
        // margin

    // The next line loses its indent in v2.
    static void keptMargin() {
    int keptMargin = 1;
    }

    // A blank line is added below in v2.

    // A function is added below in v2.
    static int shifted(int n) {
        return n + 1;
    }

    // A class is added below in v2.
    static class Step {
        int by = 1;
    }

    // A method is added below in v2.
    static class Count {
        int by = 1;
        int step() {
            return this.by;
        }
    }

    // A function is removed in v2.

    // A class is removed in v2.

    // A method is removed in v2.
    static class Total {
        int left = 0;
    }

    // An integer changes in v2.
    static final int LIMIT = 20;

    // A method with a blank line inside is added below in v2.
    static int spaced(int n) {
        int value = n;

        return value + 1;
    }
    // A method with a comment inside is added below in v2.
    static int noted(int n) {
        int value = n;
        // note
        return value + 1;
    }
    // A method containing a local class is added below in v2.
    static int outer() {
        class Inner {
            int value() {
                return 1;
            }
        }
        return 0;
    }
    // Two methods, with a blank line between them, are added below in v2.
    static int one() {
        return 1;
    }

    static int two() {
        return 2;
    }
    // An annotation and a method are added below in v2.
    @checked
    static int marked() {
        return 1;
    }
    // A method with a blank line inside is removed in v2.

    // An import moves in v2.
import new.place.Item;

    // An expression changes in v2.
    static String kept(String item) {
        return item.trim();
    }
    // An annotation with an argument and a method are added below in v2.
    @wrap(item)
    static int wrapped() {
        return 7;
    }
    // An annotation and a method are removed in v2.

    static int foo(int n) {
        return n;
    }

    static int bar(int n) {
        return n;
    }

    static void repeated() {
        // One copy of a repeated name changes in v2.
        foo(bar(0));
    }
}
