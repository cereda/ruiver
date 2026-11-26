# The Quiver language

This document is the reference of the language the interpreter of this repository
implements. It describes the language as it is implemented here; the differences
against the reference implementation are listed in [The porting
notes](porting.md).

## A first program

```quiver
@fsm => {
  start => q0
  accepting => $seq [ q2 ]
  mapping => {
    (q0, a) -> (q0, 0)
    (q0, b) -> (q1, 0)
    (q1, b) -> (q2, 0)
  }
}

(q0, a) -> ($to, $n) => {
  _ => (q0, a) -> ($to, $n + 1)
}

(q0, b) -> ($to, $n) => {
  _ => (q0, b) -> ($to, $n + 1)
}
```

The header declares an automaton with three states, of which `q2` accepts. The rules
rewrite the transitions of the automaton as the run goes: every transition that is taken
has its value incremented by one.

```console
$ quiver-rs run -i program.quiver a a b b
true
```

## The lexical structure

### Comments

A `#` starts a comment, and the comment runs to the end of the line.

```quiver
# The phase that counts the a's.
(q0, a) -> ($to, $n) => { _ => (q0, a) -> ($to, $n + 1) }
```

### Identifiers and keywords

An identifier starts with a letter, or with one of `$`, `@`, `.`, `/` and `%`, and it
continues with letters, digits, `$`, `.`, `_` and `/`. The keywords of the language are
`when`, `each`, `fn`, `true` and `false`, and the primitives spelled with a hyphen are
`transitions-from`, `targets-from`, `symbols-from`, `is-empty`, `clone-automaton` and
`fresh-state`.

The word `epsilon` is reserved: it denotes the internal transition in the symbol position
of a transition, and it is an error everywhere else. The symbol named `epsilon` is
written `"epsilon"`.

### Numbers

A number is a run of digits. The integers of the language are arbitrary-precision, and
the arithmetic of a program is exact.

### Strings

A string is a run of characters between double quotes. It is the way to write a symbol
whose name is not a plain one, such as `"epsilon"` or `"a symbol with spaces"`.

### Operators and punctuation

| Token | Role |
|---|---|
| `=>` | The arrow of a declaration, of a rule and of a clause. |
| `->` | The arrow of a term, used in the mapping of the header. |
| `<-` | The binding of a variable. |
| `,` | The separator of the elements of a pair, of a sequence and of a list. |
| `(` `)` | The grouping of a term and the list of the accepting states. |
| `[` `]` | The sequence of symbols. |
| `{` `}` | The body of a declaration and of a clause. |
| `+` `-` | The arithmetic operators. |
| `_` | The wildcard. |
| `|` | The special sequence `$seq [\| $seq \|]`. |

## The terms

### The symbols and the variables

A symbol is a name: `a`, `q0`, `"a symbol"`. A variable is a name that starts with `$`:
`$x`, `$n`. A variable is bound by a pattern and read by a term.

The wildcard `_` matches anything and binds nothing.

### The pairs and the arrows

A pair is written `(left, right)`, and it is the shape of the terms the interpreter
manipulates the most: the subject of a rule is a pair of pairs.

```quiver
((q0, a), (q1, 0))
```

The arrow `->` builds a pair too, and it is the shape the mapping of the header uses:

```quiver
(q0, a) -> (q1, 0)
```

### The sequences

A sequence is written `[a, b, c]`, and the special form `$seq [a, b]` is the same thing.
The sequence `$seq [\| $seq \|]` denotes the sequence of the sequences: it is the way a
program writes the list of the accepting states of the header.

### The sets

