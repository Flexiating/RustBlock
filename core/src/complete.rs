//! The names that fit what is being typed: those of the open file, with their types as far as a
//! quick look at the text tells, and the common ones of the language. Nothing is compiled.

use std::collections::HashMap;
use std::ops::Range;

use serde::{Deserialize, Serialize};

use crate::Language;
use crate::headers;
use crate::highlight::{CPP_KEYWORDS, CPP_TYPES, PYTHON_KEYWORDS, PYTHON_TYPES};

/// The switches of Code::Blocks' code completion.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Completion {
    pub on: bool,
    /// The list opens by itself after this many letters.
    pub letters: usize,
    pub case_sensitive: bool,
    /// Ctrl+Space puts the only name that fits in at once.
    pub single: bool,
}

impl Default for Completion {
    fn default() -> Self {
        Self { on: true, letters: 2, case_sensitive: false, single: false }
    }
}

impl Completion {
    pub const LETTERS: std::ops::RangeInclusive<usize> = 1..=9;
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Sort {
    Variable,
    Function,
    Type,
    Macro,
    Keyword,
    /// A library, after `#include <`.
    Header,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Item {
    pub name: String,
    pub sort: Sort,
    /// The type of a variable, or what a function gives, when it is known.
    pub detail: String,
    /// For a function, whether something goes between its brackets.
    pub asks: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Suggestions {
    /// The part of the name that is there already.
    pub range: Range<usize>,
    pub items: Vec<Item>,
    /// After a `.` or `->`.
    pub members: bool,
}

/// More would only have to be drawn.
const MOST: usize = 60;

/// Ends in `(` or `()` when it is a function.
const CPP_NAMES: &str = "abs( accumulate( acos( array asin( atan( atan2( back_inserter( \
    binary_search( bitset ceil( cerr cin copy( cos( count( count_if( cout deque distance( endl \
    equal( exp( fabs( fflush( fill( find( find_if( fixed floor( for_each( freopen( function \
    generate( getchar() getline( greater hypot( ifstream includes( INT_MAX INT_MIN int16_t int32_t \
    int64_t int8_t ios iota( is_sorted( isalnum( isalpha( isdigit( islower( isspace( isupper( \
    istringstream iterator less list LLONG_MAX LLONG_MIN log( log10( log2( lower_bound( make_pair( \
    make_tuple( map max( max_element( memcpy( memset( merge( min( min_element( mt19937 multimap \
    multiset next( next_permutation( nth_element( numeric_limits ofstream ostringstream pair \
    partial_sort( partial_sum( pow( prev( prev_permutation( printf( priority_queue puts( queue \
    reverse( rotate( round( scanf( set set_difference( set_intersection( set_union( setprecision( \
    setw( shuffle( sin( size_t sort( sqrt( stable_sort( stack std stoi( stoll( stod( string \
    stringstream strlen( swap( sync_with_stdio( tan( tie( to_string( tolower( toupper( transform( \
    trunc( tuple uint32_t uint64_t uint8_t unique( unordered_map unordered_multiset unordered_set \
    upper_bound( vector __builtin_clz( __builtin_clzll( __builtin_ctz( __builtin_ctzll( \
    __builtin_popcount( __builtin_popcountll( __gcd( gcd( lcm( chrono";

const PYTHON_NAMES: &str = "abs( all( any( append( bin( bool( chr( defaultdict( deque( dict( \
    divmod( enumerate( filter( float( frozenset( hex( input() int( isinstance( len( list( map( \
    max( min( next( oct( open( ord( pow( print( range( repr( reversed( round( set( sorted( str( \
    sum( super() tuple( type( zip(";

const PYTHON_MEMBERS: &str = "add( append( appendleft( capitalize() clear() copy() count( \
    difference( discard( endswith( extend( find( format( get( index( insert( intersection( \
    isalpha() isdigit() islower() isupper() items() join( keys() lower() lstrip() pop() popleft() \
    remove( replace( reverse() rjust( rstrip() setdefault( sort() split() splitlines() startswith( \
    strip() title() union( update( upper() values() zfill(";

const SEQUENCE: &str = "assign( at( back() begin() clear() empty() end() erase( front() insert( \
    pop_back() push_back( emplace_back( rbegin() rend() resize( size() swap(";
const TREE: &str = "begin() clear() count( empty() end() erase( find( insert( emplace( \
    lower_bound( rbegin() rend() size() swap( upper_bound(";
const HASH: &str = "begin() clear() count( empty() end() erase( find( insert( emplace( reserve( \
    size() swap(";
const STREAM: &str = "clear() close() eof() fail() get( getline( good() ignore() is_open() open( \
    peek() precision( str() tie( unsetf( width(";

/// The members of the containers.
const MEMBERS: &[(&str, &str, &str)] = &[
    ("vector", SEQUENCE, "capacity() data() reserve( shrink_to_fit()"),
    ("deque", SEQUENCE, "emplace_front( pop_front() push_front("),
    ("list", SEQUENCE, "merge( pop_front() push_front( remove( reverse() sort() splice( unique()"),
    ("array", "at( back() begin() data() empty() end() fill( front() size() swap(", ""),
    (
        "string",
        SEQUENCE,
        "append( c_str() compare( find( length() replace( rfind( substr( \
        find_first_of( find_last_of(",
    ),
    ("set", TREE, ""),
    ("multiset", TREE, ""),
    ("map", TREE, "at("),
    ("multimap", TREE, ""),
    ("unordered_set", HASH, ""),
    ("unordered_multiset", HASH, ""),
    ("unordered_map", HASH, "at("),
    ("queue", "back() emplace( empty() front() pop() push( size() swap(", ""),
    ("stack", "emplace( empty() pop() push( size() swap( top()", ""),
    ("priority_queue", "emplace( empty() pop() push( size() swap( top()", ""),
    ("pair", "first second swap(", ""),
    (
        "bitset",
        "all() any() count() flip( none() reset( set( size() test( to_string() to_ullong()",
        "",
    ),
    ("cin", STREAM, ""),
    ("cout", STREAM, ""),
    ("ifstream", STREAM, ""),
    ("ofstream", STREAM, ""),
    ("stringstream", STREAM, ""),
    ("istringstream", STREAM, ""),
    ("ostringstream", STREAM, ""),
];

/// A name, a number, or one other character.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Token<'a> {
    text: &'a str,
    at: usize,
}

impl Token<'_> {
    fn is_name(&self) -> bool {
        self.text.starts_with(|c: char| c.is_alphabetic() || c == '_')
    }
}

fn is_letter(c: char) -> bool {
    c.is_alphanumeric() || c == '_'
}

/// The code in `text`, without comments, strings and `#include` lines.
fn tokens(text: &str, language: Language) -> Vec<Token<'_>> {
    let bytes = text.as_bytes();
    let python = language == Language::Python;
    let mut all = Vec::with_capacity(bytes.len() / 4);
    let mut at = 0;
    let line_end = |at: usize| text[at..].find('\n').map_or(bytes.len(), |i| at + i);
    while at < bytes.len() {
        let rest = &bytes[at..];
        let start = at;
        match rest[0] {
            c if c.is_ascii_whitespace() => at += 1,
            b'#' if python => at = line_end(at),
            b'/' if !python && rest.starts_with(b"//") => at = line_end(at),
            b'/' if !python && rest.starts_with(b"/*") => {
                at = text[at + 2..].find("*/").map_or(bytes.len(), |i| at + i + 4);
            }
            b'#' if text[at + 1..].trim_start_matches([' ', '\t']).starts_with("include") => {
                at = line_end(at);
            }
            quote @ (b'"' | b'\'') => {
                let triple = [quote; 3];
                if python && rest.starts_with(&triple) {
                    let end = std::str::from_utf8(&triple).unwrap_or("");
                    at = text[at + 3..].find(end).map_or(bytes.len(), |i| at + i + 6);
                    continue;
                }
                let raw = all.last().is_some_and(|last: &Token| {
                    !python && last.text == "R" && last.at + 1 == at && quote == b'"'
                });
                if raw && let Some(open) = text[at..].find('(') {
                    let end = format!("){}\"", &text[at + 1..at + open]);
                    all.pop();
                    at = text[at..].find(&end).map_or(bytes.len(), |i| at + i + end.len());
                    continue;
                }
                at += 1;
                while at < bytes.len() && bytes[at] != quote && bytes[at] != b'\n' {
                    at += if bytes[at] == b'\\' { 2 } else { 1 };
                }
                at = (at + 1).min(bytes.len());
                while !text.is_char_boundary(at) {
                    at += 1;
                }
            }
            c if c.is_ascii_alphanumeric() || c == b'_' || c >= 0x80 => {
                let number = c.is_ascii_digit();
                let end = text[at..]
                    .find(|c: char| !is_letter(c) && !(number && (c == '.' || c == '\'')))
                    .map_or(bytes.len(), |i| at + i);
                at = if end == at {
                    at + text[at..].chars().next().map_or(1, char::len_utf8)
                } else {
                    end
                };
                all.push(Token { text: &text[start..at], at: start });
            }
            _ => {
                at += 1;
                all.push(Token { text: &text[start..at], at: start });
            }
        }
    }
    all
}

