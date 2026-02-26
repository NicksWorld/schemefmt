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

// Stack structure for scope indentation
#[derive(Default)]
struct ScopeStack {
    // (indent, arg_align)
    // arg_align is a flag, set whilst awaiting a target token
    // for argument alignment
    inner: Vec<(usize, bool)>,
}

impl ScopeStack {
    fn get(&self) -> usize {
        self.inner.last().map(|v| v.0).unwrap_or(0)
    }
    fn arg_align(&self) -> bool {
        self.inner.last().map(|v| v.1).unwrap_or(false)
    }
    fn set(&mut self, indent: usize) {
        self.inner.last_mut().map(|v| v.0 = indent);
    }
    fn unset_arg_align(&mut self) {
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

    // Current line contents and indentation depth
    let mut current_indent = 0;
    let mut currentline = String::new();

    // If a line has encountered non-ScopeEnd tokens yet
    // Used to determine if indentation should be decreased
    let mut before_non_scope_end = true;

    // If an extra indent should be applied to the next applicable symbol
    // Typically used for kwargs indentation (skips newlines, comments)
    let mut extra_indent_symbol = false;

    let mut indent = ScopeStack::default();
    let mut iter = tokens.iter().peekable();

    while let Some(cur) = iter.next() {
        let next = iter.peek();

        // Update non_scope_end flag
        if before_non_scope_end && !matches!(cur, Token::ScopeEnd(_)) {
            before_non_scope_end = false;
        }

        // Check if the current token requires additional indentation
        if extra_indent_symbol && !matches!(cur, Token::Newline | Token::Comment(_)) {
            current_indent += config.indent;
            extra_indent_symbol = false;
        }

        match cur {
            Token::Newline => {
                if !currentline.is_empty() {
                    // Only indent lines with contents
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
                    // If a kwarg is followed immediately by a newline or comment
                    // mark the next applicable symbol to be indented further.
                    extra_indent_symbol = true;
                }
            }
            Token::ScopeStart(c) => {
                // Check arg_align before increasing the stack depth
                if indent.arg_align() {
                    if currentline.len() <= config.max_indent {
                        indent.set(current_indent + currentline.len());
                    }
                }

                let base_indent = current_indent;
                if config.skribe && *c == '[' {
                    // Skribe text-blocks allow custom indentation
                    indent.push(base_indent + currentline.len() + config.skribe_indent);
                    indent.unset_arg_align();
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
        if indent.arg_align()
            && let Some(n) = next
            && !matches!(cur, Token::ScopeStart(_))
        {
            if !matches!(n, Token::Comment(_) | Token::Newline | Token::ScopeEnd(_)) {
                if currentline.len() <= config.max_indent {
                    indent.set(current_indent + currentline.len());
                }
            }
            indent.unset_arg_align();
        }
    }

    // Push final line (if present)
    if !currentline.is_empty() {
        out.push_str(&" ".repeat(current_indent));
        out.push_str(&currentline);
    }

    out
}
