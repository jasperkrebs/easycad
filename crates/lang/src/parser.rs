//! Recursive-descent parser for `.easycad` recipes. One statement per line; a line that starts
//! with `|>` continues the previous step, and newlines inside brackets are ignored.

use crate::ast::{
    Arg, BinOp, Binding, Component, Condition, Expr, Input, Literal, Output, Param, Part, PartArg,
    PartValue, Port, Program, Span, Unit,
};
use crate::error::ParseError;
use crate::lexer::{Tok, Token, lex};

/// Words that start statements or modify settings; they can't name a step.
pub const RESERVED: &[&str] = &[
    "easycad", "project", "printer", "note", "group", "param", "show", "export", "print", "true",
    "false", "in", "of", "step", "as", "with",
];

/// Parses a whole recipe.
pub fn parse(src: &str) -> Result<Program, ParseError> {
    let tokens = lex(src)?;
    Parser {
        src,
        tokens,
        pos: 0,
        group: None,
        nesting: 0,
    }
    .program()
}

struct Parser<'a> {
    src: &'a str,
    tokens: Vec<Token>,
    pos: usize,
    group: Option<String>,
    /// How many expressions are open right now (see [`MAX_DEPTH`]).
    nesting: u32,
}

type R<T> = Result<T, ParseError>;