A set holds values without repetitions, and it is built by the set primitives, which are
described [below](#the-sets).

### The arithmetic

The operators `+` and `-` work on integers, and they are left-associative: `a + b + c`
is `(a + b) + c`. An operator applied to a value that is not an integer is an error.

### The bindings

A binding is written `name <- term`, and it binds the name to the value of the term. A
binding is a pattern: it may not appear in a value position.

### The functions

A function is written `fn x, y => body`, and it is applied with the usual notation:
`f(x)`. A function captures the environment of its definition.

### The boolean literals

`true` and `false` are the two boolean values, and they are the values a guard is
expected to produce.

## The programs

A program is a list of declarations: an FSM header, the strategies, the rules and the
`include` directives.

### The FSM header

```quiver
@fsm => {
  start => q0
  accepting => $seq [ q2 ]
  mapping => {
    (q0, a) -> (q0, 0)
    (q0, b) -> (q1, 0)
  }
  strategy => greedy
  input => $seq [ a, b ]
}
```

| Key | Meaning |
|---|---|
| `start` | The initial state of the automaton. |
| `accepting` | The accepting states, as a `$seq` list or as a parenthesised list. |
| `mapping` | The transitions of the automaton, one arrow per entry. |
| `strategy` | The name of the strategy the run consults. |
| `input` | The input the run recognizes when the command line gives none. |

### The strategies

```quiver
strategy greedy repeat max 20 => {
  (q0, a) -> ($to, $n) => { _ => (q0, a) -> ($to, $n + 1) }
}
```

A strategy is a named set of rules with a kind: `first`, `all` or `repeat`. The `repeat`
kind takes an iteration cap, written `max N`. The header names the strategy the run
consults; without a named strategy in the header, the run consults the top-level rules
with the `first` kind.

### The rules

```quiver
(q0, a) -> ($to, $n) when $n < 3 => {
  _ => (q0, a) -> ($to, $n + 1)
}
```

A rule is a pattern, an optional guard and a list of clauses.

### The includes

```quiver
include "common.quiver"
```

The file of an `include` is resolved against the directory of the file that names it.
A file is merged once, even when it is reached through several paths, and a file that
includes itself, directly or not, is an error.

## The automaton

The automaton is a set of states, a set of accepting states, and a function from the
pairs of a state and a symbol to the pairs of a state and a value. The run adapts it:
the rules rewrite the transitions as the automaton runs.

### The epsilon transition

The internal transition is the one taken without consuming a symbol. It is written
`epsilon` in the symbol position of the mapping:

```quiver
(q0, epsilon) -> (q1, 0)
```

The word is reserved, and it may not appear anywhere else: a program that writes it in a
symbol position elsewhere is refused with

```text
epsilon is reserved: it denotes the internal transition; write "epsilon" for the symbol
```

After every symbol the run takes the internal transitions that leave the state it rests
in, until none is left. That closure is the reason the automaton may reach an accepting
state without consuming anything.

### The cycle guard

A program whose internal transitions cycle, and whose rules cannot break the cycle,
never finishes. Such a program is refused before it runs:

```text
Epsilon cycle detected: q0 -> q1 -> q0
```

## The rules and the clauses

### The subject

The subject of a rule is the transition being taken, written as a pair of pairs:

```text
((from, symbol), (to, value))
```

The left half is the key of the transition, and the right half is its target.

### The type compatibility

A rule fires only when the type of its pattern is the type of the subject. A pattern
that holds a symbol matches a symbol, a pattern that holds a pair matches a pair, and a
wildcard or a variable matches a value of any type.

### The guards

A guard is a term that must evaluate to a true value for the rule to fire. A boolean is
read as itself, an integer is true when it is not zero, and a sequence or a set is true
when it is not empty; any other value is true.

### The clauses

The right-hand side of a rule is a list of clauses, and every clause is tried in order
until one of them matches the subject.

| Right-hand side | Effect |
|---|---|
| A term | The clause inserts the transitions the term denotes. |
| `_` | The clause removes the transition the subject denotes. |
| `{ clauses }` | The clause runs the nested clauses against the same subject. |

The left-hand side of a clause is a pattern, and it matches the subject in its own
right: a clause whose left-hand side does not match does nothing.

### The sweep

A clause whose left-hand side is preceded by `each` is a **sweep**: it matches every
transition of the automaton instead of the subject of the rule.

```quiver
(q0, a) -> ($to, $n) => {
  each (q0, %s) -> ($t, $v) => { }
  _ => (q0, a) -> ($to, %s)
}
```

The sweep above matches every transition that leaves `q0`, collects their symbols in the
set `%s`, and stores that set in the value of the `a`-transition.

## The recognition

The run starts at the initial state, takes the internal transitions, and then consumes
the input one symbol at a time, taking the internal transitions again after every
symbol. The input is recognized when it is fully consumed and the automaton rests in an
accepting state.

### The automaton of the session

The rules that fire rewrite the automaton of the run, and the interactive session keeps
the result: a program whose rules change the automaton therefore behaves differently on
the second input it is given than on the first. The inserted transitions stay inserted,
the removed ones stay removed, and the counters carry over.

Reloading the program with `:load` restores the automaton as the program declares it,
and so does the `:reset` command, which forgets the program altogether.

The non-deterministic recognition is the exception: every path works on a copy of the
automaton, so the automaton of the session is left untouched and the second input
behaves like the first.

### The non-deterministic recognition

With `--nondet`, every transition that matches the symbol is followed, and the input is
recognized when any of the paths accepts it. Each path carries its own copy of the
automaton, so the rules of one path do not affect the others.

### The fuel

Every run has a budget of steps, ten thousand by default. When the budget is exhausted,
the run is aborted:

```text
Step budget exhausted after 10000 steps; possible non-termination. Increase --max-steps or check for infinite loops.
```

The `--max-steps` option raises the budget.

### The tracing

The `--trace` option prints the trace of the interpreter on the standard error stream:

```text
trace step state=q0 symbol=a transition=(q0,a)->(q0,0)
trace   rule fired: (q0,a) -> ($x,$n)
trace   remove transition (q0,a)->*
trace   insert transition (q0,a)->(q1,0)
trace   sweep: (q0,$x) on (q0,a)->(q1,0)
```

## The strategies

| Kind | Meaning |
|---|---|
| `first` | The first rule that fires is the only one that fires. |
| `all` | Every rule that fires fires. |
| `repeat` | The rules fire until none of them fires, or the iteration cap is reached. |

The strategy decides how many rules of the program may fire on the same subject.

## The adaptive primitives

| Primitive | Meaning |
|---|---|
| `$state` | The current state, as a symbol. |
| `transitions-from(state)` | The transitions leaving `state`, as a sequence of `(symbol, to)` pairs. |
| `clone-automaton()` | A copy of the current automaton. |
| `emit(expr)` | Prints the value of `expr` on the standard output, and evaluates to it. |

## The generator of fresh states

`fresh-state()` is a **generator**: it evaluates to the name of a state the automaton
does not know yet. The names are `g0`, `g1`, and so on, and the counter never goes back,
so every name is minted once.

The generator is a value and not a pattern, and using it in the pattern of a rule or of
a clause is an error:

```text
fresh-state() is a generator: it mints a new state, so it may not be used as a pattern
```

## The inspection primitives

| Primitive | Meaning |
|---|---|
| `targets-from(state)` | The distinct targets of the transitions leaving `state`. |
| `symbols-from(state)` | The distinct symbols of the transitions leaving `state`. |
| `size(expr)` | The number of elements of the sequence or the set `expr`. |
| `is-empty(expr)` | Whether the sequence or the set `expr` has no elements. |

The order of the elements is the order of the transitions in the automaton, and the
repetitions are dropped.

## The sets

A **set** is a value that holds other values, without repetitions.

| Primitive | Meaning |
|---|---|
| `set(seq)` | The set of the elements of the sequence `seq`. |
| `union(left, right)` | The elements of both sets. |
| `intersection(left, right)` | The elements the two sets have in common. |
| `difference(left, right)` | The elements of the left-hand set that the right-hand set does not have. |
| `contains(set, element)` | Whether the element belongs to the set. |

The set constructor takes a sequence and drops the repetitions; the elements keep the
order they were added in.

### The set variables

A name that starts with `%` denotes a **set variable**. An unbound set variable matches a
set and binds it; a bound one matches the elements of the set it is bound to.

```quiver
(q0, a) -> ($to, %syms) => {
  _ => (q0, %syms) -> (q1, 0)
}
```

With `%syms` bound to the set `{b, c}`, the clause above inserts the transitions
`(q0, b) -> (q1, 0)` and `(q0, c) -> (q1, 0)`.

An insertion whose target state is a set inserts one transition per element of the set,
and an insertion whose symbol and target are both sets inserts their cartesian product.
The transitions that share a key with the inserted ones are removed first, and then the
new ones are inserted.

A removal whose symbol is a set removes every transition under those symbols:

```quiver
(q0, a) -> ($to, %syms) => {
  (q0, %syms) -> ($to, $n) => _
}
```

### The sweep that collects

The set variable of a sweep collects the values it matches, instead of binding one of
them, and the collection is a set. Inside a firing, the set variable is bound to the
values collected so far, and after the sweep it is bound to the whole collection.

## The errors

Every error of the parser and of the loader is reported with the position of the
offending construct:

```text
error: line 3:col 12: Unexpected character '<'
```

The interpreter reports an error, never a panic, for:

- a lexical error (an unexpected character, an unterminated string);
- a syntax error (a missing token, an unknown FSM key, an unknown strategy kind);
- the reserved word `epsilon` in a position where it may not appear;
- the generator `fresh-state()` in a pattern;
- a malformed FSM mapping;
- an arithmetic operation over a value that is not an integer;
- an inspection or a set primitive used on a value of the wrong type;
- a binding in a value position;
- a circular `include`;
- a cycle among the internal transitions that the rules cannot break;
- an exhausted fuel budget.

## The grammar in one block

```ebnf
program        ::= declaration*

declaration    ::= fsm | strategy | rule | include

fsm            ::= '@fsm' '=>' '{' fsm-entry* '}'
fsm-entry      ::= 'start' '=>' symbol
                 | 'accepting' '=>' symbol-list
                 | 'mapping' '=>' '{' arrow* '}'
                 | 'strategy' '=>' symbol
                 | 'input' '=>' symbol-list
symbol-list    ::= '$seq' '[' symbol (',' symbol)* ']'
                 | '(' symbol (',' symbol)* ')'

strategy       ::= 'strategy' symbol ('first' | 'all' | 'repeat') ['max' integer]
                   '=>' '{' rule* '}'

rule           ::= pattern ['when' term] '=>' '{' clause* '}'
clause         ::= pattern '=>' (term | '_' | '{' clause* '}')
                 | 'each' pattern '=>' '{' clause* '}'

include        ::= 'include' string

pattern        ::= term
term           ::= symbol
                 | variable
                 | set-variable
                 | '_'
                 | '(' term ',' term ')'
                 | '$seq' '[' [ atom (',' atom)* ] ']'
                 | '$seq' '[' '|' '$seq' '|' ']'
                 | '[' [ atom (',' atom)* ] ']'
                 | term '->' term
                 | term '+' term
                 | term '-' term
                 | binding
                 | 'fn' identifier (',' identifier)* '=>' term
                 | term '(' term ')'
                 | 'emit' '(' term ')'
                 | '$state'
                 | 'transitions-from' '(' term ')'
                 | 'targets-from' '(' term ')'
                 | 'symbols-from' '(' term ')'
                 | 'is-empty' '(' term ')'
                 | 'size' '(' term ')'
                 | 'set' '(' term ')'
                 | 'union' '(' term ',' term ')'
                 | 'intersection' '(' term ',' term ')'
                 | 'difference' '(' term ',' term ')'
                 | 'contains' '(' term ',' term ')'
                 | 'clone-automaton' '(' ')'
                 | 'fresh-state' '(' ')'
                 | integer

atom           ::= symbol
                 | variable
                 | '_'
                 | integer
                 | '(' term ')'

binding        ::= identifier '<-' term
symbol         ::= identifier | string | 'true' | 'false'
variable       ::= '$' identifier
set-variable   ::= '%' identifier
identifier     ::= letter (letter | digit | '$' | '.' | '_' | '/')*
                 | ('$' | '@' | '.' | '/' | '%') (letter | digit | '$' | '.' | '_' | '/')*
string         ::= '"' character* '"'
```
