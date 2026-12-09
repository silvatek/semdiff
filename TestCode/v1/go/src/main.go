package main

import (
    "fmt"
    "os"
    "strconv"
)

func fibonacci(n int) int {
    if n == 0 {
        return 0
    }
    if n == 1 {
        return 1
    }
    previous := 0
    current := 1
    for i := 2; i <= n; i++ {
        nextValue := previous + current
        previous = current
        current = nextValue
    }
    return current
}

func main() {
    count := 10
    if len(os.Args) > 1 {
        parsed, err := strconv.Atoi(os.Args[1])
        if err == nil && parsed > 0 {
            count = parsed
        }
    }
    for n := 0; n < count; n++ {
        fmt.Printf("%d: %d\n", n, fibonacci(n))
    }
}

func testFirstValues() {
    _ = fibonacci(0) == 0
    _ = fibonacci(1) == 1
    _ = fibonacci(2) == 1
    _ = fibonacci(10) == 55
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

// report.go also calls the function above.

// The next line is indented in v2.
func kept() {
value := 1
}

// The next line gains trailing space in v2.
const trailing = 1

// The next comment is indented in v2.
// margin

// The next line loses its indent in v2.
func keptMargin() {
    keptMargin := 1
}

// A blank line is added below in v2.
// A function is added below in v2.

// A type is added below in v2.

type Count struct {
    by int
}

// A method is added below in v2.

// A function is removed in v2.
func dropped(n int) int {
    return n - 1
}

// A type is removed in v2.
type Gone struct {
    gone int
}

type Total struct {
    left int
}

// A method is removed in v2.
func (total Total) undo() int {
    return total.left
}

// An integer changes in v2.
const LIMIT = 10

// A function with a blank line inside is added below in v2.
// A function with a comment inside is added below in v2.
// A function containing a local type is added below in v2.
// Two functions, with a blank line between them, are added below in v2.
// The removed function stays a separate edit.
// A function with a blank line inside is removed in v2.
func gapped(n int) int {
    value := n

    return value - 1
}

// An import moves in v2.
import "old/pkg/item"

// An expression changes in v2.
func keptText(item string) string {
    return item
}

type caller func(caller) int

func foo(value caller) int {
    return 0
}

func bar(value caller) int {
    return 0
}

func repeated() {
    // One copy of a repeated name changes in v2.
    foo(foo)
}
