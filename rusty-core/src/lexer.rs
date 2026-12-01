use crate::ast::Span;

#[derive(Debug, Clone, PartialEq)]
pub enum TokenKind {
    // Keywords
    Fn,
    Def,
    Async,
    Await,
    Let,
    Mut,
    If,
    Else,
    While,
    For,
    In,
    Return,
    Break,
    Continue,
    Struct,
    Py,
    Import,
    As,
    Rust,
    True,
    False,
    Nil,
    And,
    Or,
    Not,

    // Literals
    Int(i64),
    Float(f64),
    Str(String),
    Identifier(String),

    // Symbols & Operators
    Plus,
    Minus,
    Star,
    Slash,
    Percent,
    Equal,
    EqualEqual,
    BangEqual,
    Less,
    LessEqual,
    Greater,
    GreaterEqual,
    Arrow,      // ->
    ColonColon, // ::
    Dot,
    Comma,
    Colon,
    Semicolon,
    OpenParen,
    CloseParen,
    OpenBrace,
    CloseBrace,
    OpenBracket,
    CloseBracket,

    // Raw Block for `py { ... }` or `rust { ... }`
    RawBlock(String),

    Eof,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Token {
    pub kind: TokenKind,
    pub span: Span,
}

pub struct Lexer<'a> {
    chars: Vec<char>,
    pos: usize,
    line: usize,
    col: usize,
    _source: &'a str,
}

impl<'a> Lexer<'a> {
    pub fn new(source: &'a str) -> Self {
        Self {
            chars: source.chars().collect(),
            pos: 0,
            line: 1,
            col: 1,
            _source: source,
        }
    }

    fn peek(&self) -> Option<char> {
        self.chars.get(self.pos).copied()
    }

    fn peek_next(&self) -> Option<char> {
        self.chars.get(self.pos + 1).copied()
    }

    fn advance(&mut self) -> Option<char> {
        if let Some(ch) = self.peek() {
            self.pos += 1;
            if ch == '\n' {
                self.line += 1;
                self.col = 1;
            } else {
                self.col += 1;
            }
            Some(ch)
        } else {
            None
        }
    }

    fn span(&self) -> Span {
        Span::new(self.line, self.col)
    }

