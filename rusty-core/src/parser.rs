use crate::ast::*;
use crate::lexer::{Token, TokenKind};

pub struct Parser {
    tokens: Vec<Token>,
    pos: usize,
}

impl Parser {
    pub fn new(tokens: Vec<Token>) -> Self {
        Self { tokens, pos: 0 }
    }

    fn peek(&self) -> &Token {
        self.tokens
            .get(self.pos)
            .unwrap_or_else(|| self.tokens.last().unwrap())
    }

    fn advance(&mut self) -> &Token {
        let idx = self.pos;
        if self.pos < self.tokens.len() - 1 {
            self.pos += 1;
        }
        &self.tokens[idx]
    }

    fn check(&self, kind: &TokenKind) -> bool {
        std::mem::discriminant(&self.peek().kind) == std::mem::discriminant(kind)
    }

    fn match_token(&mut self, kind: &TokenKind) -> bool {
        if self.check(kind) {
            self.advance();
            true
        } else {
            false
        }
    }

    fn consume(&mut self, kind: &TokenKind, msg: &str) -> Result<Token, String> {
        if self.check(kind) {
            Ok(self.advance().clone())
        } else {
            let tok = self.peek();
            Err(format!(
                "{} at {}:{}. Got {:?}",
                msg, tok.span.line, tok.span.col, tok.kind
            ))
        }
    }

    pub fn parse_program(&mut self) -> Result<Program, String> {
        let mut statements = Vec::new();
        while !self.check(&TokenKind::Eof) {
            statements.push(self.parse_statement()?);
        }
        Ok(Program { statements })
    }

    fn parse_statement(&mut self) -> Result<Stmt, String> {
        let tok = self.peek().clone();
        match tok.kind {
            TokenKind::Fn | TokenKind::Def => self.parse_fn_def(false),
            TokenKind::Async => {
                self.advance();
                if !self.match_token(&TokenKind::Fn) && !self.match_token(&TokenKind::Def) {
                    let next = self.peek();
                    return Err(format!(
                        "Expected 'fn' or 'def' after 'async' at {}:{}. Got {:?}",
                        next.span.line, next.span.col, next.kind
                    ));
                }
                self.parse_fn_def(true)
            }
            TokenKind::Struct => self.parse_struct_def(),
            TokenKind::Let => self.parse_let(),
            TokenKind::If => self.parse_if(),
            TokenKind::While => self.parse_while(),
            TokenKind::For => self.parse_for(),
            TokenKind::Return => self.parse_return(),
            TokenKind::Break => {
                self.advance();
                self.match_token(&TokenKind::Semicolon);
                Ok(Stmt::Break(tok.span))
            }
            TokenKind::Continue => {
                self.advance();
                self.match_token(&TokenKind::Semicolon);
                Ok(Stmt::Continue(tok.span))
            }
            TokenKind::Py => {
                self.advance();
                if self.check(&TokenKind::Import) {
                    self.parse_py_import(tok.span)
                } else if let TokenKind::RawBlock(code) = &self.peek().kind {
                    let code_str = code.clone();
                    self.advance();
                    self.match_token(&TokenKind::Semicolon);
                    Ok(Stmt::PyBlock {
                        code: code_str,
                        span: tok.span,
                    })
                } else {
                    let expr = self.parse_expression()?;
                    self.match_token(&TokenKind::Semicolon);
                    Ok(Stmt::Expr(expr))
                }
            }
            _ => {
                let expr = self.parse_expression()?;
                if self.match_token(&TokenKind::Equal) {
                    let val = self.parse_expression()?;
                    self.match_token(&TokenKind::Semicolon);
                    Ok(Stmt::Assign {
                        span: expr.span().clone(),
                        target: expr,
                        value: val,
                    })
                } else {
                    self.match_token(&TokenKind::Semicolon);
                    Ok(Stmt::Expr(expr))
                }
            }
        }
    }

