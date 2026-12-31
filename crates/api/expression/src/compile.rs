//! 式の字句解析と評価。

use super::{ExpressionEvalContext, ExpressionHostVTable};
use zexium_shared_abi::StrRef;
use zexium_shared_abi::num;

#[derive(Clone, Debug, PartialEq)]
pub enum Token {
    Number(f32),
    Variable(String),
    PropRef(String),
    Func(String),
    Plus,
    Minus,
    Multiply,
    Divide,
    Modulo,
    LParen,
    RParen,
    Comma,
}

#[derive(Clone, Debug)]
pub struct CompiledExpression {
    pub rpn: Vec<Token>,
}

fn tokenize(expr: &str) -> Result<Vec<Token>, String> {
    let mut tokens = Vec::new();
    let chars: Vec<char> = expr.chars().collect();
    let len = chars.len();
    let at = |index: usize| chars.get(index).copied().unwrap_or('\0');
    let mut i = 0;

    while i < len {
        let c = at(i);
        if c.is_whitespace() {
            i += 1;
            continue;
        }

        if c.is_ascii_digit() || (c == '.' && i + 1 < len && at(i + 1).is_ascii_digit()) {
            let start = i;
            while i < len && (at(i).is_ascii_digit() || at(i) == '.') {
                i += 1;
            }
            let s: String = chars.iter().take(i).skip(start).collect();
            let num: f32 = s
                .parse()
                .map_err(|e| format!("Invalid number '{s}': {e}"))?;
            tokens.push(Token::Number(num));
            continue;
        }

        if c.is_alphabetic() || c == '_' {
            let start = i;
            while i < len && (at(i).is_alphanumeric() || at(i) == '_') {
                i += 1;
            }
            let ident: String = chars.iter().take(i).skip(start).collect();

            if ident == "prop" {
                while i < len && at(i).is_whitespace() {
                    i += 1;
                }
                if i < len && at(i) == '(' {
                    i += 1;
                    while i < len && at(i).is_whitespace() {
                        i += 1;
                    }
                    if i < len && (at(i) == '\'' || at(i) == '"') {
                        let quote = at(i);
                        i += 1;
                        let p_start = i;
                        while i < len && at(i) != quote {
                            i += 1;
                        }
                        let prop_name: String = chars.iter().take(i).skip(p_start).collect();
                        if i < len && at(i) == quote {
                            i += 1;
                        }
                        while i < len && at(i).is_whitespace() {
                            i += 1;
                        }
                        if i < len && at(i) == ')' {
                            i += 1;
                        }
                        tokens.push(Token::PropRef(prop_name));
                        continue;
                    }
                }
            }

            // 関数判定
            let mut peek = i;
            while peek < len && at(peek).is_whitespace() {
                peek += 1;
            }
            if peek < len && at(peek) == '(' {
                tokens.push(Token::Func(ident));
            } else {
                tokens.push(Token::Variable(ident));
            }
            continue;
        }

        match c {
            '+' => tokens.push(Token::Plus),
            '-' => tokens.push(Token::Minus),
            '*' => tokens.push(Token::Multiply),
            '/' => tokens.push(Token::Divide),
            '%' => tokens.push(Token::Modulo),
            '(' => tokens.push(Token::LParen),
            ')' => tokens.push(Token::RParen),
            ',' => tokens.push(Token::Comma),
            _ => return Err(format!("Unexpected character: '{c}'")),
        }
        i += 1;
    }

    Ok(tokens)
}

const fn precedence(token: &Token) -> i32 {
    match token {
        Token::Plus | Token::Minus => 1,
        Token::Multiply | Token::Divide | Token::Modulo => 2,
        _ => 0,
    }
}

// Shunting-yard アルゴリズムで中置記法から逆ポーランド記法 (RPN) へ変換
fn to_rpn(tokens: &[Token]) -> Result<Vec<Token>, String> {
    let mut output = Vec::new();
    let mut op_stack = Vec::new();

    let mut prev_is_op = true;

    for token in tokens {
        match token {
            Token::Number(_) | Token::Variable(_) | Token::PropRef(_) => {
                output.push(token.clone());
                prev_is_op = false;
            }
            Token::Func(_) => {
                op_stack.push(token.clone());
                prev_is_op = true;
            }
            Token::Comma => {
                while let Some(top) = op_stack.pop_if(|top| *top != Token::LParen) {
                    output.push(top);
                }
                prev_is_op = true;
            }
            Token::Plus | Token::Minus | Token::Multiply | Token::Divide | Token::Modulo => {
                // 単項マイナスの処理 (0 - x)
                if *token == Token::Minus && prev_is_op {
                    output.push(Token::Number(0.0));
                }

                let p = precedence(token);
                while let Some(top) =
                    op_stack.pop_if(|top| *top != Token::LParen && precedence(top) >= p)
                {
                    output.push(top);
                }
                op_stack.push(token.clone());
                prev_is_op = true;
            }
            Token::LParen => {
                op_stack.push(Token::LParen);
                prev_is_op = true;
            }
            Token::RParen => {
                let mut found_lparen = false;
                while let Some(top) = op_stack.pop() {
                    if top == Token::LParen {
                        found_lparen = true;
                        break;
                    }
                    output.push(top);
                }
                if !found_lparen {
                    return Err("Mismatched parentheses".to_string());
                }
                if let Some(func) = op_stack.pop_if(|top| matches!(top, Token::Func(_))) {
                    output.push(func);
                }
                prev_is_op = false;
            }
        }
    }

    while let Some(top) = op_stack.pop() {
        if top == Token::LParen || top == Token::RParen {
            return Err("Mismatched parentheses".to_string());
        }
        output.push(top);
    }

    Ok(output)
}

