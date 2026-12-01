use std::collections::HashMap;
use std::fmt;
use std::sync::{Arc, Mutex};

/// Representation of a compact native value in the Rusty runtime.
/// Designed for low memory overhead without Python's 28+ byte object headers.
#[derive(Clone)]
pub enum RustyValue {
    Nil,
    Bool(bool),
    Int(i64),
    Float(f64),
    String(Arc<str>),
    List(Arc<Mutex<Vec<RustyValue>>>),
    Map(Arc<Mutex<HashMap<String, RustyValue>>>),
    Struct {
        name: String,
        fields: HashMap<String, RustyValue>,
    },
    LazyRange {
        start: i64,
        end: i64,
        step: i64,
        current: i64,
    },
    Function {
        name: String,
        is_async: bool,
        params: Vec<String>,
        defaults: Vec<Option<crate::ast::Expr>>,
        body: Vec<crate::ast::Stmt>,
    },
    /// Reference handle to an object in the Python runtime
    PyRef(usize),
}

impl RustyValue {
    pub fn string(s: impl AsRef<str>) -> Self {
        RustyValue::String(Arc::from(s.as_ref()))
    }

    pub fn list(items: Vec<RustyValue>) -> Self {
        RustyValue::List(Arc::new(Mutex::new(items)))
    }

    pub fn map(items: HashMap<String, RustyValue>) -> Self {
        RustyValue::Map(Arc::new(Mutex::new(items)))
    }

    pub fn is_truthy(&self) -> bool {
        match self {
            RustyValue::Nil => false,
            RustyValue::Bool(b) => *b,
            RustyValue::Int(i) => *i != 0,
            RustyValue::Float(f) => *f != 0.0,
            RustyValue::String(s) => !s.is_empty(),
            RustyValue::List(l) => !l.lock().unwrap().is_empty(),
            RustyValue::Map(m) => !m.lock().unwrap().is_empty(),
            _ => true,
        }
    }

    pub fn type_name(&self) -> &'static str {
        match self {
            RustyValue::Nil => "nil",
            RustyValue::Bool(_) => "bool",
            RustyValue::Int(_) => "int",
            RustyValue::Float(_) => "float",
            RustyValue::String(_) => "str",
            RustyValue::List(_) => "list",
            RustyValue::Map(_) => "map",
            RustyValue::Struct { .. } => "struct",
            RustyValue::LazyRange { .. } => "lazy_range",
            RustyValue::Function { .. } => "function",
            RustyValue::PyRef(_) => "python_ref",
        }
    }

    pub fn to_json(&self) -> serde_json::Value {
        match self {
            RustyValue::Nil => serde_json::Value::Null,
            RustyValue::Bool(b) => serde_json::Value::Bool(*b),
            RustyValue::Int(i) => serde_json::Value::Number(serde_json::Number::from(*i)),
            RustyValue::Float(f) => serde_json::Number::from_f64(*f)
                .map(serde_json::Value::Number)
                .unwrap_or(serde_json::Value::Null),
            RustyValue::String(s) => serde_json::Value::String(s.to_string()),
            RustyValue::List(l) => {
                let items = l.lock().unwrap();
                let arr: Vec<serde_json::Value> = items.iter().map(|it| it.to_json()).collect();
                serde_json::Value::Array(arr)
            }
            RustyValue::Map(m) => {
                let map = m.lock().unwrap();
                let mut jobj = serde_json::Map::new();
                for (k, v) in map.iter() {
                    jobj.insert(k.clone(), v.to_json());
                }
                serde_json::Value::Object(jobj)
            }
            RustyValue::Struct { name, fields } => {
                let mut jobj = serde_json::Map::new();
                jobj.insert(
                    "__struct__".to_string(),
                    serde_json::Value::String(name.clone()),
                );
                for (k, v) in fields {
                    jobj.insert(k.clone(), v.to_json());
                }
                serde_json::Value::Object(jobj)
            }
            RustyValue::LazyRange {
                start,
                end,
                step,
                current,
            } => {
                serde_json::json!({
                    "type": "lazy_range",
                    "start": start,
                    "end": end,
                    "step": step,
                    "current": current
                })
            }
            RustyValue::Function {
                name,
                is_async,
                params,
                ..
            } => {
                serde_json::json!({
                    "type": "function",
                    "name": name,
                    "is_async": is_async,
                    "params": params
                })
            }
            RustyValue::PyRef(id) => {
                serde_json::json!({
                    "type": "py_ref",
                    "handle": id
                })
            }
        }
    }
}

