use nom::{
    IResult, Parser,
    branch::alt,
    bytes::streaming::{is_not, tag, take, take_while, take_while1},
    character::{char, streaming::one_of},
    combinator::{cond, iterator, map, map_opt},
    multi::{fold, many},
    sequence::{delimited, preceded},
};

#[derive(Debug)]
pub enum Token {
    Quote(String),
    String(String),
    Identifier(String),
    Kwarg(String),
    ScopeStart(char),
    ScopeEnd(char),
    Comment(String),
    Newline,
}

// @ is technically a quote char *and* an ident char, but behaves best if only ident
// # is technically not a quote char, but is treated similarly in language extensions
const QUOTE_CHARS: [char; 4] = [',', '\'', '`', '#'];
const SCOPE_START_CHARS: &str = "([{";
const SCOPE_END_CHARS: &str = ")]}";

fn parse_newline(s: &str) -> IResult<&str, Token> {
    tag("\n")(s).map(|v| (v.0, Token::Newline))
}

fn parse_skribe_newline(s: &str) -> IResult<&str, Token> {
    let trimable_whitespace = |c: char| c.is_whitespace() && c != '\n';
    delimited(
        take_while(trimable_whitespace),
        parse_newline,
        take_while(trimable_whitespace),
    )
    .parse(s)
}

fn parse_skribe_fragment(s: &str) -> IResult<&str, Token> {
    take_while1(|c: char| c != ']' && c != '\n')
        .parse(s)
        .map(|v| (v.0, Token::String(v.1.to_string())))
}

fn parse_skribe(s: &str) -> IResult<&str, Vec<Token>> {
    delimited(
        char('['),
        many(0.., alt([parse_skribe_newline, parse_skribe_fragment])),
        char(']'),
    )
    .parse(s)
    .map(|v: (&str, Vec<Token>)| {
        let mut out = Vec::new();
        out.push(Token::ScopeStart('['));
        out.extend(v.1);
        out.push(Token::ScopeEnd(']'));
        (v.0, out)
    })
}

fn parse_scope_start(s: &str) -> IResult<&str, Token> {
    one_of(SCOPE_START_CHARS)(s).map(|v| (v.0, Token::ScopeStart(v.1)))
}

fn parse_scope_end(s: &str) -> IResult<&str, Token> {
    one_of(SCOPE_END_CHARS)(s).map(|v| (v.0, Token::ScopeEnd(v.1)))
}

fn valid_ident_char(c: char) -> bool {
    // While many dialects have specific characters permitted in identifiers and contents,
    // it is easier to just assume if we don't already handle the particular character,
    // it can safely be considered an name/constant
    !c.is_whitespace()
        && !QUOTE_CHARS.contains(&c)
        && !SCOPE_END_CHARS.contains(&c.to_string())
        && !SCOPE_START_CHARS.contains(&c.to_string())
}

fn parse_ident(s: &str) -> IResult<&str, Token> {
    take_while1(valid_ident_char)(s).map(|v| (v.0, Token::Identifier(v.1.to_owned())))
}

fn parse_kwarg(s: &str) -> IResult<&str, Token> {
    preceded(tag("#:"), take_while1(valid_ident_char))
        .parse(s)
        .map(|v| (v.0, Token::Kwarg(format!("#:{}", v.1))))
}

fn parse_quote(s: &str) -> IResult<&str, Token> {
    take_while1(|c: char| QUOTE_CHARS.contains(&c))(s).map(|v| (v.0, Token::Quote(v.1.to_owned())))
}

fn parse_line_comment(s: &str) -> IResult<&str, Token> {
    preceded(char(';'), take_while(|c: char| c != '\n'))
        .parse(s)
        .map(|v| (v.0, Token::Comment(format!(";{}", v.1))))
}

enum StringFragment {
    Literal(String),
    EscapedChar(char),
}

fn parse_string_fragment(s: &str) -> IResult<&str, StringFragment> {
    alt((
        map(is_not("\\\""), |v: &str| {
            StringFragment::Literal(v.to_owned())
        }),
        map(preceded(tag("\\"), take(1usize)), |v: &str| {
            StringFragment::EscapedChar(v.chars().next().unwrap())
        }),
    ))
    .parse(s)
}

fn parse_string(s: &str) -> IResult<&str, Token> {
    let build_string = fold(
        0..,
        parse_string_fragment,
        String::new,
        |mut string, fragment| {
            match fragment {
                StringFragment::Literal(s) => {
                    string.push_str(&s);
                }
                StringFragment::EscapedChar(s) => {
                    string.push('\\');
                    string.push(s);
                }
            }
            string
        },
    );
    delimited(char('"'), build_string, char('"'))
        .parse(s)
        .map(|v| (v.0, Token::String(format!("\"{}\"", v.1))))
}

fn fail(_: &str) -> IResult<&str, Token> {
    unreachable!();
}

fn parse_token<'a>(
    config: &'a crate::FormatConfig,
) -> impl Fn(&'a str) -> IResult<&'a str, Vec<Token>> {
    move |s: &str| {
        // Typical one-token parsers
        preceded(
            take_while(|c: char| c.is_whitespace() && c != '\n'),
            alt((
                map_opt(cond(config.skribe, parse_skribe), |x| x),
                alt((
                    parse_newline,
                    parse_line_comment,
                    parse_scope_start,
                    parse_scope_end,
                    map_opt(cond(config.indent_kwargs, parse_kwarg), |x| x),
                    parse_quote,
                    parse_string,
                    parse_ident,
                    // If none of the earlier parsers match,
                    // panic instead of looping
                    fail,
                ))
                .map(|v| vec![v]),
            )),
        )
        .parse(s)
    }
}

pub fn parse(src: &str, config: &crate::FormatConfig) -> Result<Vec<Token>, String> {
    Ok(iterator(src, parse_token(config))
        .collect::<Vec<Vec<Token>>>()
        .into_iter()
        .fold(Vec::new(), |mut acc, item| {
            acc.extend(item);
            acc
        }))
}
