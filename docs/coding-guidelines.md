
All Rust code should be formatted with `cargo fmt` before committing.

All public values and functions should have doc comments. A comment says what the code is for: what it does, and why. It does not name a later step, and it should generally not cover details of how things are done. An algorithm is a short list of steps, and a word is introduced before a later step uses it. Remove a comment once the code says the same thing.

Code should be designed for extensibility, preferably using traits to express commonality across multiple implementations. It should never be necesssry to match on the kind of a `Change`; all decisions should be based on one or more attributes of the change, accesed via the trait methods.

Use existing concepts and types where possible. Do not create a new one that differs from an existing one in minor details only.

Avoid passing a common set of parameters to multiple functions. Define a structure to hold them and pass that.

Use a type alias for a more complex data structure. Alias the owned type, and pass a borrow of that as a parameter.

Functions should be short with minimal nesting. 

A useful pattern for loops is to have a function to act on individual structures, and then have another function with a pluralised name to call the inner function for all items in the list. For example `process_thing(item: Item)` called by `process_things(items: &[Item])`. Name a list for what it holds. Extracting small sections of code into functions allows us to name that code, preferably with a name that explains what the function does (not how).

A test covers the edge cases and boundary conditions, including replacements whose sides have different lengths.

`original_` and `updated_` name the two versions wherever those versions need names, including a change and a span.