impl Parser<'_> {
    // ----------------------------------------------------------------- token helpers

    fn peek(&self) -> &Tok {
        self.tokens.get(self.pos).map_or(&Tok::Eof, |t| &t.tok)
    }

    fn peek_at(&self, offset: usize) -> &Tok {
        self.tokens
            .get(self.pos + offset)
            .map_or(&Tok::Eof, |t| &t.tok)
    }

    fn token(&self) -> Option<&Token> {
        self.tokens.get(self.pos).or_else(|| self.tokens.last())
    }

    fn span(&self) -> Span {
        self.token().map_or(Span::default(), |t| t.span)
    }

    fn bump(&mut self) -> Option<Token> {
        let t = self.tokens.get(self.pos).cloned();
        if t.is_some() {
            self.pos += 1;
        }
        t
    }

    fn eat(&mut self, tok: &Tok) -> bool {
        if self.peek() == tok {
            self.pos += 1;
            true
        } else {
            false
        }
    }

    fn expect(&mut self, tok: &Tok, what: &str) -> R<Token> {
        if self.peek() == tok {
            self.bump()
                .ok_or_else(|| self.error(format!("expected {what}")))
        } else {
            Err(self.error(format!("expected {what}, found {}", self.peek().describe())))
        }
    }

    fn error(&self, message: impl Into<String>) -> ParseError {
        ParseError::at(self.span(), message)
    }

    fn ident(&mut self, what: &str) -> R<(String, Span)> {
        let span = self.span();
        match self.peek().clone() {
            Tok::Ident(name) => {
                self.pos += 1;
                Ok((name, span))
            }
            other => Err(self.error(format!("expected {what}, found {}", other.describe()))),
        }
    }

    fn text(&mut self, what: &str) -> R<String> {
        match self.peek().clone() {
            Tok::Str(s) => {
                self.pos += 1;
                Ok(s)
            }
            other => Err(self.error(format!(
                "expected {what} in quotes, found {}",
                other.describe()
            ))),
        }
    }

    fn end_of_statement(&mut self) -> R<()> {
        match self.peek() {
            Tok::Newline => {
                self.pos += 1;
                Ok(())
            }
            Tok::Eof => Ok(()),
            other => Err(self.error(format!(
                "expected the end of the line, found {}",
                other.describe()
            ))),
        }
    }

    // ----------------------------------------------------------------- statements

    fn program(mut self) -> R<Program> {
        let mut program = Program::default();
        self.statements(&mut program, None)?;
        Ok(program)
    }

    /// Statements until the end of the file, or (inside a component, `component` names it) the
    /// `end` line.
    fn statements(&mut self, program: &mut Program, component: Option<&str>) -> R<()> {
        loop {
            while self.eat(&Tok::Newline) {}
            let span = self.span();
            let Tok::Ident(word) = self.peek().clone() else {
                if *self.peek() == Tok::Eof {
                    if let Some(name) = component {
                        return Err(self.error(format!("the component `{name}` has no `end` line")));
                    }
                    return Ok(());
                }
                return Err(self.error(format!(
                    "expected a step like `name = …` or a setting `param …`, found {}",
                    self.peek().describe()
                )));
            };
            if *self.peek_at(1) == Tok::Eq {
                program.bindings.push(self.binding()?);
            } else {
                self.pos += 1;
                let top = component.is_none();
                match word.as_str() {
                    "end" if !top => {
                        self.end_of_statement()?;
                        return Ok(());
                    }
                    "easycad" | "project" | "printer" | "note" | "component" | "part" if !top => {
                        return Err(ParseError::at(
                            span,
                            format!(
                                "`{word}` can't be inside a component; end it with `end` first"
                            ),
                        ));
                    }
                    "input" if top => {
                        return Err(ParseError::at(
                            span,
                            format!(
                                "`{word}` only goes inside a component (`component name` … `end`)"
                            ),
                        ));
                    }
                    "easycad" => {
                        let Some(Token {
                            tok: Tok::Number(_),
                            start,
                            end,
                            ..
                        }) = self.token().cloned()
                        else {
                            return Err(self.error(format!(
                                "expected a version like `easycad 0.1`, found {}",
                                self.peek().describe()
                            )));
                        };
                        self.pos += 1;
                        let text = self.src.get(start..end).unwrap_or_default();
                        program.version = Some(text.to_string());
                    }
                    "project" => program.project = Some(self.text("the project name")?),
                    "printer" => program.printer = Some(self.text("the printer name")?),
                    "note" => program.notes.push(self.text("the note")?),
                    "group" => self.group = Some(self.text("the group name")?),
                    "param" => program.params.push(self.param(span)?),
                    "input" => {
                        let (name, default, label) = self.named_expr("the input's name")?;
                        let mut attrs = Vec::new();
                        while let Tok::Attr(attr) = self.peek().clone() {
                            self.pos += 1;
                            attrs.push(attr);
                        }
                        program.inputs.push(Input {
                            name,
                            default,
                            label,
                            attrs,
                            span,
                        });
                    }
                    "port" => {
                        let (name, expr, label) = self.named_expr("the port's name")?;
                        program.ports.push(Port {
                            name,
                            expr,
                            label,
                            span,
                        });
                    }
                    "component" => {
                        let component = self.component(span)?;
                        program.components.push(component);
                        continue;
                    }
                    "part" => program.parts.push(self.part(span)?),
                    "show" => {
                        let mut names = vec![self.ident("a step name to show")?];
                        while self.eat(&Tok::Comma) {
                            names.push(self.ident("a step name to show")?);
                        }
                        program.outputs.push(Output::Show { names, span });
                    }
                    "export" => {
                        let expr = self.expr()?;
                        match self.peek() {
                            Tok::Ident(w) if w == "as" => self.pos += 1,
                            other => {
                                return Err(self.error(format!(
                                    "expected `as \"file name\"`, found {}",
                                    other.describe()
                                )));
                            }
                        }
                        let file = self.text("the file name")?;
                        program.outputs.push(Output::Export { expr, file, span });
                    }
                    "mark" => {
                        let expr = self.expr()?;
                        match self.peek() {
                            Tok::Ident(w) if w == "for" => self.pos += 1,
                            other => {
                                return Err(self.error(format!(
                                    "expected `for` and the settings it leads to, found {}",
                                    other.describe()
                                )));
                            }
                        }
                        let mut settings = vec![self.ident("a setting's name")?];
                        while self.eat(&Tok::Comma) {
                            settings.push(self.ident("a setting's name")?);
                        }
                        let label = match self.peek().clone() {
                            Tok::Str(s) => {
                                self.pos += 1;
                                Some(s)
                            }
                            _ => None,
                        };
                        program.outputs.push(Output::Mark {
                            expr,
                            settings,
                            label,
                            span,
                        });
                    }
                    "print" => {
                        let expr = self.expr()?;
                        let printer = match self.peek() {
                            Tok::Ident(w) if w == "with" => {
                                self.pos += 1;
                                Some(self.expr()?)
                            }
                            _ => None,
                        };
                        program.outputs.push(Output::Print {
                            expr,
                            printer,
                            span,
                            part: None,
                        });
                    }
                    other => {
                        return Err(ParseError::at(
                            span,
                            format!(
                                "`{other}` isn't a statement; to define a step write `{other} = …`"
                            ),
                        ));
                    }
                }
            }
            self.end_of_statement()?;
        }
    }

    /// `name = expression "Label"` (after `input` or `port`).
    fn named_expr(&mut self, what: &str) -> R<(String, Expr, Option<String>)> {
        let (name, span) = self.ident(what)?;
        self.plain_name(&name, span)?;
        self.expect(&Tok::Eq, "`=`")?;
        let expr = self.expr()?;
        let label = match self.peek().clone() {
            Tok::Str(s) => {
                self.pos += 1;
                Some(s)
            }
            _ => None,
        };
        Ok((name, expr, label))
    }

    /// A name for a step, setting, component or part: not a reserved word, no dot (dotted names
    /// are parts' own steps).
    fn plain_name(&self, name: &str, span: Span) -> R<()> {
        if RESERVED.contains(&name) {
            return Err(ParseError::at(
                span,
                format!("`{name}` is a reserved word; pick another name"),
            ));
        }
        if name.contains('.') {
            return Err(ParseError::at(
                span,
                format!("`{name}`: a name can't contain a dot (`main.end_out` is a part's step)"),
            ));
        }
        Ok(())
    }

    /// `component name "Label"`, its statements, `end`.
    fn component(&mut self, span: Span) -> R<Component> {
        let (name, name_span) = self.ident("the component's name")?;
        self.plain_name(&name, name_span)?;
        let label = match self.peek().clone() {
            Tok::Str(s) => {
                self.pos += 1;
                Some(s)
            }
            _ => None,
        };
        self.end_of_statement()?;
        let outer_group = self.group.take();
        let mut body = Program::default();
        self.statements(&mut body, Some(&name))?;
        self.group = outer_group;
        Ok(Component {
            name,
            label,
            body,
            span,
        })
    }

    /// `part name = component(setting: value, input: expression, …)`.
    fn part(&mut self, span: Span) -> R<Part> {
        let start = self
            .tokens
            .get(self.pos.saturating_sub(1))
            .map_or(0, |t| t.start);
        let (name, name_span) = self.ident("the part's name")?;
        self.plain_name(&name, name_span)?;
        self.expect(&Tok::Eq, "`=` and a component, like `part top = shade()`")?;
        let (component, _) = self.ident("the component it's made from")?;
        self.expect(&Tok::LParen, "`(` after the component's name")?;
        let mut args: Vec<PartArg> = Vec::new();
        while *self.peek() != Tok::RParen {
            let (arg, arg_span) = self.ident("a setting's name, like `shape: \"bell\"`")?;
            if args.iter().any(|a| a.name == arg) {
                return Err(ParseError::at(arg_span, format!("`{arg}` is given twice")));
            }
            self.expect(&Tok::Colon, "`:` after the setting's name")?;
            let from = self.pos;
            let value_start = self.token().map_or(0, |t| t.start);
            let value = match self.part_literal()? {
                Some(v) => v,
                None => {
                    self.pos = from;
                    PartValue::Expr(self.pipeline()?.expr)
                }
            };
            let value_end = self
                .tokens
                .get(self.pos.saturating_sub(1))
                .map_or(value_start, |t| t.end);
            args.push(PartArg {
                name: arg,
                span: arg_span,
                value,
                range: (value_start, value_end),
            });
            if !self.eat(&Tok::Comma) {
                break;
            }
        }
        let close = self.expect(&Tok::RParen, "`)` to close the part")?.start;
        // The statement runs to the end of its line, newline included.
        let after = self.src.get(close..).and_then(|s| s.find('\n'));
        let end = after.map_or(self.src.len(), |p| close + p + 1);
        Ok(Part {
            name,
            component,
            args,
            span,
            range: (start, end),
            close,
        })
    }

    /// A setting's value written in a part: a number (with its unit), true/false, text or a
    /// list of numbers, followed by `,` or `)`. Anything else is an expression (`None`, and
    /// nothing is used up that matters: the caller starts again).
    fn part_literal(&mut self) -> R<Option<PartValue>> {
        let value = match self.peek().clone() {
            Tok::Minus => {
                if let Tok::Number(n) = self.peek_at(1).clone() {
                    self.pos += 2;
                    Literal::Number(-n)
                } else {
                    return Ok(None);
                }
            }
            Tok::Number(n) => {
                self.pos += 1;
                Literal::Number(n)
            }
            Tok::Str(s) => {
                self.pos += 1;
                Literal::Text(s)
            }
            Tok::Ident(w) if w == "true" || w == "false" => {
                self.pos += 1;
                Literal::Bool(w == "true")
            }
            Tok::LBracket => match self.list_literal(false) {
                Ok(items) => Literal::List(items),
                Err(_) => return Ok(None),
            },
            _ => return Ok(None),
        };
        let unit = if matches!(value, Literal::List(_)) {
            Unit::None
        } else {
            self.unit()
        };
        if matches!(self.peek(), Tok::Comma | Tok::RParen) {
            Ok(Some(PartValue::Literal { value, unit }))
        } else {
            Ok(None)
        }
    }

    fn binding(&mut self) -> R<Binding> {
        let (name, span) = self.ident("a step name")?;
        self.plain_name(&name, span)?;
        self.expect(&Tok::Eq, "`=`")?;
        let expr = self.expr()?;
        Ok(Binding { name, expr, span })
    }

    fn param(&mut self, span: Span) -> R<Param> {
        let (name, name_span) = self.ident("the setting's name")?;
        self.plain_name(&name, name_span)?;
        self.expect(&Tok::Eq, "`=` and a value")?;

        let value_start = self.token().map_or(0, |t| t.start);
        let value = match self.peek().clone() {
            Tok::Minus => {
                self.pos += 1;
                match self.peek().clone() {
                    Tok::Number(n) => {
                        self.pos += 1;
                        Literal::Number(-n)
                    }
                    other => {
                        return Err(self.error(format!(
                            "expected a number after `-`, found {}",
                            other.describe()
                        )));
                    }
                }
            }
            Tok::Number(n) => {
                self.pos += 1;
                Literal::Number(n)
            }
            Tok::Str(s) => {
                self.pos += 1;
                Literal::Text(s)
            }
            Tok::Ident(w) if w == "true" || w == "false" => {
                self.pos += 1;
                Literal::Bool(w == "true")
            }
            Tok::LBracket => Literal::List(self.list_literal(false)?),
            other => {
                return Err(self.error(format!(
                    "a setting's value must be a number, true/false, text or a list, found {}",
                    other.describe()
                )));
            }
        };
        let value_end = self
            .tokens
            .get(self.pos.saturating_sub(1))
            .map_or(value_start, |t| t.end);
        let is_list = matches!(value, Literal::List(_));
        let unit = if is_list { Unit::None } else { self.unit() };

        let mut param = Param {
            name,
            value,
            unit,
            range: None,
            step: None,
            choices: None,
            label: None,
            group: self.group.clone(),
            attrs: Vec::new(),
            when: None,
            span,
            value_range: (value_start, value_end),
            part: None,
        };
        loop {
            match self.peek().clone() {
                Tok::Newline | Tok::Eof => break,
                Tok::Ident(w) if is_list && (w == "in" || w == "step" || w == "of") => {
                    return Err(self.error(format!(
                        "a list setting takes a \"Label\" and @attributes, not `{w}`"
                    )));
                }
                Tok::Ident(w) if w == "in" => {
                    let span = self.span();
                    self.pos += 1;
                    let lo = self.signed_number("the range start")?;
                    self.expect(&Tok::DotDot, "`..` between the range ends")?;
                    let hi = self.signed_number("the range end")?;
                    if lo > hi {
                        return Err(ParseError::at(
                            span,
                            format!("the range {lo}..{hi} runs backwards"),
                        ));
                    }
                    param.range = Some((lo, hi));
                }
                Tok::Ident(w) if w == "step" => {
                    self.pos += 1;
                    param.step = Some(self.signed_number("the step size")?);
                }
                Tok::Ident(w) if w == "of" => {
                    self.pos += 1;
                    param.choices = Some(self.choices()?);
                }
                Tok::Ident(w) if w == "when" => {
                    if param.when.is_some() {
                        return Err(self.error("a setting takes one `when`"));
                    }
                    self.pos += 1;
                    let mut when = self.condition()?;
                    while matches!(self.peek(), Tok::Ident(w) if w == "and") {
                        self.pos += 1;
                        when.also.push(self.condition()?);
                    }
                    param.when = Some(when);
                }
                Tok::Str(label) => {
                    self.pos += 1;
                    param.label = Some(label);
                }
                Tok::Attr(attr) => {
                    self.pos += 1;
                    param.attrs.push(attr);
                }
                other => {
                    return Err(self.error(format!(
                        "unexpected {} in this setting (expected `in a..b`, `step s`, `of [...]`, `when …`, a \"Label\" or @attribute)",
                        other.describe()
                    )));
                }
            }
        }
        Ok(param)
    }

    fn unit(&mut self) -> Unit {
        match self.peek().clone() {
            Tok::Percent => {
                self.pos += 1;
                Unit::Percent
            }
            Tok::Ident(w) => match Unit::from_word(&w) {
                Some(u) => {
                    self.pos += 1;
                    u
                }
                None => Unit::None,
            },
            _ => Unit::None,
        }
    }

    fn signed_number(&mut self, what: &str) -> R<f64> {
        let negative = self.eat(&Tok::Minus);
        match self.peek().clone() {
            Tok::Number(n) => {
                self.pos += 1;
                Ok(if negative { -n } else { n })
            }
            other => Err(self.error(format!("expected {what}, found {}", other.describe()))),
        }
    }

    /// A list setting's value: numbers, or rows of numbers (one level of nesting), as typed.
    fn list_literal(&mut self, row: bool) -> R<Vec<Literal>> {
        self.expect(&Tok::LBracket, "`[`")?;
        let mut out = Vec::new();
        while *self.peek() != Tok::RBracket {
            let item = match self.peek().clone() {
                Tok::LBracket if !row => {
                    let items = self.list_literal(true)?;
                    if items.is_empty() {
                        return Err(self.error("a row of a list setting needs a number at least"));
                    }
                    Literal::List(items)
                }
                Tok::Number(_) | Tok::Minus => Literal::Number(self.signed_number("a number")?),
                other => {
                    let what = if row {
                        "a number"
                    } else {
                        "a number or a row of numbers `[…]`"
                    };
                    return Err(self.error(format!(
                        "a list setting holds numbers or rows of numbers: expected {what}, found {}",
                        other.describe()
                    )));
                }
            };
            out.push(item);
            if !self.eat(&Tok::Comma) {
                break;
            }
        }
        self.expect(&Tok::RBracket, "`]` to end the list")?;
        if !row
            && out.iter().any(|v| matches!(v, Literal::List(_)))
            && out.iter().any(|v| !matches!(v, Literal::List(_)))
        {
            return Err(self.error("a list setting holds numbers or rows of numbers, not both"));
        }
        Ok(out)
    }

    /// `[not] NAME [= value | = [values]]` after `when` (or after `and`).
    fn condition(&mut self) -> R<Condition> {
        let not = matches!(self.peek(), Tok::Ident(w) if w == "not");
        if not {
            self.pos += 1;
        }
        let name = match self.peek().clone() {
            Tok::Ident(n) => {
                self.pos += 1;
                n
            }
            other => {
                return Err(self.error(format!(
                    "expected the name of a setting after `when`, found {}",
                    other.describe()
                )));
            }
        };
        let mut values = Vec::new();
        if self.eat(&Tok::Eq) {
            if *self.peek() == Tok::LBracket {
                values = self.choices()?;
            } else {
                let negative = self.eat(&Tok::Minus);
                values.push(match self.peek().clone() {
                    Tok::Str(s) => Literal::Text(s),
                    Tok::Number(n) => Literal::Number(if negative { -n } else { n }),
                    Tok::Ident(w) if w == "true" => Literal::Bool(true),
                    Tok::Ident(w) if w == "false" => Literal::Bool(false),
                    Tok::Ident(w) => Literal::Text(w),
                    other => {
                        return Err(self.error(format!(
                            "expected a value after `when {name} =`, found {}",
                            other.describe()
                        )));
                    }
                });
                self.pos += 1;
            }
        }
        Ok(Condition {
            name,
            values,
            not,
            also: Vec::new(),
        })
    }

    fn choices(&mut self) -> R<Vec<Literal>> {
        self.expect(&Tok::LBracket, "`[` to start the list of choices")?;
        let mut out = Vec::new();
        while *self.peek() != Tok::RBracket {
            out.push(match self.peek().clone() {
                Tok::Str(s) => Literal::Text(s),
                Tok::Ident(w) => Literal::Text(w),
                Tok::Number(n) => Literal::Number(n),
                other => return Err(self.error(format!("expected a choice, found {}", other.describe()))),
            });
            self.pos += 1;
            if !self.eat(&Tok::Comma) {
                break;
            }
        }
        self.expect(&Tok::RBracket, "`]` to end the list of choices")?;
        Ok(out)
    }

    // ----------------------------------------------------------------- expressions

    fn expr(&mut self) -> R<Expr> {
        Ok(self.pipeline()?.expr)
    }

    /// `a |> f(x) |> g` is `g(f(a, x))`. A pipe may start the next line: `wall\n  |> cap()`.
    fn pipeline(&mut self) -> R<Node> {
        let mut lhs = self.additive()?;
        loop {
            let mut ahead = 0;
            while *self.peek_at(ahead) == Tok::Newline {
                ahead += 1;
            }
            if *self.peek_at(ahead) != Tok::Pipe {
                return Ok(lhs);
            }
            self.pos += ahead + 1;
            let (name, span) = self.ident("a step after `|>`")?;
            let mut depth = lhs.depth;
            let mut args = vec![Arg {
                name: None,
                value: lhs.expr,
            }];
            if *self.peek() == Tok::LParen {
                let (more, more_depth) = self.call_args()?;
                args.extend(more);
                depth = depth.max(more_depth);
            }
            lhs = node(Expr::Call { name, args, span }, depth + 1)?;
        }
    }

    fn additive(&mut self) -> R<Node> {
        let mut lhs = self.multiplicative()?;
        loop {
            let op = match self.peek() {
                Tok::Plus => BinOp::Add,
                Tok::Minus => BinOp::Sub,
                _ => return Ok(lhs),
            };
            let span = self.span();
            self.pos += 1;
            let rhs = self.multiplicative()?;
            lhs = binary(op, lhs, rhs, span)?;
        }
    }

    fn multiplicative(&mut self) -> R<Node> {
        let mut lhs = self.unary()?;
        loop {
            let op = match self.peek() {
                Tok::Star => BinOp::Mul,
                Tok::Slash => BinOp::Div,
                _ => return Ok(lhs),
            };
            let span = self.span();
            self.pos += 1;
            let rhs = self.unary()?;
            lhs = binary(op, lhs, rhs, span)?;
        }
    }

    /// Minus binds looser than `^`, as in maths: `-t^2` is `-(t^2)`. Every nested expression
    /// passes through here, so this is also where runaway nesting is stopped.
    fn unary(&mut self) -> R<Node> {
        if self.nesting >= MAX_DEPTH {
            return Err(self.error("this expression is nested too deeply"));
        }
        self.nesting += 1;
        let out = if *self.peek() == Tok::Minus {
            let span = self.span();
            self.pos += 1;
            self.unary().and_then(|inner| {
                node(
                    Expr::Neg {
                        expr: Box::new(inner.expr),
                        span,
                    },
                    inner.depth + 1,
                )
            })
        } else {
            self.power()
        };
        self.nesting -= 1;
        out
    }

    /// `^` groups to the right: `2^3^2` is `2^(3^2)`.
    fn power(&mut self) -> R<Node> {
        let base = self.primary()?;
        if *self.peek() != Tok::Caret {
            return Ok(base);
        }
        let span = self.span();
        self.pos += 1;
        let exponent = self.unary()?;
        binary(BinOp::Pow, base, exponent, span)
    }

    fn primary(&mut self) -> R<Node> {
        let span = self.span();
        let leaf = |expr| Ok(Node { expr, depth: 1 });
        match self.peek().clone() {
            Tok::Number(n) => {
                self.pos += 1;
                let unit = self.unit();
                leaf(Expr::Number {
                    value: unit.to_base(n),
                    span,
                })
            }
            Tok::Str(s) => {
                self.pos += 1;
                leaf(Expr::Text { value: s, span })
            }
            Tok::Ident(w) if w == "true" || w == "false" => {
                self.pos += 1;
                leaf(Expr::Bool {
                    value: w == "true",
                    span,
                })
            }
            Tok::Ident(name) => {
                self.pos += 1;
                if *self.peek() == Tok::LParen {
                    let (args, depth) = self.call_args()?;
                    node(Expr::Call { name, args, span }, depth + 1)
                } else {
                    leaf(Expr::Ident { name, span })
                }
            }
            Tok::LBracket => {
                self.pos += 1;
                let mut items = Vec::new();
                let mut depth = 0;
                while *self.peek() != Tok::RBracket {
                    let item = self.pipeline()?;
                    depth = depth.max(item.depth);
                    items.push(item.expr);
                    if !self.eat(&Tok::Comma) {
                        break;
                    }
                }
                self.expect(&Tok::RBracket, "`]` to close the list")?;
                node(Expr::List { items, span }, depth + 1)
            }
            Tok::LParen => {
                self.pos += 1;
                let inner = self.pipeline()?;
                self.expect(&Tok::RParen, "`)`")?;
                Ok(inner)
            }
            other => Err(self.error(format!("expected a value, found {}", other.describe()))),
        }
    }

    /// `(a, b, name: c)`: the arguments and the depth of the deepest one.
    fn call_args(&mut self) -> R<(Vec<Arg>, u32)> {
        self.expect(&Tok::LParen, "`(`")?;
        let mut args = Vec::new();
        let mut depth = 0;
        let mut named_seen = false;
        while *self.peek() != Tok::RParen {
            let name = if matches!(self.peek(), Tok::Ident(_)) && *self.peek_at(1) == Tok::Colon {
                let (name, _) = self.ident("an argument name")?;
                self.pos += 1; // the colon
                named_seen = true;
                Some(name)
            } else if named_seen {
                return Err(
                    self.error("unnamed values must come before named ones (`name: value`)")
                );
            } else {
                None
            };
            let value = self.pipeline()?;
            depth = depth.max(value.depth);
            args.push(Arg {
                name,
                value: value.expr,
            });
            if !self.eat(&Tok::Comma) {
                break;
            }
        }
        self.expect(&Tok::RParen, "`)` to close the call")?;
        Ok((args, depth))
    }
}

/// The deepest an expression may nest (brackets, operators, pipes). Real recipes stay far
/// below this; the limit keeps hostile input from overflowing the stack.
const MAX_DEPTH: u32 = 128;

/// An expression plus the depth of its tree, so no expression can grow deeper than
/// [`MAX_DEPTH`] (evaluating and dropping trees is recursive).
struct Node {
    expr: Expr,
    depth: u32,
}

fn node(expr: Expr, depth: u32) -> R<Node> {
    if depth > MAX_DEPTH {
        return Err(ParseError::at(
            expr.span(),
            "this expression is too long or nested too deeply; split it into named steps",
        ));
    }
    Ok(Node { expr, depth })
}

fn binary(op: BinOp, lhs: Node, rhs: Node, span: Span) -> R<Node> {
    let depth = lhs.depth.max(rhs.depth) + 1;
    node(
        Expr::Binary {
            op,
            lhs: Box::new(lhs.expr),
            rhs: Box::new(rhs.expr),
            span,
        },
        depth,
    )
}