impl CompiledExpression {
    /// # Errors
    ///
    /// 式の構文が不正な場合。
    pub fn parse(expr: &str) -> Result<Self, String> {
        let tokens = tokenize(expr)?;
        let rpn = to_rpn(&tokens)?;
        Ok(Self { rpn })
    }

    #[must_use]
    pub fn evaluate(
        &self,
        ctx: &ExpressionEvalContext,
        host: Option<&ExpressionHostVTable>,
    ) -> f32 {
        let mut stack: Vec<f32> = Vec::new();

        for token in &self.rpn {
            match token {
                Token::Number(val) => stack.push(*val),
                Token::Variable(var) => stack.push(variable(ctx, host, var)),
                Token::PropRef(name) => stack.push(property(ctx, host, name)),
                Token::Plus => binary(&mut stack, [0.0, 0.0], |a, b| a + b),
                Token::Minus => binary(&mut stack, [0.0, 0.0], |a, b| a - b),
                Token::Multiply => binary(&mut stack, [1.0, 1.0], |a, b| a * b),
                Token::Divide => binary(&mut stack, [0.0, 1.0], |a, b| {
                    if b.abs() <= 1e-7 { 0.0 } else { a / b }
                }),
                Token::Modulo => binary(&mut stack, [0.0, 1.0], |a, b| {
                    if b.abs() <= 1e-7 { 0.0 } else { a % b }
                }),
                Token::Func(name) => call(&mut stack, &name.to_lowercase()),
                Token::LParen | Token::RParen | Token::Comma => {}
            }
        }

        stack.pop().unwrap_or(ctx.current_value)
    }
}

/// 名前をホストのプロパティとして解決する。
fn property(ctx: &ExpressionEvalContext, host: Option<&ExpressionHostVTable>, name: &str) -> f32 {
    host.map_or(0.0, |h| {
        let str_ref = StrRef {
            ptr: name.as_ptr(),
            len: name.len(),
        };
        unsafe { (h.get_property)(ctx.object_id, str_ref, 0.0) }
    })
}

/// 組み込みの変数。ほかの名前はプロパティ。
fn variable(ctx: &ExpressionEvalContext, host: Option<&ExpressionHostVTable>, name: &str) -> f32 {
    match name {
        "time" | "t" => num::narrow(ctx.time_seconds),
        "frame" | "f" => num::real_signed(ctx.frame),
        "value" | "val" | "v" => ctx.current_value,
        "fps" => host.map_or(30.0, |h| unsafe { (h.get_fps)() }),
        "pi" | "PI" => std::f32::consts::PI,
        _ => property(ctx, host, name),
    }
}

/// 右辺、左辺の順に取り出して結果を積む。`empty` は値が足りないときの左辺と右辺。
fn binary(stack: &mut Vec<f32>, empty: [f32; 2], apply: impl FnOnce(f32, f32) -> f32) {
    let right = stack.pop().unwrap_or(empty[1]);
    let left = stack.pop().unwrap_or(empty[0]);
    stack.push(apply(left, right));
}

fn unary(stack: &mut Vec<f32>, apply: impl FnOnce(f32) -> f32) {
    let value = stack.pop().unwrap_or(0.0);
    stack.push(apply(value));
}

/// 未知の関数は何もしない。
fn call(stack: &mut Vec<f32>, name: &str) {
    match name {
        "sin" => unary(stack, f32::sin),
        "cos" => unary(stack, f32::cos),
        "tan" => unary(stack, f32::tan),
        "abs" => unary(stack, f32::abs),
        "sqrt" => unary(stack, |a| a.max(0.0).sqrt()),
        "floor" => unary(stack, f32::floor),
        "ceil" => unary(stack, f32::ceil),
        "min" => binary(stack, [0.0, 0.0], f32::min),
        "max" => binary(stack, [0.0, 0.0], f32::max),
        "clamp" => {
            let max = stack.pop().unwrap_or(1.0);
            let min = stack.pop().unwrap_or(0.0);
            unary(stack, |value| value.clamp(min, max));
        }
        _ => {}
    }
}