    fn parse_fn_def(&mut self, is_async: bool) -> Result<Stmt, String> {
        let span = if is_async {
            self.tokens[self.pos - 2].span.clone()
        } else {
            self.advance().span.clone() // consume 'fn' or 'def'
        };

        let name_tok = self.consume(
            &TokenKind::Identifier(String::new()),
            "Expected function name",
        )?;
        let name = match name_tok.kind {
            TokenKind::Identifier(n) => n,
            _ => unreachable!(),
        };

        self.consume(&TokenKind::OpenParen, "Expected '(' after function name")?;
        let mut params = Vec::new();
        let mut defaults = Vec::new();
        let mut seen_default = false;
        if !self.check(&TokenKind::CloseParen) {
            loop {
                if self.check(&TokenKind::CloseParen) {
                    break;
                }
                let param_tok = self.consume(
                    &TokenKind::Identifier(String::new()),
                    "Expected parameter name",
                )?;
                let p_name = match param_tok.kind {
                    TokenKind::Identifier(n) => n,
                    _ => unreachable!(),
                };
                // Optional type annotation: param: type
                if self.match_token(&TokenKind::Colon) {
                    let _ =
                        self.consume(&TokenKind::Identifier(String::new()), "Expected type name")?;
                }
                // Optional Python-style default value: param = expr
                let default_expr = if self.match_token(&TokenKind::Equal) {
                    seen_default = true;
                    Some(self.parse_expression()?)
                } else {
                    if seen_default {
                        return Err(format!(
                            "Non-default parameter '{}' follows default parameter at {}:{}",
                            p_name, param_tok.span.line, param_tok.span.col
                        ));
                    }
                    None
                };
                params.push(p_name);
                defaults.push(default_expr);
                if !self.match_token(&TokenKind::Comma) {
                    break;
                }
            }
        }
        self.consume(&TokenKind::CloseParen, "Expected ')' after parameters")?;

        let mut ret_type = None;
        if self.match_token(&TokenKind::Arrow) {
            let ret_tok = self.consume(
                &TokenKind::Identifier(String::new()),
                "Expected return type",
            )?;
            if let TokenKind::Identifier(t) = ret_tok.kind {
                ret_type = Some(t);
            }
        }

        // Allow optional ':' before '{' (e.g. `def foo(): { ... }`)
        self.match_token(&TokenKind::Colon);
        self.consume(&TokenKind::OpenBrace, "Expected '{' before function body")?;
        let mut body = Vec::new();
        while !self.check(&TokenKind::CloseBrace) && !self.check(&TokenKind::Eof) {
            body.push(self.parse_statement()?);
        }
        self.consume(&TokenKind::CloseBrace, "Expected '}' after function body")?;

        Ok(Stmt::FnDef {
            name,
            is_async,
            params,
            defaults,
            ret_type,
            body,
            span,
        })
    }

    fn parse_struct_def(&mut self) -> Result<Stmt, String> {
        let span = self.advance().span.clone(); // consume 'struct'
        let name_tok = self.consume(
            &TokenKind::Identifier(String::new()),
            "Expected struct name",
        )?;
        let name = match name_tok.kind {
            TokenKind::Identifier(n) => n,
            _ => unreachable!(),
        };

        self.consume(&TokenKind::OpenBrace, "Expected '{' after struct name")?;
        let mut fields = Vec::new();
        while !self.check(&TokenKind::CloseBrace) && !self.check(&TokenKind::Eof) {
            let field_tok =
                self.consume(&TokenKind::Identifier(String::new()), "Expected field name")?;
            let f_name = match field_tok.kind {
                TokenKind::Identifier(n) => n,
                _ => unreachable!(),
            };
            self.consume(&TokenKind::Colon, "Expected ':' after field name")?;
            let ty_tok =
                self.consume(&TokenKind::Identifier(String::new()), "Expected field type")?;
            let f_ty = match ty_tok.kind {
                TokenKind::Identifier(n) => n,
                _ => unreachable!(),
            };
            self.match_token(&TokenKind::Comma);
            fields.push((f_name, f_ty));
        }
        self.consume(&TokenKind::CloseBrace, "Expected '}' after struct body")?;

        Ok(Stmt::StructDef { name, fields, span })
    }

    fn parse_let(&mut self) -> Result<Stmt, String> {
        let span = self.advance().span.clone(); // consume 'let'
        let is_mut = self.match_token(&TokenKind::Mut);
        let name_tok = self.consume(
            &TokenKind::Identifier(String::new()),
            "Expected variable name",
        )?;
        let name = match name_tok.kind {
            TokenKind::Identifier(n) => n,
            _ => unreachable!(),
        };

        let mut ty = None;
        if self.match_token(&TokenKind::Colon) {
            let ty_tok =
                self.consume(&TokenKind::Identifier(String::new()), "Expected type name")?;
            if let TokenKind::Identifier(t) = ty_tok.kind {
                ty = Some(t);
            }
        }

        self.consume(&TokenKind::Equal, "Expected '=' in variable declaration")?;
        let init = self.parse_expression()?;
        self.match_token(&TokenKind::Semicolon);

        Ok(Stmt::Let {
            name,
            is_mut,
            ty,
            init,
            span,
        })
    }

