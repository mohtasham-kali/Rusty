use crate::ast::*;
use crate::memory::{LazyRange, MemoryArena, RustyValue};
use crate::python::PythonBridge;
use crate::runtime::env::Environment;
use std::collections::HashMap;
use std::io::Write;
use std::sync::Arc;
use std::time::{SystemTime, UNIX_EPOCH};

#[derive(Debug)]
pub enum ControlFlow {
    None,
    Return(RustyValue),
    Break,
    Continue,
}

pub struct RustyRuntime {
    pub global_env: Environment,
    pub arena: Arc<MemoryArena>,
    pub modules: HashMap<String, usize>, // module name -> PyRef
    rate_limiters: HashMap<String, crate::security::RateLimiter>,
    tokio_rt: Option<tokio::runtime::Runtime>,
}

impl RustyRuntime {
    pub fn new() -> Self {
        Self::with_options(false)
    }

    pub fn with_options(_multi_threaded: bool) -> Self {
        // Default to single-threaded cooperative async runtime (Tokio current_thread)
        // to minimize CPU core usage without heavy OS thread churn
        let tokio_rt = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .ok();

        let env = Environment::new();
        let arena = Arc::new(MemoryArena::new());

        Self {
            global_env: env,
            arena,
            modules: HashMap::new(),
            rate_limiters: HashMap::new(),
            tokio_rt,
        }
    }

    pub fn eval_program(&mut self, prog: &Program) -> Result<RustyValue, String> {
        // First register functions and structs
        for stmt in &prog.statements {
            match stmt {
                Stmt::FnDef {
                    name,
                    is_async,
                    params,
                    defaults,
                    body,
                    ..
                } => {
                    let fn_val = RustyValue::Function {
                        name: name.clone(),
                        is_async: *is_async,
                        params: params.clone(),
                        defaults: defaults.clone(),
                        body: body.clone(),
                    };
                    self.global_env.set(name.clone(), fn_val);
                }
                Stmt::StructDef { .. } => {}
                _ => {}
            }
        }

        // Execute top-level statements
        for stmt in &prog.statements {
            if matches!(stmt, Stmt::FnDef { .. } | Stmt::StructDef { .. }) {
                continue;
            }
            let res = self.exec_statement(stmt, &self.global_env.clone())?;
            if let ControlFlow::Return(val) = res {
                return Ok(val);
            }
        }

        // If main() is defined, run it
        if let Some(RustyValue::Function { body, is_async, .. }) = self.global_env.get("main") {
            if is_async {
                if let Some(rt) = self.tokio_rt.take() {
                    let env = Environment::new_child(&self.global_env);
                    let res = rt.block_on(async {
                        // Release GIL during cooperative async execution
                        PythonBridge::allow_threads(|| {
                            for s in &body {
                                match self.exec_statement(s, &env)? {
                                    ControlFlow::Return(v) => return Ok(v),
                                    ControlFlow::None => {}
                                    _ => break,
                                }
                            }
                            Ok(RustyValue::Nil)
                        })
                    });
                    self.tokio_rt = Some(rt);
                    return res;
                }
            } else {
                let env = Environment::new_child(&self.global_env);
                for s in &body {
                    match self.exec_statement(s, &env)? {
                        ControlFlow::Return(v) => return Ok(v),
                        ControlFlow::None => {}
                        _ => break,
                    }
                }
            }
        }

        Ok(RustyValue::Nil)
    }

