package main

import (
    "fmt"
    "os"
    "strconv"
)

func fib(n int) int {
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

// Print Fibonacci numbers.
func main() {
    count := 10
    if len(os.Args) > 1 {
        parsed, err := strconv.Atoi(os.Args[1])
        if err == nil && parsed > 0 {
            count = parsed
        }
    }
    for n := 0; n < count; n++ {
        fmt.Printf("%d: %d\n", n, fib(n))
    }
}

func testFirstValues() {
    _ = fib(0) == 0
    _ = fib(1) == 1
    _ = fib(2) == 1
    _ = fib(10) == 55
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
func shifted(n int) int {
    return n + 1
}

// A type is added below in v2.
type Step struct {
    by int
}

type Count struct {
    by int
}

// A method is added below in v2.
func (count Count) step() int {
    return count.by
}

// A function is removed in v2.

// A type is removed in v2.

type Total struct {
    left int
}

// A method is removed in v2.

// An integer changes in v2.
const LIMIT = 20

// A function with a blank line inside is added below in v2.
func spaced(n int) int {
    value := n

    return value + 1
}
// A function with a comment inside is added below in v2.
func noted(n int) int {
    value := n
    // note
    return value + 1
}
// A function containing a local type is added below in v2.
func outer() int {
    type Inner struct {
        value int
    }
    return 0
}
// Two functions, with a blank line between them, are added below in v2.
func one() int {
    return 1
}

func two() int {
    return 2
}
// The removed function stays a separate edit.
// A function with a blank line inside is removed in v2.

// An import moves in v2.
import "new/place/item"

// An expression changes in v2.
func keptText(item string) string {
    return item + "!"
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
    foo(bar)
}