    fn parse_if(&mut self) -> Result<Stmt, String> {
        let span = self.advance().span.clone(); // consume 'if'
        let condition = self.parse_expression()?;
        self.consume(&TokenKind::OpenBrace, "Expected '{' after if condition")?;
        let mut then_branch = Vec::new();
        while !self.check(&TokenKind::CloseBrace) && !self.check(&TokenKind::Eof) {
            then_branch.push(self.parse_statement()?);
        }
        self.consume(&TokenKind::CloseBrace, "Expected '}' after then branch")?;

        let mut else_branch = None;
        if self.match_token(&TokenKind::Else) {
            if self.check(&TokenKind::If) {
                let nested_if = self.parse_if()?;
                else_branch = Some(vec![nested_if]);
            } else {
                self.consume(&TokenKind::OpenBrace, "Expected '{' after else")?;
                let mut else_stmts = Vec::new();
                while !self.check(&TokenKind::CloseBrace) && !self.check(&TokenKind::Eof) {
                    else_stmts.push(self.parse_statement()?);
                }
                self.consume(&TokenKind::CloseBrace, "Expected '}' after else branch")?;
                else_branch = Some(else_stmts);
            }
        }

        Ok(Stmt::If {
            condition,
            then_branch,
            else_branch,
            span,
        })
    }

    fn parse_while(&mut self) -> Result<Stmt, String> {
        let span = self.advance().span.clone(); // consume 'while'
        let condition = self.parse_expression()?;
        self.consume(&TokenKind::OpenBrace, "Expected '{' after while condition")?;
        let mut body = Vec::new();
        while !self.check(&TokenKind::CloseBrace) && !self.check(&TokenKind::Eof) {
            body.push(self.parse_statement()?);
        }
        self.consume(&TokenKind::CloseBrace, "Expected '}' after while body")?;

        Ok(Stmt::While {
            condition,
            body,
            span,
        })
    }

    fn parse_for(&mut self) -> Result<Stmt, String> {
        let span = self.advance().span.clone(); // consume 'for'
        let var_tok = self.consume(
            &TokenKind::Identifier(String::new()),
            "Expected loop variable",
        )?;
        let var = match var_tok.kind {
            TokenKind::Identifier(n) => n,
            _ => unreachable!(),
        };
        self.consume(&TokenKind::In, "Expected 'in' after loop variable")?;
        let iter = self.parse_expression()?;
        self.consume(&TokenKind::OpenBrace, "Expected '{' after for iterator")?;
        let mut body = Vec::new();
        while !self.check(&TokenKind::CloseBrace) && !self.check(&TokenKind::Eof) {
            body.push(self.parse_statement()?);
        }
        self.consume(&TokenKind::CloseBrace, "Expected '}' after for body")?;

        Ok(Stmt::For {
            var,
            iter,
            body,
            span,
        })
    }

    fn parse_return(&mut self) -> Result<Stmt, String> {
        let span = self.advance().span.clone(); // consume 'return'
        let mut val = None;
        if !self.check(&TokenKind::Semicolon)
            && !self.check(&TokenKind::CloseBrace)
            && !self.check(&TokenKind::Eof)
        {
            val = Some(self.parse_expression()?);
        }
        self.match_token(&TokenKind::Semicolon);
        Ok(Stmt::Return { value: val, span })
    }

    fn parse_py_import(&mut self, span: Span) -> Result<Stmt, String> {
        self.consume(&TokenKind::Import, "Expected 'import' after 'py'")?;
        let mod_tok = self.consume(
            &TokenKind::Identifier(String::new()),
            "Expected module name",
        )?;
        let module = match mod_tok.kind {
            TokenKind::Identifier(n) => n,
            _ => unreachable!(),
        };

        let mut alias = None;
        if self.match_token(&TokenKind::As) {
            let alias_tok =
                self.consume(&TokenKind::Identifier(String::new()), "Expected alias name")?;
            if let TokenKind::Identifier(a) = alias_tok.kind {
                alias = Some(a);
            }
        }
        self.match_token(&TokenKind::Semicolon);

        Ok(Stmt::PyImport {
            module,
            alias,
            span,
        })
    }