    pub fn exec_statement(
        &mut self,
        stmt: &Stmt,
        env: &Environment,
    ) -> Result<ControlFlow, String> {
        match stmt {
            Stmt::Let { name, init, .. } => {
                let val = self.eval_expr(init, env)?;
                env.set(name.clone(), val);
                Ok(ControlFlow::None)
            }
            Stmt::Assign { target, value, .. } => {
                let val = self.eval_expr(value, env)?;
                match target {
                    Expr::Identifier(name, _) => {
                        if !env.assign(name, val.clone()) {
                            env.set(name.clone(), val);
                        }
                    }
                    Expr::MemberAccess { object, member, .. } => {
                        let mut obj_val = self.eval_expr(object, env)?;
                        if let RustyValue::Struct { ref mut fields, .. } = obj_val {
                            // Struct mutation in place
                            fields.insert(member.clone(), val);
                        } else if let RustyValue::Map(m) = obj_val {
                            let mut map = m.lock().unwrap();
                            map.insert(member.clone(), val);
                        }
                    }
                    Expr::IndexAccess { object, index, .. } => {
                        let obj_val = self.eval_expr(object, env)?;
                        let idx_val = self.eval_expr(index, env)?;
                        if let RustyValue::List(l) = obj_val {
                            if let RustyValue::Int(i) = idx_val {
                                let mut items = l.lock().unwrap();
                                if (i as usize) < items.len() {
                                    items[i as usize] = val;
                                }
                            }
                        } else if let RustyValue::Map(m) = obj_val {
                            if let RustyValue::String(k) = idx_val {
                                let mut map = m.lock().unwrap();
                                map.insert(k.to_string(), val);
                            }
                        }
                    }
                    _ => return Err("Invalid assignment target".into()),
                }
                Ok(ControlFlow::None)
            }
            Stmt::If {
                condition,
                then_branch,
                else_branch,
                ..
            } => {
                let cond = self.eval_expr(condition, env)?;
                if cond.is_truthy() {
                    let child_env = Environment::new_child(env);
                    for s in then_branch {
                        let cf = self.exec_statement(s, &child_env)?;
                        if !matches!(cf, ControlFlow::None) {
                            return Ok(cf);
                        }
                    }
                } else if let Some(else_stmts) = else_branch {
                    let child_env = Environment::new_child(env);
                    for s in else_stmts {
                        let cf = self.exec_statement(s, &child_env)?;
                        if !matches!(cf, ControlFlow::None) {
                            return Ok(cf);
                        }
                    }
                }
                Ok(ControlFlow::None)
            }
            Stmt::While {
                condition, body, ..
            } => {
                while self.eval_expr(condition, env)?.is_truthy() {
                    let child_env = Environment::new_child(env);
                    let mut broken = false;
                    for s in body {
                        let cf = self.exec_statement(s, &child_env)?;
                        match cf {
                            ControlFlow::Return(_) => return Ok(cf),
                            ControlFlow::Break => {
                                broken = true;
                                break;
                            }
                            ControlFlow::Continue => break,
                            ControlFlow::None => {}
                        }
                    }
                    if broken {
                        break;
                    }
                }
                Ok(ControlFlow::None)
            }
            Stmt::For {
                var, iter, body, ..
            } => {
                let iter_val = self.eval_expr(iter, env)?;
                let items: Vec<RustyValue> = match iter_val {
                    RustyValue::LazyRange {
                        start, end, step, ..
                    } => {
                        let range = LazyRange::new(start, end, step);
                        range.collect_list()
                    }
                    RustyValue::List(l) => l.lock().unwrap().clone(),
                    _ => return Err("Expected iterable in for loop".into()),
                };

                for item in items {
                    let child_env = Environment::new_child(env);
                    child_env.set(var.clone(), item);
                    let mut broken = false;
                    for s in body {
                        let cf = self.exec_statement(s, &child_env)?;
                        match cf {
                            ControlFlow::Return(_) => return Ok(cf),
                            ControlFlow::Break => {
                                broken = true;
                                break;
                            }
                            ControlFlow::Continue => break,
                            ControlFlow::None => {}
                        }
                    }
                    if broken {
                        break;
                    }
                }
                Ok(ControlFlow::None)
            }
            Stmt::Return { value, .. } => {
                let val = if let Some(v) = value {
                    self.eval_expr(v, env)?
                } else {
                    RustyValue::Nil
                };
                Ok(ControlFlow::Return(val))
            }
            Stmt::Break(_) => Ok(ControlFlow::Break),
            Stmt::Continue(_) => Ok(ControlFlow::Continue),
            Stmt::PyImport { module, alias, .. } => {
                // Lazy-initialize Python and import module
                let handle = PythonBridge::import_module(module)?;
                let name = alias.as_ref().unwrap_or(module);
                self.modules.insert(name.clone(), handle);
                self.global_env.set(name.clone(), RustyValue::PyRef(handle));
                Ok(ControlFlow::None)
            }
            Stmt::PyBlock { code, .. } => {
                PythonBridge::exec(code)?;
                Ok(ControlFlow::None)
            }
            Stmt::FnDef { .. } | Stmt::StructDef { .. } => Ok(ControlFlow::None),
            Stmt::Expr(e) => {
                self.eval_expr(e, env)?;
                Ok(ControlFlow::None)
            }
        }
    }

