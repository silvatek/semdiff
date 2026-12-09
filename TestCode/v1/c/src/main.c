#include <stdio.h>
#include <stdlib.h>

#include "fib.h"

int fibonacci(int n) {
    int previous;
    int current;
    int i;
    int next_value;

    if (n == 0) {
        return 0;
    }
    if (n == 1) {
        return 1;
    }
    previous = 0;
    current = 1;
    for (i = 2; i <= n; i++) {
        next_value = previous + current;
        previous = current;
        current = next_value;
    }
    return current;
}

int main(int argc, char **argv) {
    int parsed;
    int count;
    int n;

    count = 10;
    if (argc > 1) {
        parsed = atoi(argv[1]);
        if (parsed > 0) {
            count = parsed;
        }
    }
    for (n = 0; n < count; n++) {
        printf("%d: %d\n", n, fibonacci(n));
    }
    return 0;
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

// report.c also calls the function above.

// The next line is indented in v2.
void kept(void) {
int value = 1;
}

// The next line gains trailing space in v2.
int trailing = 1;

// The next comment is indented in v2.
// margin

// The next line loses its indent in v2.
void kept_margin(void) {
    int kept_margin = 1;
}

// A blank line is added below in v2.
// A function is added below in v2.

// A structure is added below in v2.

// A function is removed in v2.
int dropped(int n) {
    return n - 1;
}

// A structure is removed in v2.
struct Gone {
    int gone;
};

// An integer changes in v2.
int limit = 10;

// A function with a blank line inside is added below in v2.
// A function with a comment inside is added below in v2.
// Two functions, with a blank line between them, are added below in v2.
// A function with a blank line inside is removed in v2.
int gapped(int n) {
    int value = n;

    return value - 1;
}
// A static structure is added below in v2.
// An extern structure is removed in v2.
extern struct Away { int away; };
// A structure without a trailing semicolon is added below in v2.
// A function with a trailing semicolon is added below in v2.

int foo(int n) {
    return n;
}

int bar(int n) {
    return n;
}

void repeated(void) {
    // One copy of a repeated name changes in v2.
    foo(foo(0));
}