    // Expression parsing with Pratt/Precedence climbing
    pub fn parse_expression(&mut self) -> Result<Expr, String> {
        self.parse_logical_or()
    }

    fn parse_logical_or(&mut self) -> Result<Expr, String> {
        let mut left = self.parse_logical_and()?;
        while self.match_token(&TokenKind::Or) {
            let span = left.span().clone();
            let right = self.parse_logical_and()?;
            left = Expr::Binary {
                op: BinOp::Or,
                left: Box::new(left),
                right: Box::new(right),
                span,
            };
        }
        Ok(left)
    }

    fn parse_logical_and(&mut self) -> Result<Expr, String> {
        let mut left = self.parse_equality()?;
        while self.match_token(&TokenKind::And) {
            let span = left.span().clone();
            let right = self.parse_equality()?;
            left = Expr::Binary {
                op: BinOp::And,
                left: Box::new(left),
                right: Box::new(right),
                span,
            };
        }
        Ok(left)
    }

    fn parse_equality(&mut self) -> Result<Expr, String> {
        let mut left = self.parse_relational()?;
        while self.check(&TokenKind::EqualEqual) || self.check(&TokenKind::BangEqual) {
            let op = if self.match_token(&TokenKind::EqualEqual) {
                BinOp::Eq
            } else {
                self.advance();
                BinOp::NotEq
            };
            let span = left.span().clone();
            let right = self.parse_relational()?;
            left = Expr::Binary {
                op,
                left: Box::new(left),
                right: Box::new(right),
                span,
            };
        }
        Ok(left)
    }

    fn parse_relational(&mut self) -> Result<Expr, String> {
        let mut left = self.parse_additive()?;
        while self.check(&TokenKind::Less)
            || self.check(&TokenKind::LessEqual)
            || self.check(&TokenKind::Greater)
            || self.check(&TokenKind::GreaterEqual)
        {
            let op = if self.match_token(&TokenKind::Less) {
                BinOp::Lt
            } else if self.match_token(&TokenKind::LessEqual) {
                BinOp::LtEq
            } else if self.match_token(&TokenKind::Greater) {
                BinOp::Gt
            } else {
                self.advance();
                BinOp::GtEq
            };
            let span = left.span().clone();
            let right = self.parse_additive()?;
            left = Expr::Binary {
                op,
                left: Box::new(left),
                right: Box::new(right),
                span,
            };
        }
        Ok(left)
    }

    fn parse_additive(&mut self) -> Result<Expr, String> {
        let mut left = self.parse_multiplicative()?;
        while self.check(&TokenKind::Plus) || self.check(&TokenKind::Minus) {
            let op = if self.match_token(&TokenKind::Plus) {
                BinOp::Add
            } else {
                self.advance();
                BinOp::Sub
            };
            let span = left.span().clone();
            let right = self.parse_multiplicative()?;
            left = Expr::Binary {
                op,
                left: Box::new(left),
                right: Box::new(right),
                span,
            };
        }
        Ok(left)
    }

    fn parse_multiplicative(&mut self) -> Result<Expr, String> {
        let mut left = self.parse_unary()?;
        while self.check(&TokenKind::Star)
            || self.check(&TokenKind::Slash)
            || self.check(&TokenKind::Percent)
        {
            let op = if self.match_token(&TokenKind::Star) {
                BinOp::Mul
            } else if self.match_token(&TokenKind::Slash) {
                BinOp::Div
            } else {
                self.advance();
                BinOp::Mod
            };
            let span = left.span().clone();
            let right = self.parse_unary()?;
            left = Expr::Binary {
                op,
                left: Box::new(left),
                right: Box::new(right),
                span,
            };
        }
        Ok(left)
    }

    fn parse_unary(&mut self) -> Result<Expr, String> {
        if self.match_token(&TokenKind::Minus) {
            let span = self.tokens[self.pos - 1].span.clone();
            let expr = self.parse_unary()?;
            return Ok(Expr::Unary {
                op: UnaryOp::Neg,
                expr: Box::new(expr),
                span,
            });
        }
        if self.match_token(&TokenKind::Not) {
            let span = self.tokens[self.pos - 1].span.clone();
            let expr = self.parse_unary()?;
            return Ok(Expr::Unary {
                op: UnaryOp::Not,
                expr: Box::new(expr),
                span,
            });
        }
        if self.match_token(&TokenKind::Await) {
            let span = self.tokens[self.pos - 1].span.clone();
            let expr = self.parse_unary()?;
            return Ok(Expr::Await {
                expr: Box::new(expr),
                span,
            });
        }
        self.parse_postfix()
    }

