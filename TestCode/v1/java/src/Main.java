public class Main {
    public static int fibonacci(int n) {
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
            System.out.printf("%d: %d%n", n, fibonacci(n));
        }
    }

    public static void testFirstValues() {
        assert fibonacci(0) == 0;
        assert fibonacci(1) == 1;
        assert fibonacci(2) == 1;
        assert fibonacci(10) == 55;
    }

    // One line below is removed in v2.
    // This single line is deleted.

    // One line below is changed in v2.
    // Count from zero.

    // Two lines below are removed in v2.
    // This deleted line is first.
    // This deleted line is second.

    // Two lines are added below in v2.

    // Two lines below are changed in v2.
    // Old first line.
    // Old second line.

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

    // A class is added below in v2.

    // A method is added below in v2.
    static class Count {
        int by = 1;
    }

    // A function is removed in v2.
    static int dropped(int n) {
        return n - 1;
    }

    // A class is removed in v2.
    static class Gone {
        int gone = 2;
    }

    // A method is removed in v2.
    static class Total {
        int left = 0;
        int undo() {
            return this.left;
        }
    }

    // An integer changes in v2.
    static final int LIMIT = 10;

    // A method with a blank line inside is added below in v2.
    // A method with a comment inside is added below in v2.
    // A method containing a local class is added below in v2.
    // Two methods, with a blank line between them, are added below in v2.
    // An annotation and a method are added below in v2.
    // A method with a blank line inside is removed in v2.
    static int gapped(int n) {
        int value = n;

        return value - 1;
    }

    // An import moves in v2.
import old.pkg.Item;

    // An expression changes in v2.
    static String kept(String item) {
        return item;
    }
    // An annotation with an argument and a method are added below in v2.
    // An annotation and a method are removed in v2.
    @retired
    static int retired() {
        return 9;
    }

    static int foo(int n) {
        return n;
    }

    static int bar(int n) {
        return n;
    }

    static void repeated() {
        // One copy of a repeated name changes in v2.
        foo(foo(0));
    }
}
