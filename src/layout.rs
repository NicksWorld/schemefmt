use crate::lexer::Token;

fn needs_trailing_space(current: &Token, next: &Token) -> bool {
    if matches!(
        current,
        Token::Quote(_) | Token::ScopeStart(_) | Token::Newline | Token::Comment(_)
    ) {
        return false;
    }

    if matches!(next, Token::ScopeEnd(_) | Token::Newline) {
        return false;
    }

    true
}

#[derive(Default)]
struct ScopeStack {
    inner: Vec<(usize, bool)>,
}

impl ScopeStack {
    fn get(&self) -> usize {
        self.inner.last().map(|v| v.0).unwrap_or(0)
    }
    fn arg_align_searching(&self) -> bool {
        self.inner.last().map(|v| v.1).unwrap_or(false)
    }
    fn set(&mut self, indent: usize) {
        self.inner.last_mut().map(|v| v.0 = indent);
    }
    fn unset_arg_align_searching(&mut self) {
        self.inner.last_mut().map(|v| v.1 = false);
    }
    fn push(&mut self, indent: usize) {
        self.inner.push((indent, true));
    }
    fn pop(&mut self) {
        self.inner.pop();
    }
}

pub fn format(tokens: &[Token], config: &crate::FormatConfig) -> String {
    let mut out = String::new();
    let mut current_indent = 0;
    let mut currentline = String::new();

    // If a line has encountered non-ScopeEnd tokens yet
    let mut before_non_scope_end = true;
    // If an extra indent should be applied to the next applicable symbol
    // Typically used for kwargs indentation (skips newlines, comments)
    let mut extra_indent_symbol = false;

    let mut indent = ScopeStack::default();
    let mut iter = tokens.iter().peekable();

    while let Some(cur) = iter.next() {
        let next = iter.peek();

        if before_non_scope_end && !matches!(cur, Token::ScopeEnd(_)) {
            before_non_scope_end = false;
        }

        if extra_indent_symbol && !matches!(cur, Token::Newline | Token::Comment(_)) {
            current_indent += config.indent;
            extra_indent_symbol = false;
        }

        match cur {
            Token::Newline => {
                if !currentline.is_empty() {
                    out.push_str(&" ".repeat(current_indent));
                }
                out.push_str(&currentline);
                out.push('\n');
                currentline.clear();

                // Handle indentation updates
                current_indent = indent.get();
                before_non_scope_end = true;
            }
            Token::Quote(s) => currentline.push_str(s),
            Token::String(s) => currentline.push_str(s),
            Token::Identifier(s) => currentline.push_str(s),
            Token::Kwarg(s) => {
                currentline.push_str(s);
                if config.indent_kwargs
                    && let Some(Token::Newline | Token::Comment(_)) = next
                {
                    extra_indent_symbol = true;
                }
            }
            Token::ScopeStart(c) => {
                // Argument alignment special-case, as lower check cannot take affect
                if indent.arg_align_searching() {
                    if currentline.len() <= config.max_indent {
                        indent.set(current_indent + currentline.len());
                    }
                }

                let base_indent = current_indent;
                if config.skribe && *c == '[' {
                    indent.push(base_indent + currentline.len() + config.skribe_indent);
                    indent.unset_arg_align_searching();
                } else {
                    indent.push(base_indent + config.indent);
                }
                currentline.push(*c);
            }
            Token::ScopeEnd(c) => {
                currentline.push(*c);
                indent.pop();
                if before_non_scope_end {
                    // De-indent current line if only scope-ends have been
                    // encountered thus far.
                    current_indent = indent.get();
                }
            }
            Token::Comment(s) => currentline.push_str(s),
        }

        if let Some(n) = next {
            if needs_trailing_space(cur, n) {
                currentline.push(' ');
            }
        }

        // Argument alignment indents
        if indent.arg_align_searching()
            && let Some(n) = next
            && !matches!(cur, Token::ScopeStart(_))
        {
            if !matches!(n, Token::Comment(_) | Token::Newline | Token::ScopeEnd(_)) {
                if currentline.len() <= config.max_indent {
                    indent.set(current_indent + currentline.len());
                }
            }
            indent.unset_arg_align_searching();
        }
    }

    // Push final line (if present)
    if !currentline.is_empty() {
        out.push_str(&" ".repeat(current_indent));
        out.push_str(&currentline);
    }

    out
}