    fn parse_postfix(&mut self) -> Result<Expr, String> {
        let mut expr = self.parse_primary()?;

        loop {
            if self.match_token(&TokenKind::OpenParen) {
                // Function call (supports positional and Python-style keyword args `name=val`)
                let span = expr.span().clone();
                let mut args = Vec::new();
                let mut kwargs = Vec::new();
                if !self.check(&TokenKind::CloseParen) {
                    loop {
                        if self.check(&TokenKind::CloseParen) {
                            break;
                        }
                        let is_kwarg = matches!(self.peek().kind, TokenKind::Identifier(_))
                            && self
                                .tokens
                                .get(self.pos + 1)
                                .map(|t| matches!(t.kind, TokenKind::Equal))
                                .unwrap_or(false);
                        if is_kwarg {
                            let kw_tok = self.advance().clone();
                            let kw_name = match kw_tok.kind {
                                TokenKind::Identifier(n) => n,
                                _ => unreachable!(),
                            };
                            self.advance(); // consume '='
                            let val = self.parse_expression()?;
                            kwargs.push((kw_name, val));
                        } else {
                            if !kwargs.is_empty() {
                                let tok = self.peek();
                                return Err(format!(
                                    "Positional argument follows keyword argument at {}:{}",
                                    tok.span.line, tok.span.col
                                ));
                            }
                            args.push(self.parse_expression()?);
                        }
                        if !self.match_token(&TokenKind::Comma) {
                            break;
                        }
                    }
                }
                self.consume(&TokenKind::CloseParen, "Expected ')' after call arguments")?;
                expr = Expr::Call {
                    callee: Box::new(expr),
                    args,
                    kwargs,
                    span,
                };
            } else if self.match_token(&TokenKind::Dot) {
                // Member access or method call
                let span = expr.span().clone();
                let mem_tok = self.consume(
                    &TokenKind::Identifier(String::new()),
                    "Expected member identifier after '.'",
                )?;
                let member = match mem_tok.kind {
                    TokenKind::Identifier(n) => n,
                    _ => unreachable!(),
                };
                expr = Expr::MemberAccess {
                    object: Box::new(expr),
                    member,
                    span,
                };
            } else if self.match_token(&TokenKind::OpenBracket) {
                // Index access
                let span = expr.span().clone();
                let index = self.parse_expression()?;
                self.consume(&TokenKind::CloseBracket, "Expected ']' after index")?;
                expr = Expr::IndexAccess {
                    object: Box::new(expr),
                    index: Box::new(index),
                    span,
                };
            } else {
                break;
            }
        }

        Ok(expr)
    }