/// Words that never start a declaration.
const NOT_TYPES: &[&str] = &[
    "break",
    "case",
    "cin",
    "continue",
    "cout",
    "default",
    "delete",
    "do",
    "else",
    "for",
    "friend",
    "goto",
    "if",
    "namespace",
    "new",
    "operator",
    "private",
    "protected",
    "public",
    "return",
    "switch",
    "template",
    "throw",
    "typedef",
    "using",
    "while",
];
const QUALIFIERS: &[&str] = &[
    "class",
    "const",
    "constexpr",
    "enum",
    "extern",
    "inline",
    "mutable",
    "register",
    "static",
    "std",
    "struct",
    "typename",
    "virtual",
    "volatile",
];
const NUMBERS: &[&str] =
    &["bool", "char", "double", "float", "int", "long", "short", "signed", "unsigned", "void"];

/// What an expression is.
#[derive(Clone, Copy, Debug)]
enum Kind<'t> {
    Named(&'t [Token<'t>]),
    /// What a `map` holds.
    Pair(&'t [Token<'t>], &'t [Token<'t>]),
}

struct Code<'t> {
    all: &'t [Token<'t>],
    text: &'t str,
}

impl<'t> Code<'t> {
    fn is(&self, at: usize, text: &str) -> bool {
        self.all.get(at).is_some_and(|token| token.text == text)
    }

