use crate::{
    RenameMode,
    syntax::{Binding, Local, Syntax, Token},
};
use std::{
    borrow::Cow,
    cmp::Reverse,
    collections::{HashMap, HashSet},
};

const FIRST_CHARACTERS: &[u8] =
    b"abcdefghijklmnopqrstuvwxyzABCDEFGHIJKLMNOPQRSTUVWXYZ_";
const OTHER_CHARACTERS: &[u8] =
    b"abcdefghijklmnopqrstuvwxyzABCDEFGHIJKLMNOPQRSTUVWXYZ_0123456789";

const SHORT_KEYWORDS: [&str; 9] =
    ["do", "if", "in", "or", "and", "end", "for", "nil", "not"];

/// Renames each local, here with `RenameMode::Shortest`:
///
/// ```lua
/// local a = first()
/// local function b(c)
///   return a + c
/// end
/// ```
pub fn rename(syntax: &mut Syntax<'_>, mode: RenameMode) {
    let names = match mode {
        RenameMode::Shortest => shortest_names(syntax),
        RenameMode::Unique => unique_names(syntax),
    };

    for token in &mut syntax.tokens {
        if let Binding::Local(local) = token.binding {
            token.text = Cow::Owned(names[local].clone());
        }
    }
}

fn unique_names(syntax: &Syntax<'_>) -> Vec<String> {
    let taken: HashSet<&str> = syntax
        .tokens
        .iter()
        .filter(|token| !token.is_comment() && token.local().is_none())
        .flat_map(|token| unique_names_within(&token.text))
        .collect();

    (1..)
        .map(|number: usize| format!("L{number}_"))
        .filter(|name| !taken.contains(&**name))
        .take(syntax.locals.len())
        .collect()
}

fn unique_names_within(text: &str) -> impl Iterator<Item = &str> {
    text.match_indices('L').filter_map(|(start, _)| {
        let rest = text[start + 1..]
            .trim_start_matches(|character: char| character.is_ascii_digit());
        let end = text.len() - rest.len();
        rest.starts_with('_').then(|| &text[start..=end])
    })
}

fn shortest_names(syntax: &Syntax<'_>) -> Vec<String> {
    let choices = choose_names(syntax);
    let names = names_by_choice(syntax, &choices);

    choices
        .into_iter()
        .map(|choice| names[choice].clone())
        .collect()
}

fn choose_names(syntax: &Syntax<'_>) -> Vec<usize> {
    let uses = uses_by_local(syntax);
    let mut choices = Vec::with_capacity(syntax.locals.len());
    let mut used_later: Vec<usize> = Vec::new();

    for (index, local) in syntax.locals.iter().enumerate() {
        let declaration = uses[index].first();
        used_later.retain(|other| uses[*other].last() > declaration);

        let taken = used_later
            .iter()
            .filter(|other| is_used_within(&uses[**other], local))
            .map(|other| choices[*other]);

        choices.push(first_free(taken, used_later.len()));
        used_later.push(index);
    }

    choices
}

fn uses_by_local(syntax: &Syntax<'_>) -> Vec<Vec<usize>> {
    let mut uses = vec![Vec::new(); syntax.locals.len()];

    for token in &syntax.tokens {
        if let Binding::Local(local) = token.binding {
            uses[local].push(token.start);
        }
    }

    uses
}

fn is_used_within(uses: &[usize], local: &Local) -> bool {
    let next = uses.partition_point(|position| *position < local.visible_from);
    uses.get(next)
        .is_some_and(|position| *position < local.visible_until)
}

fn first_free(taken: impl Iterator<Item = usize>, limit: usize) -> usize {
    let mut is_taken = vec![false; limit + 1];

    for choice in taken {
        if let Some(entry) = is_taken.get_mut(choice) {
            *entry = true;
        }
    }

    is_taken
        .iter()
        .position(|is_taken| !is_taken)
        .expect("there are fewer taken names than entries")
}

fn names_by_choice(syntax: &Syntax<'_>, choices: &[usize]) -> Vec<String> {
    let globals: HashSet<&str> = syntax
        .tokens
        .iter()
        .filter(|token| token.binding == Binding::Global)
        .map(|token| &*token.text)
        .collect();

    let mut occurrences: HashMap<usize, usize> = HashMap::new();
    for local in syntax.tokens.iter().filter_map(Token::local) {
        *occurrences.entry(choices[local]).or_default() += 1;
    }

    let mut numbers: Vec<_> = occurrences.into_iter().collect();
    numbers.sort_unstable_by_key(|(choice, count)| (Reverse(*count), *choice));

    let count = choices.iter().max().map_or(0, |highest| highest + 1);
    let mut names = vec![String::new(); count];
    let candidates = (0..).map(generated_name).filter(|name| {
        !SHORT_KEYWORDS.contains(&&**name) && !globals.contains(&**name)
    });

    for ((choice, _), name) in numbers.into_iter().zip(candidates) {
        names[choice] = name;
    }

    names
}

fn generated_name(mut index: usize) -> String {
    let mut name = String::new();
    name.push(FIRST_CHARACTERS[index % FIRST_CHARACTERS.len()] as char);
    index /= FIRST_CHARACTERS.len();

    while index > 0 {
        index -= 1;
        name.push(OTHER_CHARACTERS[index % OTHER_CHARACTERS.len()] as char);
        index /= OTHER_CHARACTERS.len();
    }

    name
}

#[cfg(test)]
mod tests {
    use super::generated_name;
    use std::collections::HashSet;

    #[test]
    fn generated_names_are_unique_and_grow() {
        let names: Vec<_> = (0..10_000).map(generated_name).collect();
        let unique: HashSet<_> = names.iter().collect();

        assert_eq!(unique.len(), names.len());
        assert!(names.is_sorted_by_key(String::len));
        assert_eq!(names[..3], ["a", "b", "c"]);
        assert_eq!(names[53..55], ["aa", "ba"]);
    }
}