    fn parse_primary(&mut self) -> Result<Expr, String> {
        let tok = self.peek().clone();
        match tok.kind {
            TokenKind::Int(i) => {
                self.advance();
                Ok(Expr::Int(i, tok.span))
            }
            TokenKind::Float(f) => {
                self.advance();
                Ok(Expr::Float(f, tok.span))
            }
            TokenKind::Str(s) => {
                self.advance();
                Ok(Expr::Str(s, tok.span))
            }
            TokenKind::True => {
                self.advance();
                Ok(Expr::Bool(true, tok.span))
            }
            TokenKind::False => {
                self.advance();
                Ok(Expr::Bool(false, tok.span))
            }
            TokenKind::Nil => {
                self.advance();
                Ok(Expr::Nil(tok.span))
            }
            TokenKind::Identifier(ref name) => {
                let id_name = name.clone();
                self.advance();

                // Check for struct initialization: Foo { a: 1, b: 2 }
                if self.check(&TokenKind::OpenBrace) && self.is_struct_init_ahead() {
                    self.consume(&TokenKind::OpenBrace, "Expected '{'")?;
                    let mut fields = Vec::new();
                    while !self.check(&TokenKind::CloseBrace) && !self.check(&TokenKind::Eof) {
                        let f_tok = self.consume(
                            &TokenKind::Identifier(String::new()),
                            "Expected field name",
                        )?;
                        let f_name = match f_tok.kind {
                            TokenKind::Identifier(n) => n,
                            _ => unreachable!(),
                        };
                        self.consume(&TokenKind::Colon, "Expected ':' after field name")?;
                        let val = self.parse_expression()?;
                        self.match_token(&TokenKind::Comma);
                        fields.push((f_name, val));
                    }
                    self.consume(&TokenKind::CloseBrace, "Expected '}'")?;
                    return Ok(Expr::StructInit {
                        name: id_name,
                        fields,
                        span: tok.span,
                    });
                }

                Ok(Expr::Identifier(id_name, tok.span))
            }
            TokenKind::Py => {
                // py math.sqrt(x)
                let span = self.advance().span.clone();
                let mod_tok = self.consume(
                    &TokenKind::Identifier(String::new()),
                    "Expected Python module name",
                )?;
                let module = match mod_tok.kind {
                    TokenKind::Identifier(m) => m,
                    _ => unreachable!(),
                };
                self.consume(&TokenKind::Dot, "Expected '.' after module name in py call")?;
                let fn_tok = self.consume(
                    &TokenKind::Identifier(String::new()),
                    "Expected Python function name",
                )?;
                let func = match fn_tok.kind {
                    TokenKind::Identifier(f) => f,
                    _ => unreachable!(),
                };
                self.consume(&TokenKind::OpenParen, "Expected '(' after Python function")?;
                let mut args = Vec::new();
                if !self.check(&TokenKind::CloseParen) {
                    loop {
                        args.push(self.parse_expression()?);
                        if !self.match_token(&TokenKind::Comma) {
                            break;
                        }
                    }
                }
                self.consume(
                    &TokenKind::CloseParen,
                    "Expected ')' after py call arguments",
                )?;
                Ok(Expr::PyCall {
                    module,
                    func,
                    args,
                    span,
                })
            }
            TokenKind::Rust => {
                let span = self.advance().span.clone();
                if let TokenKind::RawBlock(code) = &self.peek().kind {
                    let code_str = code.clone();
                    self.advance();
                    Ok(Expr::RustBlock {
                        code: code_str,
                        span,
                    })
                } else {
                    Err("Expected block '{ ... }' after 'rust'".into())
                }
            }
            TokenKind::OpenParen => {
                self.advance();
                let expr = self.parse_expression()?;
                self.consume(&TokenKind::CloseParen, "Expected ')'")?;
                Ok(expr)
            }
            TokenKind::OpenBracket => {
                // List literal [1, 2, 3]
                let span = self.advance().span.clone();
                let mut items = Vec::new();
                if !self.check(&TokenKind::CloseBracket) {
                    loop {
                        items.push(self.parse_expression()?);
                        if !self.match_token(&TokenKind::Comma) {
                            break;
                        }
                    }
                }
                self.consume(&TokenKind::CloseBracket, "Expected ']'")?;
                Ok(Expr::List { items, span })
            }
            TokenKind::OpenBrace => {
                // Map literal { "a": 1, "b": 2 }
                let span = self.advance().span.clone();
                let mut entries = Vec::new();
                if !self.check(&TokenKind::CloseBrace) {
                    loop {
                        let key_tok = self.consume(
                            &TokenKind::Str(String::new()),
                            "Expected string key in map",
                        )?;
                        let key = match key_tok.kind {
                            TokenKind::Str(s) => s,
                            _ => unreachable!(),
                        };
                        self.consume(&TokenKind::Colon, "Expected ':' after map key")?;
                        let val = self.parse_expression()?;
                        entries.push((key, val));
                        if !self.match_token(&TokenKind::Comma) {
                            break;
                        }
                    }
                }
                self.consume(&TokenKind::CloseBrace, "Expected '}'")?;
                Ok(Expr::Map { entries, span })
            }
            _ => Err(format!(
                "Unexpected token {:?} at {}:{}",
                tok.kind, tok.span.line, tok.span.col
            )),
        }
    }

    fn is_struct_init_ahead(&self) -> bool {
        // Look ahead: '{' followed by 'ident' followed by ':'
        self.tokens.len() > self.pos + 2
            && matches!(self.tokens[self.pos].kind, TokenKind::OpenBrace)
            && matches!(self.tokens[self.pos + 1].kind, TokenKind::Identifier(_))
            && matches!(self.tokens[self.pos + 2].kind, TokenKind::Colon)
    }
}