    pub fn tokenize(&mut self) -> Result<Vec<Token>, String> {
        let mut tokens = Vec::new();

        while let Some(ch) = self.peek() {
            // Whitespace
            if ch.is_whitespace() {
                self.advance();
                continue;
            }

            // Comments
            if ch == '/' && self.peek_next() == Some('/') {
                while let Some(c) = self.peek() {
                    self.advance();
                    if c == '\n' {
                        break;
                    }
                }
                continue;
            }

            let span = self.span();

            // Identifiers & keywords
            if ch.is_alphabetic() || ch == '_' {
                let mut ident = String::new();
                while let Some(c) = self.peek() {
                    if c.is_alphanumeric() || c == '_' {
                        ident.push(c);
                        self.advance();
                    } else {
                        break;
                    }
                }

                // Check for `py` or `rust` followed by `{` block
                if (ident == "py" || ident == "rust") && self.skip_whitespace_and_check_brace() {
                    let block_content = self.read_balanced_brace_content()?;
                    tokens.push(Token {
                        kind: if ident == "py" {
                            TokenKind::Py
                        } else {
                            TokenKind::Rust
                        },
                        span: span.clone(),
                    });
                    tokens.push(Token {
                        kind: TokenKind::RawBlock(block_content),
                        span,
                    });
                    continue;
                }

                let kind = match ident.as_str() {
                    "fn" => TokenKind::Fn,
                    "def" => TokenKind::Def,
                    "async" => TokenKind::Async,
                    "await" => TokenKind::Await,
                    "let" => TokenKind::Let,
                    "mut" => TokenKind::Mut,
                    "if" => TokenKind::If,
                    "else" => TokenKind::Else,
                    "while" => TokenKind::While,
                    "for" => TokenKind::For,
                    "in" => TokenKind::In,
                    "return" => TokenKind::Return,
                    "break" => TokenKind::Break,
                    "continue" => TokenKind::Continue,
                    "struct" => TokenKind::Struct,
                    "py" => TokenKind::Py,
                    "import" => TokenKind::Import,
                    "as" => TokenKind::As,
                    "rust" => TokenKind::Rust,
                    "true" => TokenKind::True,
                    "false" => TokenKind::False,
                    "nil" => TokenKind::Nil,
                    "and" => TokenKind::And,
                    "or" => TokenKind::Or,
                    "not" => TokenKind::Not,
                    _ => TokenKind::Identifier(ident),
                };
                tokens.push(Token { kind, span });
                continue;
            }

            // Numbers
            if ch.is_ascii_digit() {
                let mut num_str = String::new();
                let mut is_float = false;
                while let Some(c) = self.peek() {
                    if c.is_ascii_digit() {
                        num_str.push(c);
                        self.advance();
                    } else if c == '.'
                        && !is_float
                        && self
                            .peek_next()
                            .map(|p| p.is_ascii_digit())
                            .unwrap_or(false)
                    {
                        is_float = true;
                        num_str.push(c);
                        self.advance();
                    } else {
                        break;
                    }
                }

                if is_float {
                    let val = num_str.parse::<f64>().map_err(|e| {
                        format!("Invalid float at {}:{}: {}", span.line, span.col, e)
                    })?;
                    tokens.push(Token {
                        kind: TokenKind::Float(val),
                        span,
                    });
                } else {
                    let val = num_str.parse::<i64>().map_err(|e| {
                        format!("Invalid integer at {}:{}: {}", span.line, span.col, e)
                    })?;
                    tokens.push(Token {
                        kind: TokenKind::Int(val),
                        span,
                    });
                }
                continue;
            }

            // Strings
            if ch == '"' || ch == '\'' {
                let quote = ch;
                self.advance(); // consume opening quote
                let mut s = String::new();
                while let Some(c) = self.peek() {
                    if c == quote {
                        self.advance(); // consume closing quote
                        break;
                    }
                    if c == '\\' {
                        self.advance();
                        match self.peek() {
                            Some('n') => s.push('\n'),
                            Some('t') => s.push('\t'),
                            Some('r') => s.push('\r'),
                            Some('\\') => s.push('\\'),
                            Some('\"') => s.push('\"'),
                            Some('\'') => s.push('\''),
                            Some(other) => {
                                s.push('\\');
                                s.push(other);
                            }
                            None => {}
                        }
                        self.advance();
                    } else {
                        s.push(c);
                        self.advance();
                    }
                }
                tokens.push(Token {
                    kind: TokenKind::Str(s),
                    span,
                });
                continue;
            }

            // Multi-char symbols
            if ch == '=' && self.peek_next() == Some('=') {
                self.advance();
                self.advance();
                tokens.push(Token {
                    kind: TokenKind::EqualEqual,
                    span,
                });
                continue;
            }
            if ch == '!' && self.peek_next() == Some('=') {
                self.advance();
                self.advance();
                tokens.push(Token {
                    kind: TokenKind::BangEqual,
                    span,
                });
                continue;
            }
            if ch == '<' && self.peek_next() == Some('=') {
                self.advance();
                self.advance();
                tokens.push(Token {
                    kind: TokenKind::LessEqual,
                    span,
                });
                continue;
            }
            if ch == '>' && self.peek_next() == Some('=') {
                self.advance();
                self.advance();
                tokens.push(Token {
                    kind: TokenKind::GreaterEqual,
                    span,
                });
                continue;
            }
            if ch == '-' && self.peek_next() == Some('>') {
                self.advance();
                self.advance();
                tokens.push(Token {
                    kind: TokenKind::Arrow,
                    span,
                });
                continue;
            }
            if ch == ':' && self.peek_next() == Some(':') {
                self.advance();
                self.advance();
                tokens.push(Token {
                    kind: TokenKind::ColonColon,
                    span,
                });
                continue;
            }
            if ch == '&' && self.peek_next() == Some('&') {
                self.advance();
                self.advance();
                tokens.push(Token {
                    kind: TokenKind::And,
                    span,
                });
                continue;
            }
            if ch == '|' && self.peek_next() == Some('|') {
                self.advance();
                self.advance();
                tokens.push(Token {
                    kind: TokenKind::Or,
                    span,
                });
                continue;
            }

            // Single-char symbols
            self.advance();
            let kind = match ch {
                '+' => TokenKind::Plus,
                '-' => TokenKind::Minus,
                '*' => TokenKind::Star,
                '/' => TokenKind::Slash,
                '%' => TokenKind::Percent,
                '=' => TokenKind::Equal,
                '<' => TokenKind::Less,
                '>' => TokenKind::Greater,
                '!' => TokenKind::Not,
                '.' => TokenKind::Dot,
                ',' => TokenKind::Comma,
                ':' => TokenKind::Colon,
                ';' => TokenKind::Semicolon,
                '(' => TokenKind::OpenParen,
                ')' => TokenKind::CloseParen,
                '{' => TokenKind::OpenBrace,
                '}' => TokenKind::CloseBrace,
                '[' => TokenKind::OpenBracket,
                ']' => TokenKind::CloseBracket,
                _ => {
                    return Err(format!(
                        "Unexpected character '{}' at {}:{}",
                        ch, span.line, span.col
                    ))
                }
            };
            tokens.push(Token { kind, span });
        }

        tokens.push(Token {
            kind: TokenKind::Eof,
            span: self.span(),
        });
        Ok(tokens)
    }

    fn skip_whitespace_and_check_brace(&mut self) -> bool {
        let mut temp_pos = self.pos;
        while temp_pos < self.chars.len() {
            if self.chars[temp_pos].is_whitespace() {
                temp_pos += 1;
            } else {
                return self.chars[temp_pos] == '{';
            }
        }
        false
    }

    fn read_balanced_brace_content(&mut self) -> Result<String, String> {
        // Skip whitespace until '{'
        while let Some(ch) = self.peek() {
            if ch.is_whitespace() {
                self.advance();
            } else {
                break;
            }
        }

        if self.peek() != Some('{') {
            return Err("Expected '{' for raw block".into());
        }
        self.advance(); // consume opening '{'

        let mut depth = 1;
        let mut content = String::new();
        while let Some(ch) = self.peek() {
            if ch == '{' {
                depth += 1;
                content.push(ch);
                self.advance();
            } else if ch == '}' {
                depth -= 1;
                if depth == 0 {
                    self.advance(); // consume closing '}'
                    return Ok(content);
                } else {
                    content.push(ch);
                    self.advance();
                }
            } else {
                content.push(ch);
                self.advance();
            }
        }
        Err("Unclosed '{' in raw block".into())
    }
}