impl PartialEq for RustyValue {
    fn eq(&self, other: &Self) -> bool {
        match (self, other) {
            (RustyValue::Nil, RustyValue::Nil) => true,
            (RustyValue::Bool(a), RustyValue::Bool(b)) => a == b,
            (RustyValue::Int(a), RustyValue::Int(b)) => a == b,
            (RustyValue::Float(a), RustyValue::Float(b)) => a == b,
            (RustyValue::Int(a), RustyValue::Float(b)) => (*a as f64) == *b,
            (RustyValue::Float(a), RustyValue::Int(b)) => *a == (*b as f64),
            (RustyValue::String(a), RustyValue::String(b)) => a == b,
            (RustyValue::List(a), RustyValue::List(b)) => {
                let a_lock = a.lock().unwrap();
                let b_lock = b.lock().unwrap();
                *a_lock == *b_lock
            }
            (RustyValue::Map(a), RustyValue::Map(b)) => {
                let a_lock = a.lock().unwrap();
                let b_lock = b.lock().unwrap();
                *a_lock == *b_lock
            }
            (
                RustyValue::Struct {
                    name: n1,
                    fields: f1,
                },
                RustyValue::Struct {
                    name: n2,
                    fields: f2,
                },
            ) => n1 == n2 && f1 == f2,
            (
                RustyValue::LazyRange {
                    start: s1,
                    end: e1,
                    step: st1,
                    ..
                },
                RustyValue::LazyRange {
                    start: s2,
                    end: e2,
                    step: st2,
                    ..
                },
            ) => s1 == s2 && e1 == e2 && st1 == st2,
            (RustyValue::PyRef(a), RustyValue::PyRef(b)) => a == b,
            _ => false,
        }
    }
}

impl fmt::Debug for RustyValue {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            RustyValue::Nil => write!(f, "nil"),
            RustyValue::Bool(b) => write!(f, "{}", b),
            RustyValue::Int(i) => write!(f, "{}", i),
            RustyValue::Float(fl) => write!(f, "{}", fl),
            RustyValue::String(s) => write!(f, "\"{}\"", s),
            RustyValue::List(l) => {
                let items = l.lock().unwrap();
                write!(f, "{:?}", *items)
            }
            RustyValue::Map(m) => {
                let map = m.lock().unwrap();
                write!(f, "{:?}", *map)
            }
            RustyValue::Struct { name, fields } => {
                write!(f, "{} {{ {:?} }}", name, fields)
            }
            RustyValue::LazyRange {
                start, end, step, ..
            } => {
                write!(f, "range({}, {}, step={})", start, end, step)
            }
            RustyValue::Function {
                name,
                is_async,
                params,
                ..
            } => {
                let prefix = if *is_async { "async fn" } else { "fn" };
                write!(f, "{} {}({})", prefix, name, params.join(", "))
            }
            RustyValue::PyRef(id) => write!(f, "<PyObject handle={}>", id),
        }
    }
}

impl fmt::Display for RustyValue {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            RustyValue::Nil => write!(f, "nil"),
            RustyValue::Bool(b) => write!(f, "{}", b),
            RustyValue::Int(i) => write!(f, "{}", i),
            RustyValue::Float(fl) => write!(f, "{}", fl),
            RustyValue::String(s) => write!(f, "{}", s),
            RustyValue::List(l) => {
                let items = l.lock().unwrap();
                write!(f, "[")?;
                for (i, it) in items.iter().enumerate() {
                    if i > 0 {
                        write!(f, ", ")?;
                    }
                    write!(f, "{}", it)?;
                }
                write!(f, "]")
            }
            RustyValue::Map(m) => {
                let map = m.lock().unwrap();
                write!(f, "{{")?;
                let mut first = true;
                for (k, v) in map.iter() {
                    if !first {
                        write!(f, ", ")?;
                    }
                    first = false;
                    write!(f, "\"{}\": {}", k, v)?;
                }
                write!(f, "}}")
            }
            RustyValue::Struct { name, fields } => {
                write!(f, "{} {{ ", name)?;
                let mut first = true;
                for (k, v) in fields.iter() {
                    if !first {
                        write!(f, ", ")?;
                    }
                    first = false;
                    write!(f, "{}: {}", k, v)?;
                }
                write!(f, " }}")
            }
            RustyValue::LazyRange {
                start, end, step, ..
            } => {
                write!(f, "range({}, {}, step={})", start, end, step)
            }
            RustyValue::Function {
                name,
                is_async,
                params,
                ..
            } => {
                let prefix = if *is_async { "async fn" } else { "fn" };
                write!(f, "{} {}({})", prefix, name, params.join(", "))
            }
            RustyValue::PyRef(id) => write!(f, "<PyObject #{}>", id),
        }
    }
}