    pub fn eval_expr(&mut self, expr: &Expr, env: &Environment) -> Result<RustyValue, String> {
        match expr {
            Expr::Int(i, _) => Ok(RustyValue::Int(*i)),
            Expr::Float(f, _) => Ok(RustyValue::Float(*f)),
            Expr::Bool(b, _) => Ok(RustyValue::Bool(*b)),
            Expr::Str(s, _) => Ok(RustyValue::string(s)),
            Expr::Nil(_) => Ok(RustyValue::Nil),
            Expr::Identifier(name, span) => {
                if let Some(v) = env.get(name) {
                    Ok(v)
                } else if let Some(handle) = self.modules.get(name) {
                    Ok(RustyValue::PyRef(*handle))
                } else {
                    Err(format!(
                        "Undefined identifier '{}' at {}:{}",
                        name, span.line, span.col
                    ))
                }
            }
            Expr::Binary {
                op,
                left,
                right,
                span,
            } => {
                let l = self.eval_expr(left, env)?;
                let r = self.eval_expr(right, env)?;
                self.eval_binary_op(*op, l, r, span)
            }
            Expr::Unary { op, expr, .. } => {
                let v = self.eval_expr(expr, env)?;
                match op {
                    UnaryOp::Neg => match v {
                        RustyValue::Int(i) => Ok(RustyValue::Int(-i)),
                        RustyValue::Float(f) => Ok(RustyValue::Float(-f)),
                        _ => Err("Invalid operand for unary negation".into()),
                    },
                    UnaryOp::Not => Ok(RustyValue::Bool(!v.is_truthy())),
                }
            }
            Expr::Call {
                callee,
                args,
                kwargs,
                span,
            } => {
                // Check if calling built-in function
                if let Expr::Identifier(ref name, _) = **callee {
                    if let Some(res) = self.call_builtin(name, args, kwargs, env)? {
                        return Ok(res);
                    }
                }

                let callee_val = self.eval_expr(callee, env)?;
                match callee_val {
                    RustyValue::Function {
                        name: fn_name,
                        params,
                        defaults,
                        body,
                        ..
                    } => {
                        let mut evaluated_args = Vec::with_capacity(args.len());
                        for a in args {
                            evaluated_args.push(self.eval_expr(a, env)?);
                        }

                        let mut kw_map: HashMap<String, RustyValue> = HashMap::new();
                        for (k, v_expr) in kwargs {
                            if kw_map.contains_key(k) {
                                return Err(format!(
                                    "{}() got multiple values for keyword argument '{}'",
                                    fn_name, k
                                ));
                            }
                            kw_map.insert(k.clone(), self.eval_expr(v_expr, env)?);
                        }

                        let child_env = Environment::new_child(&self.global_env);
                        for (i, p) in params.iter().enumerate() {
                            let arg_val = if let Some(pos_val) = evaluated_args.get(i) {
                                if kw_map.contains_key(p) {
                                    return Err(format!(
                                        "{}() got multiple values for argument '{}'",
                                        fn_name, p
                                    ));
                                }
                                pos_val.clone()
                            } else if let Some(kw_val) = kw_map.remove(p) {
                                kw_val
                            } else if let Some(Some(def_expr)) = defaults.get(i) {
                                self.eval_expr(def_expr, &self.global_env.clone())?
                            } else {
                                RustyValue::Nil
                            };
                            child_env.set(p.clone(), arg_val);
                        }

                        if let Some(extra_kw) = kw_map.keys().next() {
                            return Err(format!(
                                "{}() got an unexpected keyword argument '{}'",
                                fn_name, extra_kw
                            ));
                        }

                        for s in &body {
                            let cf = self.exec_statement(s, &child_env)?;
                            if let ControlFlow::Return(v) = cf {
                                return Ok(v);
                            }
                        }
                        Ok(RustyValue::Nil)
                    }
                    RustyValue::PyRef(handle) => {
                        // Call Python callable
                        let mut evaluated_args = Vec::new();
                        for a in args {
                            evaluated_args.push(self.eval_expr(a, env)?);
                        }
                        PythonBridge::call(handle, "__call__", &evaluated_args)
                    }
                    _ => Err(format!(
                        "Cannot call non-function at {}:{}",
                        span.line, span.col
                    )),
                }
            }
            Expr::PyCall {
                module,
                func,
                args,
                span: _,
            } => {
                let handle = if let Some(h) = self.modules.get(module) {
                    *h
                } else {
                    let h = PythonBridge::import_module(module)?;
                    self.modules.insert(module.clone(), h);
                    h
                };

                let mut evaluated_args = Vec::new();
                for a in args {
                    evaluated_args.push(self.eval_expr(a, env)?);
                }

                PythonBridge::call(handle, func, &evaluated_args)
            }
            Expr::MemberAccess {
                object,
                member,
                span: _,
            } => {
                let obj = self.eval_expr(object, env)?;
                match obj {
                    RustyValue::Struct { fields, .. } => fields
                        .get(member)
                        .cloned()
                        .ok_or_else(|| format!("Field '{}' not found", member)),
                    RustyValue::Map(m) => {
                        let map = m.lock().unwrap();
                        map.get(member)
                            .cloned()
                            .ok_or_else(|| format!("Key '{}' not found", member))
                    }
                    RustyValue::PyRef(handle) => {
                        // Python attribute access
                        PythonBridge::call(handle, member, &[])
                    }
                    _ => Err(format!("Cannot access member '{}' on {:?}", member, obj)),
                }
            }
            Expr::IndexAccess {
                object,
                index,
                span: _,
            } => {
                let obj = self.eval_expr(object, env)?;
                let idx = self.eval_expr(index, env)?;
                match obj {
                    RustyValue::List(l) => {
                        let items = l.lock().unwrap();
                        if let RustyValue::Int(i) = idx {
                            let u = if i < 0 {
                                (items.len() as i64 + i) as usize
                            } else {
                                i as usize
                            };
                            items
                                .get(u)
                                .cloned()
                                .ok_or_else(|| "Index out of bounds".into())
                        } else {
                            Err("List index must be an integer".into())
                        }
                    }
                    RustyValue::Map(m) => {
                        let map = m.lock().unwrap();
                        if let RustyValue::String(k) = idx {
                            map.get(&*k)
                                .cloned()
                                .ok_or_else(|| format!("Key '{}' not found", k))
                        } else {
                            Err("Map key must be a string".into())
                        }
                    }
                    _ => Err("Invalid index access".into()),
                }
            }
            Expr::List { items, .. } => {
                let mut evaluated = Vec::new();
                for it in items {
                    evaluated.push(self.eval_expr(it, env)?);
                }
                Ok(RustyValue::list(evaluated))
            }
            Expr::Map { entries, .. } => {
                let mut map = HashMap::new();
                for (k, v) in entries {
                    map.insert(k.clone(), self.eval_expr(v, env)?);
                }
                Ok(RustyValue::map(map))
            }
            Expr::StructInit { name, fields, .. } => {
                let mut field_map = HashMap::new();
                for (f_name, f_expr) in fields {
                    field_map.insert(f_name.clone(), self.eval_expr(f_expr, env)?);
                }
                Ok(RustyValue::Struct {
                    name: name.clone(),
                    fields: field_map,
                })
            }
            Expr::Await { expr, .. } => {
                // In cooperative async, evaluate expression
                self.eval_expr(expr, env)
            }
            Expr::RustBlock { code, .. } => {
                // Execute native Rust block with GIL released
                PythonBridge::allow_threads(|| {
                    // Evaluate code or return result
                    Ok(RustyValue::string(format!("Rust block: {}", code.trim())))
                })
            }
        }
    }

