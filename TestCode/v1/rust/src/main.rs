fn fibonacci(n: u32) -> u64 {
    match n {
        0 => 0,
        1 => 1,
        _ => {
            let mut previous = 0u64;
            let mut current = 1u64;
            for _ in 2..=n {
                let next = previous + current;
                previous = current;
                current = next;
            }
            current
        }
    }
}

fn main() {
    let count = std::env::args()
        .nth(1)
        .and_then(|arg| arg.parse::<u32>().ok())
        .unwrap_or(10);

    for n in 0..count {
        println!("{n}: {}", fibonacci(n));
    }
}

#[cfg(test)]
mod tests {
    use super::fibonacci;

    #[test]
    fn first_values() {
        assert_eq!(fibonacci(0), 0);
        assert_eq!(fibonacci(1), 1);
        assert_eq!(fibonacci(2), 1);
        assert_eq!(fibonacci(10), 55);
    }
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

// report.rs also calls the function above.
mod report;

// The next line is indented in v2.
fn kept() {
let value = 1;
}

// The next line gains trailing space in v2.
fn marked() {
    let trailing = 1;
}

// The next line loses its indent in v2.
fn kept_margin() {
    let kept_margin = 1;
}

// A blank line is added below in v2.
// A function is added below in v2.

// A structure is added below in v2.

// A method is added below in v2.
struct Count {
    by: u32,
}

impl Count {
}

// A function is removed in v2.
fn dropped(n: u32) -> u64 {
    n - 1
}

// A structure is removed in v2.
struct Gone {
    gone: u32,
}

// A method is removed in v2.
struct Total {
    left: u32,
}

impl Total {
    fn undo(&self) -> u32 {
        self.left
    }
}

// An integer changes in v2.
const LIMIT: usize = 10;

// A function with a blank line inside is added below in v2.
// A function with a comment inside is added below in v2.
// A function containing another function is added below in v2.
// Two functions, with a blank line between them, are added below in v2.
// An attribute and a function are added below in v2.
// A function with a blank line inside is removed in v2.
fn gapped(n: u32) -> u64 {
    let value = n;

    value - 1
}

// An import moves in v2.
use alpha::path::Item;

// An expression changes in v2.
fn kept() {
    let path = "src/main.rs".to_string();
}
// Stacked attributes and a function are added below in v2.
// An attribute and a function are removed in v2.
#[ignore]
fn retired() {}

fn foo(n: u32) -> u32 {
    n
}

fn bar(n: u32) -> u32 {
    n
}

fn repeated() {
    // One copy of a repeated name changes in v2.
    foo(foo(0));
}