    /// The token after the bracket that closes the one at `at`.
    fn past(&self, at: usize, open: &str, close: &str) -> Option<usize> {
        let mut depth = 0;
        for (i, token) in self.all[at..].iter().enumerate() {
            if token.text == open {
                depth += 1;
            } else if token.text == close {
                depth -= 1;
                if depth == 0 {
                    return Some(at + i + 1);
                }
            } else if open == "<" && matches!(token.text, ";" | "{" | "}") {
                return None;
            }
        }
        None
    }

    /// Where the bracket that closes at `at` opens.
    fn opening(&self, at: usize) -> Option<usize> {
        let (open, close) = match self.all[at].text {
            ")" => ("(", ")"),
            "]" => ("[", "]"),
            ">" => ("<", ">"),
            _ => return None,
        };
        let mut depth = 0;
        for i in (0..=at).rev() {
            if self.all[i].text == close {
                depth += 1;
            } else if self.all[i].text == open {
                depth -= 1;
                if depth == 0 {
                    return Some(i);
                }
            } else if matches!(self.all[i].text, ";" | "{" | "}") {
                return None;
            }
        }
        None
    }

    /// The type that starts at `at`, with what comes before its name.
    fn type_at(&self, mut at: usize) -> Option<Range<usize>> {
        while let Some(token) = self.all.get(at) {
            if !QUALIFIERS.contains(&token.text) && token.text != ":" {
                break;
            }
            at += 1;
        }
        let start = at;
        if NUMBERS.contains(&self.all.get(at)?.text) {
            while self.all.get(at).is_some_and(|token| NUMBERS.contains(&token.text)) {
                at += 1;
            }
            return Some(start..at);
        }
        if !self.all[at].is_name() || NOT_TYPES.contains(&self.all[at].text) {
            return None;
        }
        at += 1;
        while self.is(at, ":") && self.is(at + 1, ":") {
            at += 3;
        }
        if self.is(at, "<") {
            at = self.past(at, "<", ">")?;
        }
        (at <= self.all.len()).then_some(start..at)
    }