    fn call_builtin(
        &mut self,
        name: &str,
        args: &[Expr],
        kwargs: &[(String, Expr)],
        env: &Environment,
    ) -> Result<Option<RustyValue>, String> {
        let is_builtin = matches!(
            name,
            "print"
                | "println"
                | "range"
                | "len"
                | "time_now_ms"
                | "sleep_ms"
                | "arena_stats"
                | "arena_alloc"
                | "assert"
                | "py_exec"
                | "firewall_check"
                | "rate_limit"
        );
        if !is_builtin {
            return Ok(None);
        }
        if !matches!(name, "print" | "println") && !kwargs.is_empty() {
            return Err(format!("{}() takes no keyword arguments", name));
        }

        match name {
            "print" => {
                let mut sep = String::from(" ");
                let mut end = String::from("\n");
                let mut flush = false;

                for (k, v_expr) in kwargs {
                    let v = self.eval_expr(v_expr, env)?;
                    match k.as_str() {
                        "sep" => match v {
                            RustyValue::String(s) => sep = s.to_string(),
                            RustyValue::Nil => sep = String::from(" "),
                            _ => return Err("sep must be None or a str".into()),
                        },
                        "end" => match v {
                            RustyValue::String(s) => end = s.to_string(),
                            RustyValue::Nil => end = String::from("\n"),
                            _ => return Err("end must be None or a str".into()),
                        },
                        "flush" => {
                            flush = v.is_truthy();
                        }
                        _ => {
                            return Err(format!(
                                "'{}' is an invalid keyword argument for print()",
                                k
                            ))
                        }
                    }
                }

                let mut values = Vec::with_capacity(args.len());
                for a in args {
                    values.push(self.eval_expr(a, env)?);
                }

                let output = values
                    .iter()
                    .map(|v| format!("{}", v))
                    .collect::<Vec<_>>()
                    .join(&sep);

                print!("{}{}", output, end);
                if flush || !end.ends_with('\n') {
                    let _ = std::io::stdout().flush();
                }
                Ok(Some(RustyValue::Nil))
            }
            "println" => {
                if !kwargs.is_empty() {
                    return Err("println() does not accept keyword arguments".into());
                }
                let mut values = Vec::new();
                for a in args {
                    values.push(self.eval_expr(a, env)?);
                }

                let output = if values.len() == 1 {
                    format!("{}", values[0])
                } else if !values.is_empty()
                    && matches!(&values[0], RustyValue::String(s) if s.contains("{}"))
                {
                    // Format string support: println("Found {} items: {}", a, b)
                    let fmt_str = match &values[0] {
                        RustyValue::String(s) => s.as_ref(),
                        _ => unreachable!(),
                    };
                    let mut res = String::new();
                    let parts: Vec<&str> = fmt_str.split("{}").collect();
                    for (i, part) in parts.iter().enumerate() {
                        res.push_str(part);
                        if i + 1 < values.len() {
                            res.push_str(&format!("{}", values[i + 1]));
                        }
                    }
                    res
                } else {
                    values
                        .iter()
                        .map(|v| format!("{}", v))
                        .collect::<Vec<_>>()
                        .join(" ")
                };

                println!("{}", output);
                Ok(Some(RustyValue::Nil))
            }
            "range" => {
                if args.is_empty() || args.len() > 3 {
                    return Err("range expects 1, 2, or 3 arguments".into());
                }
                let mut evaluated = Vec::new();
                for a in args {
                    if let RustyValue::Int(i) = self.eval_expr(a, env)? {
                        evaluated.push(i);
                    } else {
                        return Err("range arguments must be integers".into());
                    }
                }

                let (start, end, step) = match evaluated.len() {
                    1 => (0, evaluated[0], 1),
                    2 => (evaluated[0], evaluated[1], 1),
                    3 => (evaluated[0], evaluated[1], evaluated[2]),
                    _ => unreachable!(),
                };

                let range = LazyRange::new(start, end, step);
                Ok(Some(range.to_value()))
            }
            "len" => {
                if args.len() != 1 {
                    return Err("len() takes exactly 1 argument".into());
                }
                let v = self.eval_expr(&args[0], env)?;
                let length = match v {
                    RustyValue::String(s) => s.len() as i64,
                    RustyValue::List(l) => l.lock().unwrap().len() as i64,
                    RustyValue::Map(m) => m.lock().unwrap().len() as i64,
                    RustyValue::LazyRange {
                        start, end, step, ..
                    } => {
                        if step > 0 {
                            (end - start).max(0) / step
                        } else {
                            (start - end).max(0) / -step
                        }
                    }
                    _ => return Err("len() not supported on this type".into()),
                };
                Ok(Some(RustyValue::Int(length)))
            }
            "time_now_ms" => {
                let start = SystemTime::now();
                let since = start
                    .duration_since(UNIX_EPOCH)
                    .map_err(|e| e.to_string())?;
                let ms = since.as_secs_f64() * 1000.0;
                Ok(Some(RustyValue::Float(ms)))
            }
            "sleep_ms" => {
                if args.len() != 1 {
                    return Err("sleep_ms() takes 1 argument".into());
                }
                if let RustyValue::Int(ms) = self.eval_expr(&args[0], env)? {
                    if let Some(rt) = &self.tokio_rt {
                        rt.block_on(async {
                            tokio::time::sleep(tokio::time::Duration::from_millis(ms as u64)).await;
                        });
                    } else {
                        std::thread::sleep(std::time::Duration::from_millis(ms as u64));
                    }
                    Ok(Some(RustyValue::Nil))
                } else {
                    Err("sleep_ms() expects an integer".into())
                }
            }
            "arena_stats" => {
                let stats = self.arena.stats();
                let mut map = HashMap::new();
                map.insert(
                    "allocated_bytes".to_string(),
                    RustyValue::Int(stats.allocated_bytes as i64),
                );
                map.insert(
                    "total_chunks".to_string(),
                    RustyValue::Int(stats.total_chunks as i64),
                );
                map.insert(
                    "allocation_count".to_string(),
                    RustyValue::Int(stats.allocation_count as i64),
                );
                map.insert(
                    "peak_bytes".to_string(),
                    RustyValue::Int(stats.peak_bytes as i64),
                );
                Ok(Some(RustyValue::map(map)))
            }
            "arena_alloc" => {
                if args.len() != 1 {
                    return Err("arena_alloc() expects 1 string argument".into());
                }
                if let RustyValue::String(s) = self.eval_expr(&args[0], env)? {
                    let offset = self.arena.alloc_bytes(s.as_bytes());
                    Ok(Some(RustyValue::Int(offset as i64)))
                } else {
                    Err("arena_alloc() expects string".into())
                }
            }
            "assert" => {
                if args.is_empty() || args.len() > 2 {
                    return Err("assert() takes 1 or 2 arguments".into());
                }
                let cond = self.eval_expr(&args[0], env)?;
                if !cond.is_truthy() {
                    let msg = if args.len() == 2 {
                        format!("{}", self.eval_expr(&args[1], env)?)
                    } else {
                        "Assertion failed".to_string()
                    };
                    return Err(msg);
                }
                Ok(Some(RustyValue::Bool(true)))
            }
            "py_exec" => {
                if args.len() != 1 {
                    return Err("py_exec() takes 1 string argument".into());
                }
                if let RustyValue::String(code) = self.eval_expr(&args[0], env)? {
                    PythonBridge::exec(&code)?;
                    Ok(Some(RustyValue::Nil))
                } else {
                    Err("py_exec() expects a string".into())
                }
            }
            "firewall_check" => {
                if args.len() != 2 {
                    return Err("firewall_check() takes 2 string arguments: (ip, payload)".into());
                }
                let ip = match self.eval_expr(&args[0], env)? {
                    RustyValue::String(s) => s,
                    _ => return Err("firewall_check() ip must be a string".into()),
                };
                let payload = match self.eval_expr(&args[1], env)? {
                    RustyValue::String(s) => s,
                    _ => return Err("firewall_check() payload must be a string".into()),
                };
                let allowed = matches!(
                    crate::security::firewall_check(&ip, &payload),
                    crate::security::SecurityDecision::Allow
                );
                Ok(Some(RustyValue::Bool(allowed)))
            }
            "rate_limit" => {
                if args.len() != 3 {
                    return Err(
                        "rate_limit() takes 3 arguments: (key, max_requests, window_secs)".into(),
                    );
                }
                let key = match self.eval_expr(&args[0], env)? {
                    RustyValue::String(s) => s.to_string(),
                    _ => return Err("rate_limit() key must be a string".into()),
                };
                let max_req = match self.eval_expr(&args[1], env)? {
                    RustyValue::Int(i) if i > 0 => i as usize,
                    _ => return Err("rate_limit() max_requests must be a positive integer".into()),
                };
                let win_secs = match self.eval_expr(&args[2], env)? {
                    RustyValue::Int(i) if i > 0 => i as u64,
                    _ => return Err("rate_limit() window_secs must be a positive integer".into()),
                };
                let bucket = format!("{}:{}", max_req, win_secs);
                let limiter = self.rate_limiters.entry(bucket).or_insert_with(|| {
                    crate::security::RateLimiter::new(max_req, win_secs, 5, 300)
                });
                let allowed = matches!(
                    limiter.check_request(&key),
                    crate::security::SecurityDecision::Allow
                );
                Ok(Some(RustyValue::Bool(allowed)))
            }
            _ => Ok(None),
        }
    }

    fn eval_binary_op(
        &self,
        op: BinOp,
        left: RustyValue,
        right: RustyValue,
        span: &Span,
    ) -> Result<RustyValue, String> {
        match op {
            BinOp::Add => match (left, right) {
                (RustyValue::Int(a), RustyValue::Int(b)) => Ok(RustyValue::Int(a + b)),
                (RustyValue::Float(a), RustyValue::Float(b)) => Ok(RustyValue::Float(a + b)),
                (RustyValue::Int(a), RustyValue::Float(b)) => Ok(RustyValue::Float(a as f64 + b)),
                (RustyValue::Float(a), RustyValue::Int(b)) => Ok(RustyValue::Float(a + b as f64)),
                (RustyValue::String(a), RustyValue::String(b)) => {
                    Ok(RustyValue::string(format!("{}{}", a, b)))
                }
                (RustyValue::String(a), other) => Ok(RustyValue::string(format!("{}{}", a, other))),
                (other, RustyValue::String(b)) => Ok(RustyValue::string(format!("{}{}", other, b))),
                (RustyValue::List(a), RustyValue::List(b)) => {
                    let mut combined = a.lock().unwrap().clone();
                    combined.extend(b.lock().unwrap().clone());
                    Ok(RustyValue::list(combined))
                }
                (l, r) => Err(format!(
                    "Cannot add {:?} and {:?} at {}:{}",
                    l, r, span.line, span.col
                )),
            },
            BinOp::Sub => match (left, right) {
                (RustyValue::Int(a), RustyValue::Int(b)) => Ok(RustyValue::Int(a - b)),
                (RustyValue::Float(a), RustyValue::Float(b)) => Ok(RustyValue::Float(a - b)),
                (RustyValue::Int(a), RustyValue::Float(b)) => Ok(RustyValue::Float(a as f64 - b)),
                (RustyValue::Float(a), RustyValue::Int(b)) => Ok(RustyValue::Float(a - b as f64)),
                (l, r) => Err(format!(
                    "Cannot subtract {:?} and {:?} at {}:{}",
                    l, r, span.line, span.col
                )),
            },
            BinOp::Mul => match (left, right) {
                (RustyValue::Int(a), RustyValue::Int(b)) => Ok(RustyValue::Int(a * b)),
                (RustyValue::Float(a), RustyValue::Float(b)) => Ok(RustyValue::Float(a * b)),
                (RustyValue::Int(a), RustyValue::Float(b)) => Ok(RustyValue::Float(a as f64 * b)),
                (RustyValue::Float(a), RustyValue::Int(b)) => Ok(RustyValue::Float(a * b as f64)),
                (RustyValue::String(s), RustyValue::Int(n)) => {
                    Ok(RustyValue::string(s.repeat(n.max(0) as usize)))
                }
                (l, r) => Err(format!(
                    "Cannot multiply {:?} and {:?} at {}:{}",
                    l, r, span.line, span.col
                )),
            },
            BinOp::Div => match (left, right) {
                (RustyValue::Int(a), RustyValue::Int(b)) => {
                    if b == 0 {
                        Err(format!("Division by zero at {}:{}", span.line, span.col))
                    } else {
                        Ok(RustyValue::Int(a / b))
                    }
                }
                (RustyValue::Float(a), RustyValue::Float(b)) => Ok(RustyValue::Float(a / b)),
                (RustyValue::Int(a), RustyValue::Float(b)) => Ok(RustyValue::Float(a as f64 / b)),
                (RustyValue::Float(a), RustyValue::Int(b)) => Ok(RustyValue::Float(a / b as f64)),
                (l, r) => Err(format!(
                    "Cannot divide {:?} and {:?} at {}:{}",
                    l, r, span.line, span.col
                )),
            },
            BinOp::Mod => match (left, right) {
                (RustyValue::Int(a), RustyValue::Int(b)) => {
                    if b == 0 {
                        Err(format!("Modulo by zero at {}:{}", span.line, span.col))
                    } else {
                        Ok(RustyValue::Int(a % b))
                    }
                }
                (l, r) => Err(format!(
                    "Cannot modulo {:?} and {:?} at {}:{}",
                    l, r, span.line, span.col
                )),
            },
            BinOp::Eq => Ok(RustyValue::Bool(left == right)),
            BinOp::NotEq => Ok(RustyValue::Bool(left != right)),
            BinOp::Lt => match (left, right) {
                (RustyValue::Int(a), RustyValue::Int(b)) => Ok(RustyValue::Bool(a < b)),
                (RustyValue::Float(a), RustyValue::Float(b)) => Ok(RustyValue::Bool(a < b)),
                (RustyValue::Int(a), RustyValue::Float(b)) => Ok(RustyValue::Bool((a as f64) < b)),
                (RustyValue::Float(a), RustyValue::Int(b)) => Ok(RustyValue::Bool(a < (b as f64))),
                (RustyValue::String(a), RustyValue::String(b)) => Ok(RustyValue::Bool(a < b)),
                (l, r) => Err(format!(
                    "Cannot compare {:?} < {:?} at {}:{}",
                    l, r, span.line, span.col
                )),
            },
            BinOp::LtEq => match (left, right) {
                (RustyValue::Int(a), RustyValue::Int(b)) => Ok(RustyValue::Bool(a <= b)),
                (RustyValue::Float(a), RustyValue::Float(b)) => Ok(RustyValue::Bool(a <= b)),
                (RustyValue::Int(a), RustyValue::Float(b)) => Ok(RustyValue::Bool((a as f64) <= b)),
                (RustyValue::Float(a), RustyValue::Int(b)) => Ok(RustyValue::Bool(a <= (b as f64))),
                (RustyValue::String(a), RustyValue::String(b)) => Ok(RustyValue::Bool(a <= b)),
                (l, r) => Err(format!(
                    "Cannot compare {:?} <= {:?} at {}:{}",
                    l, r, span.line, span.col
                )),
            },
            BinOp::Gt => match (left, right) {
                (RustyValue::Int(a), RustyValue::Int(b)) => Ok(RustyValue::Bool(a > b)),
                (RustyValue::Float(a), RustyValue::Float(b)) => Ok(RustyValue::Bool(a > b)),
                (RustyValue::Int(a), RustyValue::Float(b)) => Ok(RustyValue::Bool((a as f64) > b)),
                (RustyValue::Float(a), RustyValue::Int(b)) => Ok(RustyValue::Bool(a > (b as f64))),
                (RustyValue::String(a), RustyValue::String(b)) => Ok(RustyValue::Bool(a > b)),
                (l, r) => Err(format!(
                    "Cannot compare {:?} > {:?} at {}:{}",
                    l, r, span.line, span.col
                )),
            },
            BinOp::GtEq => match (left, right) {
                (RustyValue::Int(a), RustyValue::Int(b)) => Ok(RustyValue::Bool(a >= b)),
                (RustyValue::Float(a), RustyValue::Float(b)) => Ok(RustyValue::Bool(a >= b)),
                (RustyValue::Int(a), RustyValue::Float(b)) => Ok(RustyValue::Bool((a as f64) >= b)),
                (RustyValue::Float(a), RustyValue::Int(b)) => Ok(RustyValue::Bool(a >= (b as f64))),
                (RustyValue::String(a), RustyValue::String(b)) => Ok(RustyValue::Bool(a >= b)),
                (l, r) => Err(format!(
                    "Cannot compare {:?} >= {:?} at {}:{}",
                    l, r, span.line, span.col
                )),
            },
            BinOp::And => Ok(RustyValue::Bool(left.is_truthy() && right.is_truthy())),
            BinOp::Or => Ok(RustyValue::Bool(left.is_truthy() || right.is_truthy())),
        }
    }
}

impl Default for RustyRuntime {
    fn default() -> Self {
        Self::new()
    }
}