    /// The type of the name at `at`, when it is declared there.
    fn declared(&self, at: usize) -> Option<&'t [Token<'t>]> {
        // Back to where the statement starts, or the parameter.
        let mut start = at;
        let mut comma = None;
        let mut parameter = false;
        while start > 0 && at - start < 400 {
            match self.all[start - 1].text {
                ";" | "{" | "}" => break,
                "(" => {
                    parameter = true;
                    break;
                }
                "[" => return None,
                ")" | "]" => start = self.opening(start - 1)?,
                ">" => start = self.opening(start - 1).unwrap_or(start - 1),
                "," => {
                    comma = comma.or(Some(start));
                    start -= 1;
                }
                ":" if start < 2 || self.all[start - 2].text != ":" => break,
                ":" => start -= 2,
                "#" => return None,
                _ => start -= 1,
            }
        }
        if parameter && let Some(comma) = comma {
            start = comma;
        }
        let found = self.type_at(start)?;
        let mut name = found.end;
        while matches!(self.all.get(name).map(|token| token.text), Some("*" | "&" | "const")) {
            name += 1;
        }
        // The name itself, or a later one of the same declaration.
        let later = || {
            let mut before = at;
            while before > name && matches!(self.all[before - 1].text, "*" | "&") {
                before -= 1;
            }
            !parameter
                && before > name
                && self.all[before - 1].text == ","
                && self.all[name].is_name()
        };
        (name == at || (name < at && later())).then(|| &self.all[found])
    }

    /// `typedef`, `using` and `#define` replaced by what they stand for.
    fn plain(&self, kind: Kind<'t>) -> Kind<'t> {
        let mut kind = kind;
        for _ in 0..5 {
            let Kind::Named([token]) = kind else { break };
            let other = (1..self.all.len()).filter(|i| self.all[*i].text == token.text);
            let mut other = other.filter_map(|i| {
                if self.is(i - 1, "using") && self.is(i + 1, "=") {
                    return self.type_at(i + 2);
                }
                if self.is(i - 1, "define") {
                    let found = self.type_at(i + 1)?;
                    let gap = &self.text[self.all[i].at..self.all[found.start].at];
                    return (!gap.contains('\n')).then_some(found);
                }
                let start = (i.saturating_sub(60)..i).rev().find(|j| self.is(*j, "typedef"))?;
                let found = self.type_at(start + 1)?;
                (found.end == i).then_some(found)
            });
            let Some(found) = other.next() else { break };
            kind = Kind::Named(&self.all[found]);
        }
        kind
    }

    /// The parts between `<` and `>`.
    fn arguments(&self, of: &'t [Token<'t>]) -> Vec<&'t [Token<'t>]> {
        let Some(open) = of.iter().position(|token| token.text == "<") else { return Vec::new() };
        let inner = &of[open + 1..of.len().saturating_sub(1).max(open + 1)];
        let mut depth = 0;
        inner
            .split(|token| {
                match token.text {
                    "<" | "(" => depth += 1,
                    ">" | ")" => depth -= 1,
                    _ => {}
                }
                depth == 0 && token.text == ","
            })
            .collect()
    }

    /// The last part of a name such as `std::vector<int>`.
    fn name_of(of: &[Token<'t>]) -> &'t str {
        let end = of.iter().position(|token| token.text == "<").unwrap_or(of.len());
        of[..end].last().map_or("", |token| token.text)
    }

    /// What a loop over `kind` gives.
    fn element(&self, kind: Kind<'t>) -> Option<Kind<'t>> {
        let Kind::Named(of) = self.plain(kind) else { return None };
        let parts = self.arguments(of);
        match Self::name_of(of) {
            "map" | "multimap" | "unordered_map" => Some(Kind::Pair(parts.first()?, parts.get(1)?)),
            _ => parts.first().map(|part| Kind::Named(part)),
        }
    }

    /// What `[ ]` gives.
    fn indexed(&self, kind: Kind<'t>) -> Option<Kind<'t>> {
        match self.element(kind)? {
            Kind::Pair(_, value) => Some(Kind::Named(value)),
            kind => Some(kind),
        }
    }

    /// The type of the member `name` of `kind`.
    fn member(&self, kind: Kind<'t>, name: &str) -> Option<Kind<'t>> {
        let kind = self.plain(kind);
        let of = match kind {
            Kind::Pair(first, second) => {
                return Some(Kind::Named(if name == "first" { first } else { second }));
            }
            Kind::Named(of) => of,
        };
        match name {
            "first" => return self.arguments(of).first().map(|part| Kind::Named(part)),
            "second" => return self.arguments(of).get(1).map(|part| Kind::Named(part)),
            _ => {}
        }
        if MEMBERS.iter().any(|(name, ..)| *name == Self::name_of(of)) {
            return match name {
                "at" => self.indexed(kind),
                "front" | "back" | "top" | "begin" | "end" | "rbegin" | "rend" | "find"
                | "lower_bound" | "upper_bound" => self.element(kind),
                "substr" => Some(kind),
                _ => None,
            };
        }
        let body = self.body(Self::name_of(of))?;
        let at = self.fields(body).into_iter().find(|at| self.all[*at].text == name)?;
        self.declared(at).map(Kind::Named)
    }

    /// What stands between the brackets of `struct name { }`.
    fn body(&self, name: &str) -> Option<Range<usize>> {
        let at = (1..self.all.len()).find(|at| {
            self.all[*at].text == name
                && matches!(self.all[at - 1].text, "struct" | "class" | "union")
                && self.all[at + 1..]
                    .iter()
                    .find(|token| matches!(token.text, "{" | ";" | "(" | ")"))
                    .is_some_and(|token| token.text == "{")
        })?;
        let open = at + self.all[at..].iter().position(|token| token.text == "{")?;
        let end = self.past(open, "{", "}").map_or(self.all.len(), |end| end - 1);
        Some(open + 1..end)
    }

    /// The names that are declared directly in `body`.
    fn fields(&self, body: Range<usize>) -> Vec<usize> {
        let mut depth = 0;
        let mut found = Vec::new();
        for at in body {
            match self.all[at].text {
                "{" | "(" => depth += 1,
                "}" | ")" => depth -= 1,
                _ if depth == 0
                    && self.all[at].is_name()
                    && !self.is(at + 1, "<")
                    && self.declared(at).is_some() =>
                {
                    found.push(at);
                }
                _ => {}
            }
        }
        found
    }

    /// What the expression before token `end` is, such as `a[i].b` or `f(x)`.
    fn expression(&self, end: usize, depth: usize) -> Option<Kind<'t>> {
        let mut at = end;
        let mut indices = 0;
        let mut call = false;
        while at > 0 && matches!(self.all[at - 1].text, "]" | ")") {
            let index = self.all[at - 1].text == "]";
            at = self.opening(at - 1)?;
            if index {
                indices += 1;
            } else {
                call = true;
            }
        }
        if at == 0 || depth > 8 {
            return None;
        }
        at -= 1;
        let name = self.all[at];
        if call && !name.is_name() {
            // Only brackets around something, such as `(*it)`.
            let mut inner = at + 1;
            while matches!(self.all.get(inner + 1)?.text, "*" | "&") {
                inner += 1;
            }
            let close = self.past(at + 1, "(", ")")? - 1;
            return (inner > at + 1 && close > inner + 1)
                .then(|| self.expression(close, depth + 1))
                .flatten();
        }
        if !name.is_name() {
            return None;
        }
        let owner = if at > 0 && self.is(at - 1, ".") {
            Some(at - 1)
        } else if at > 1 && self.is(at - 1, ">") && self.is(at - 2, "-") {
            Some(at - 2)
        } else {
            None
        };
        let mut kind = match owner {
            Some(owner) => self.member(self.expression(owner, depth + 1)?, name.text)?,
            None => {
                if matches!(name.text, "cin" | "cout") {
                    return Some(Kind::Named(&self.all[at..=at]));
                }
                let earlier = (0..at).rev().filter(|i| self.all[*i].text == name.text);
                let (declared, found) =
                    earlier.filter_map(|i| Some((i, self.declared(i)?))).next()?;
                let mut next = declared + 1;
                while indices > 0 && self.is(next, "[") {
                    next = self.past(next, "[", "]")?;
                    indices -= 1;
                }
                if found.len() == 1 && found[0].text == "auto" {
                    self.guess(declared + 1, depth)?
                } else {
                    Kind::Named(found)
                }
            }
        };
        for _ in 0..indices {
            kind = self.indexed(kind)?;
        }
        Some(kind)
    }

    /// What `auto` is, from the `= …` or `: …` at `at`.
    fn guess(&self, at: usize, depth: usize) -> Option<Kind<'t>> {
        let mut round = 0;
        // Up to the end of the statement, or to the bracket that closes the `for`.
        let ends = |token: &Token| {
            match token.text {
                "(" => round += 1,
                ")" => round -= 1,
                _ => {}
            }
            round < 0 || round == 0 && matches!(token.text, ";" | "{" | ",")
        };
        let end = self.all[at..].iter().position(ends).map_or(self.all.len(), |i| at + i);
        if self.is(at, ":") {
            return self.element(self.expression(end, depth + 1)?);
        }
        self.is(at, "=").then(|| self.expression(end, depth + 1)).flatten()
    }

    fn shown(&self, of: &[Token]) -> String {
        match (of.first(), of.last()) {
            (Some(first), Some(last)) => {
                let all = &self.text[first.at..last.at + last.text.len()];
                all.split_whitespace().collect::<Vec<_>>().join(" ")
            }
            _ => String::new(),
        }
    }

    /// What the name at `at` says about itself.
    fn item(&self, at: usize) -> Item {
        let mut item = Item {
            name: self.all[at].text.into(),
            sort: Sort::Variable,
            detail: String::new(),
            asks: false,
        };
        let before = at.checked_sub(1).map_or("", |before| self.all[before].text);
        match before {
            "struct" | "class" | "union" | "enum" | "typename" | "using" => {
                item.sort = Sort::Type;
                return item;
            }
            "define" => {
                item.sort = Sort::Macro;
                return item;
            }
            _ => {}
        }
        let declared = self.declared(at);
        if self.is(at + 1, "(") {
            item.sort = Sort::Function;
            item.asks = !self.is(at + 2, ")");
        }
        if before == "def" {
            item.sort = Sort::Function;
        }
        if let Some(of) = declared {
            item.detail = self.shown(of);
            // `vector<int> a(n)` is no function, and `int f(int x)` is one.
            let inner = self.type_at(at + 2).map(|found| found.end);
            let parameters = inner.is_some_and(|end| {
                self.all.get(end).is_some_and(|t| t.is_name() || matches!(t.text, "&" | "*"))
            });
            if item.sort == Sort::Function && item.asks && !parameters {
                item.sort = Sort::Variable;
                item.asks = false;
            }
        }
        item
    }
}

/// From the lists above.
fn known(name: &str, sort: Sort) -> Item {
    let bare = name.trim_end_matches(['(', ')']);
    let function = bare.len() < name.len();
    let sort = if function { Sort::Function } else { sort };
    Item { name: bare.into(), sort, detail: String::new(), asks: name.ends_with('(') }
}

fn members_of(name: &str) -> Option<Vec<Item>> {
    let (_, some, more) = MEMBERS.iter().find(|(of, ..)| *of == name)?;
    let all = some.split_whitespace().chain(more.split_whitespace());
    Some(all.map(|name| known(name, Sort::Variable)).collect())
}

/// The names for the word that ends at `at`. `asked` is when the student wants to see them, however
/// short the word is. The caller has made sure that `at` is not in a comment or a string.
pub fn suggest(
    text: &str,
    at: usize,
    language: Language,
    asked: bool,
    settings: &Completion,
) -> Option<Suggestions> {
    if language == Language::Other || !(settings.on || asked) {
        return None;
    }
    if language == Language::Cpp && headers::start(text, at).is_some() {
        return headers::suggest(text, at);
    }
    let start = text[..at]
        .rfind(|c| !is_letter(c))
        .map_or(0, |i| i + text[i..].chars().next().map_or(1, char::len_utf8));
    let typed = &text[start..at];
    if typed.starts_with(|c: char| c.is_numeric()) {
        return None;
    }
    let lead = &text[..start];
    let arrow = language == Language::Cpp && lead.ends_with("->");
    let number = || {
        let before = lead[..lead.len() - 1].rsplit(|c| !is_letter(c)).next().unwrap_or("");
        before.starts_with(|c: char| c.is_ascii_digit())
    };
    let members = arrow || lead.ends_with('.') && !number();
    if !asked && !members && typed.chars().count() < settings.letters {
        return None;
    }
    let all = tokens(text, language);
    let code = Code { all: &all, text };
    // The token that starts at or after the word.
    let here = all.partition_point(|token| token.at < start);
    let mut found: Vec<Item> = if members {
        let owner = here.saturating_sub(if arrow { 2 } else { 1 });
        member_names(&code, owner, here, language)
    } else {
        names(&code, here, typed, language)
    };

    let folded = typed.to_lowercase();
    let fits = |name: &str| {
        name.starts_with(typed)
            || !settings.case_sensitive && name.to_lowercase().starts_with(&folded)
    };
    found.retain(|item| fits(&item.name));
    // The order in `found` stays among those that fit as well.
    found.sort_by_key(|item| (item.name != typed, !item.name.starts_with(typed)));
    found.truncate(MOST);
    let only_itself = found.iter().all(|item| item.name == typed);
    (!only_itself).then_some(Suggestions { range: start..at, items: found, members })
}

/// The names of the file, the ones last used before the cursor first, and those of the language.
fn names(code: &Code, here: usize, typed: &str, language: Language) -> Vec<Item> {
    let (keywords, types, library) = match language {
        Language::Python => (PYTHON_KEYWORDS, PYTHON_TYPES, PYTHON_NAMES),
        _ => (CPP_KEYWORDS, CPP_TYPES, CPP_NAMES),
    };
    let first = typed.chars().next().map(|c| c.to_lowercase().to_string());
    let may = |name: &str| {
        first.as_ref().is_none_or(|first| {
            name.chars().next().is_some_and(|c| c.to_lowercase().to_string() == *first)
        })
    };
    let mut place: HashMap<&str, usize> = HashMap::new();
    let mut found: Vec<Item> = Vec::new();
    let before = (0..here).rev();
    for at in before.chain(here + 1..code.all.len()) {
        let token = code.all[at];
        if !token.is_name()
            || !may(token.text)
            || keywords.contains(&token.text)
            || types.contains(&token.text)
            || at > 0 && matches!(code.all[at - 1].text, "#" | ".")
        {
            continue;
        }
        match place.get(token.text) {
            Some(&known) if !found[known].detail.is_empty() => {}
            Some(&known) => {
                // Where it is declared says more than where it is used.
                let item = code.item(at);
                if !item.detail.is_empty() || matches!(item.sort, Sort::Type | Sort::Macro) {
                    found[known] = item;
                }
            }
            None => {
                place.insert(token.text, found.len());
                found.push(code.item(at));
            }
        }
    }
    let mut more: Vec<Item> = keywords.iter().map(|name| known(name, Sort::Keyword)).collect();
    more.extend(types.iter().map(|name| known(name, Sort::Type)));
    more.extend(library.split_whitespace().map(|name| known(name, Sort::Type)));
    more.retain(|item| may(&item.name));
    more.sort_by(|a, b| a.name.cmp(&b.name).then(b.asks.cmp(&a.asks)));
    more.dedup_by(|a, b| a.name == b.name);
    // What a name of the library is, the library knows better than one use of it.
    for item in more {
        match place.get(item.name.as_str()) {
            Some(&at) if found[at].detail.is_empty() => found[at] = item,
            Some(_) => {}
            None => found.push(item),
        }
    }
    found
}

fn member_names(code: &Code, owner: usize, here: usize, language: Language) -> Vec<Item> {
    let mut found = Vec::new();
    if language == Language::Cpp {
        match code.expression(owner, 0).map(|kind| code.plain(kind)) {
            Some(Kind::Pair(first, second)) => {
                found = vec![known("first", Sort::Variable), known("second", Sort::Variable)];
                found[0].detail = code.shown(first);
                found[1].detail = code.shown(second);
                return found;
            }
            Some(Kind::Named(of)) => {
                let name = Code::name_of(of);
                if let Some(mut all) = members_of(name) {
                    if name == "pair" {
                        for (item, of) in all.iter_mut().zip(code.arguments(of)) {
                            item.detail = code.shown(of);
                        }
                    }
                    return all;
                }
                if let Some(body) = code.body(name) {
                    return code.fields(body).into_iter().map(|at| code.item(at)).collect();
                }
                if NUMBERS.contains(&of[0].text) {
                    return found;
                }
            }
            None => {}
        }
        // Not known what it is: everything that is a member of something in this file.
        for at in 1..code.all.len() {
            if matches!(code.all[at - 1].text, "struct" | "class")
                && let Some(body) = code.body(code.all[at].text)
            {
                found.extend(code.fields(body).into_iter().map(|at| code.item(at)));
            }
        }
        found.extend([known("first", Sort::Variable), known("second", Sort::Variable)]);
    }
    for at in 1..code.all.len() {
        let before = code.all[at - 1].text;
        let after = before == "." || before == ">" && at > 1 && code.is(at - 2, "-");
        if at != here && after && code.all[at].is_name() {
            let mut item = code.item(at);
            item.detail.clear();
            found.push(item);
        }
    }
    if language == Language::Python {
        found.extend(PYTHON_MEMBERS.split_whitespace().map(|name| known(name, Sort::Variable)));
    }
    let mut seen = std::collections::HashSet::new();
    found.retain(|item| seen.insert(item.name.clone()));
    found
}

#[cfg(test)]
mod tests {
    use super::*;

    /// `|` is the cursor.
    fn at(shown: &str, language: Language, asked: bool) -> Option<Suggestions> {
        let at = shown.find('|').unwrap();
        suggest(&shown.replacen('|', "", 1), at, language, asked, &Completion::default())
    }

    fn cpp(shown: &str) -> Vec<String> {
        let all = at(shown, Language::Cpp, false).map_or(Vec::new(), |found| found.items);
        all.into_iter().map(|item| item.name).collect()
    }

    #[track_caller]
    fn first(shown: &str, names: &[&str]) {
        let all = cpp(shown);
        assert_eq!(all.iter().take(names.len()).collect::<Vec<_>>(), names, "{all:?}");
    }

    #[track_caller]
    fn has(shown: &str, name: &str) {
        let all = cpp(shown);
        assert!(all.iter().any(|item| item == name), "{all:?}");
    }

    #[test]
    fn names_of_the_file_come_first() {
        first("int answer, animal; animal = 1; an|", &["animal", "answer"]);
        // Also what is only below, and without looking at capitals.
        first("int ma|\nint MAXN, maze;", &["maze"]);
        has("int ma|\nint MAXN, maze;", "MAXN");
        has("vec|", "vector");
        has("whi|", "while");
        // Comments, strings, what is included, and the word itself don't count.
        let text = "#include <zzinclude>\n// zzcomment\n\"zzstring\" R\"(zzraw\")\" zz|";
        assert_eq!(cpp(text), Vec::<String>::new());
        assert_eq!(cpp("int a|"), Vec::<String>::new());
        assert_eq!(cpp("12an| int answer;"), Vec::<String>::new());
        assert!(at("int answer; a|", Language::Cpp, true).is_some());
        assert_eq!(at("abc ab|", Language::Other, true), None);
    }

    #[test]
    fn what_a_name_is() {
        let item = |text: &str, name: &str| {
            let all = at(text, Language::Cpp, true).unwrap().items;
            let item = all.into_iter().find(|item| item.name == name).unwrap();
            (item.sort, item.detail, item.asks)
        };
        let text = "#define MAXN 5\nstruct Node { int v; };\nlong long solve(int n, Node *root) {\n\
            vector<pair<int, int>> edges(n), more; const int &total = 1; go(); }\n\
            void go() {} int main() { solve(1); |";
        assert_eq!(item(text, "MAXN").0, Sort::Macro);
        assert_eq!(item(text, "Node").0, Sort::Type);
        assert_eq!(item(text, "solve"), (Sort::Function, "long long".into(), true));
        assert_eq!(item(text, "go"), (Sort::Function, "void".into(), false));
        assert_eq!(item(text, "root"), (Sort::Variable, "Node".into(), false));
        let edges = "vector<pair<int, int>>".to_string();
        assert_eq!(item(text, "edges"), (Sort::Variable, edges.clone(), false));
        assert_eq!(item(text, "more"), (Sort::Variable, edges, false));
        assert_eq!(item(text, "total"), (Sort::Variable, "int".into(), false));
        assert_eq!(item("sort(a, b); so|", "sort"), (Sort::Function, String::new(), true));
    }

    #[test]
    fn members() {
        let types = "typedef pair<int, string> pis;\nusing vi = vector<int>;\n#define ll long long\n\
            struct Edge { int to; vector<pis> list; void add(int x) { int no; } };\n\
            vector<Edge> g[10]; map<string, vi> m; Edge one, *two; pis p; set<pis> s;\n";
        let with = |code: &str| format!("{types}int main() {{ {code}");
        first(&with("one.|"), &["to", "list", "add"]);
        assert_eq!(cpp(&with("one.|")).len(), 3);
        first(&with("two->|"), &["to"]);
        has(&with("g[1].pu|"), "push_back");
        first(&with("g[1][0].|"), &["to"]);
        has(&with("m[\"a\"].pu|"), "push_back");
        first(&with("p.|"), &["first", "second"]);
        has(&with("p.second.|"), "substr");
        has(&with("g[1][0].list.back().second.|"), "substr");
        first(&with("for (auto &x : m) x.|"), &["first", "second"]);
        has(&with("for (auto &x : m) x.second.|"), "push_back");
        first(&with("auto it = s.begin(); it->|"), &["first", "second"]);
        first(&with("auto it = s.begin(); (*it).|"), &["first", "second"]);
        has(&with("cin.|"), "tie");
        // Not known: all members that the file has.
        has(&with("what().|"), "list");
        assert_eq!(cpp(&with("ll x; x.|")), Vec::<String>::new());
        assert_eq!(cpp("a = 1.|"), Vec::<String>::new());
    }

    #[test]
    fn python() {
        let names = |shown: &str| -> Vec<String> {
            let all = at(shown, Language::Python, false).map_or(Vec::new(), |found| found.items);
            all.into_iter().map(|item| item.name).collect()
        };
        let text = "def solve(numbers):\n    # nothing\n    s = '''nn'''\n    return nu|";
        assert_eq!(names(text), ["numbers"]);
        assert_eq!(names("def solve(a): pass\nso|"), ["solve", "sorted"]);
        assert!(names("a.app|").contains(&"append".to_string()));
    }

    #[test]
    fn any_text_is_fine() {
        let text = "struct A { vector<A<> a[ ; \"\\é 'ế' /* R\"( } ) ] > :: -> . , auto x = ( : é";
        for (i, _) in text.char_indices() {
            for asked in [false, true] {
                suggest(&text[..i], i, Language::Cpp, asked, &Completion::default());
                suggest(text, i, Language::Cpp, asked, &Completion::default());
                suggest(&text[i..], text.len() - i, Language::Cpp, asked, &Completion::default());
                suggest(text, i, Language::Python, asked, &Completion::default());
            }
        }
    }
}
