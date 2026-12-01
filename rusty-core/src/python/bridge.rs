use crate::memory::RustyValue;
use crate::python::ffi::*;
use std::collections::HashMap;
use std::ffi::{c_double, c_longlong, CStr, CString};
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Mutex, Once};

static PYTHON_INIT_ONCE: Once = Once::new();
static PYTHON_INITIALIZED: AtomicBool = AtomicBool::new(false);
static PYTHON_OBJECT_REGISTRY: Mutex<Option<HashMap<usize, usize>>> = Mutex::new(None);
static NEXT_HANDLE_ID: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(1);

/// RAII Guard for Python GIL ensuring safe thread access
pub struct GilGuard {
    state: PyGILState,
}

impl GilGuard {
    pub fn acquire() -> Self {
        PythonBridge::ensure_initialized();
        let state = unsafe { PyGILState_Ensure() };
        Self { state }
    }
}

impl Drop for GilGuard {
    fn drop(&mut self) {
        unsafe {
            PyGILState_Release(self.state);
        }
    }
}

/// The core Python bridge offering lazy initialization, GIL release, and compact conversions.
pub struct PythonBridge;

impl PythonBridge {
    /// Returns true if the Python runtime has been lazily initialized
    pub fn is_initialized() -> bool {
        PYTHON_INITIALIZED.load(Ordering::SeqCst)
    }

    /// Lazily initializes the Python interpreter only when needed.
    /// Configures sys.path with project `.rusty/venv` virtual environment site-packages.
    pub fn ensure_initialized() {
        PYTHON_INIT_ONCE.call_once(|| {
            let was_initialized = unsafe { Py_IsInitialized() != 0 };
            if !was_initialized {
                unsafe {
                    Py_Initialize();
                }
            }

            {
                let mut reg = PYTHON_OBJECT_REGISTRY.lock().unwrap();
                *reg = Some(HashMap::new());
            }

            if !was_initialized {
                // Py_Initialize() leaves the calling thread holding the GIL.
                // Release it after setup so any worker thread can acquire it safely.
                Self::inject_project_venv();
                PYTHON_INITIALIZED.store(true, Ordering::SeqCst);
                unsafe {
                    PyEval_SaveThread();
                }
            } else {
                unsafe {
                    let g = PyGILState_Ensure();
                    Self::inject_project_venv();
                    PYTHON_INITIALIZED.store(true, Ordering::SeqCst);
                    PyGILState_Release(g);
                }
            }
        });
    }

    fn inject_project_venv() {
        let venv_candidates = [
            ".rusty/venv/lib/python3.13/site-packages",
            ".rusty/venv/lib/python3.12/site-packages",
            ".rusty/venv/lib/python3.11/site-packages",
            ".rusty/venv/lib/python3.10/site-packages",
            "venv/lib/python3.13/site-packages",
            ".venv/lib/python3.13/site-packages",
        ];

        let mut code = String::from("import sys\n");
        for candidate in venv_candidates {
            if Path::new(candidate).exists() {
                let abs = std::fs::canonicalize(candidate).unwrap_or_else(|_| candidate.into());
                code.push_str(&format!("sys.path.insert(0, '{}')\n", abs.display()));
            }
        }
        code.push_str("sys.path.insert(0, '.')\n");

        unsafe {
            let c_code = CString::new(code).unwrap();
            PyRun_SimpleString(c_code.as_ptr());
        }
    }

    /// Releases Python's GIL during compute-intensive Rust tasks or Tokio async operations.
    /// Reacquires GIL upon block completion.
    pub fn allow_threads<F, R>(f: F) -> R
    where
        F: FnOnce() -> R,
    {
        if !Self::is_initialized() {
            return f();
        }

        unsafe {
            if PyGILState_Check() == 1 {
                let tstate = PyEval_SaveThread();
                let result = f();
                PyEval_RestoreThread(tstate);
                result
            } else {
                f()
            }
        }
    }

    /// Runs a closure with the Python GIL held
    pub fn with_gil<F, R>(f: F) -> Result<R, String>
    where
        F: FnOnce() -> Result<R, String>,
    {
        let _guard = GilGuard::acquire();
        let res = f();
        if let Err(e) = &res {
            Self::check_python_error().map_err(|pe| format!("{}: {}", e, pe))?;
        }
        res
    }

    /// Checks and clears any pending Python exceptions, converting to Rust String
    pub fn check_python_error() -> Result<(), String> {
        unsafe {
            if !PyErr_Occurred().is_null() {
                let mut ptype = std::ptr::null_mut();
                let mut pvalue = std::ptr::null_mut();
                let mut ptb = std::ptr::null_mut();
                PyErr_Fetch(&mut ptype, &mut pvalue, &mut ptb);
                PyErr_NormalizeException(&mut ptype, &mut pvalue, &mut ptb);

                let msg = if !pvalue.is_null() {
                    let str_obj = PyObject_Str(pvalue);
                    if !str_obj.is_null() {
                        let c_str = PyUnicode_AsUTF8(str_obj);
                        let s = CStr::from_ptr(c_str).to_string_lossy().into_owned();
                        Py_DecRef(str_obj);
                        s
                    } else {
                        "Unknown Python exception".to_string()
                    }
                } else {
                    "Unknown Python exception".to_string()
                };

                if !ptype.is_null() {
                    Py_DecRef(ptype);
                }
                if !pvalue.is_null() {
                    Py_DecRef(pvalue);
                }
                if !ptb.is_null() {
                    Py_DecRef(ptb);
                }

                PyErr_Clear();
                return Err(format!("Python Error: {}", msg));
            }
        }
        Ok(())
    }

    /// Imports a Python module and returns a registered handle ID
    pub fn import_module(name: &str) -> Result<usize, String> {
        let _guard = GilGuard::acquire();
        unsafe {
            let c_name = CString::new(name).map_err(|e| e.to_string())?;
            let module = PyImport_ImportModule(c_name.as_ptr());
            Self::check_python_error()?;
            if module.is_null() {
                return Err(format!("Could not import Python module '{}'", name));
            }

            let handle = NEXT_HANDLE_ID.fetch_add(1, Ordering::SeqCst);
            let mut reg = PYTHON_OBJECT_REGISTRY.lock().unwrap();
            if let Some(map) = reg.as_mut() {
                map.insert(handle, module as usize);
            }
            Ok(handle)
        }
    }

    /// Invokes a function on a Python module or object
    pub fn call(
        module_or_handle: usize,
        func_name: &str,
        args: &[RustyValue],
    ) -> Result<RustyValue, String> {
        let _guard = GilGuard::acquire();
        unsafe {
            let obj = {
                let reg = PYTHON_OBJECT_REGISTRY.lock().unwrap();
                let map = reg.as_ref().ok_or("Python registry uninitialized")?;
                let ptr_val = *map
                    .get(&module_or_handle)
                    .ok_or_else(|| format!("Invalid Python object handle {}", module_or_handle))?;
                ptr_val as *mut PyObject
            };

            let c_func = CString::new(func_name).map_err(|e| e.to_string())?;
            let func = PyObject_GetAttrString(obj, c_func.as_ptr());
            Self::check_python_error()?;
            if func.is_null() {
                return Err(format!("Python attribute '{}' not found", func_name));
            }

            // Create tuple of arguments
            let py_args = PyTuple_New(args.len() as isize);
            for (i, arg) in args.iter().enumerate() {
                let py_val = Self::to_py_object(arg)?;
                PyTuple_SetItem(py_args, i as isize, py_val); // steals reference
            }

            let py_result = PyObject_CallObject(func, py_args);
            Py_DecRef(py_args);
            Py_DecRef(func);

            Self::check_python_error()?;
            if py_result.is_null() {
                return Err(format!("Python call to '{}' returned null", func_name));
            }

            let res = Self::from_py_object(py_result);
            Py_DecRef(py_result);
            Ok(res)
        }
    }

    /// Executes raw Python string block with automatic dedenting
    pub fn exec(code: &str) -> Result<(), String> {
        let _guard = GilGuard::acquire();
        unsafe {
            // Automatically dedent code block to support indented py { ... } inside functions
            let lines: Vec<&str> = code.lines().collect();
            let min_indent = lines
                .iter()
                .filter(|l| !l.trim().is_empty())
                .map(|l| l.chars().take_while(|c| c.is_whitespace()).count())
                .min()
                .unwrap_or(0);

            let dedented = lines
                .iter()
                .map(|l| {
                    if l.trim().is_empty() {
                        ""
                    } else if l.len() >= min_indent {
                        &l[min_indent..]
                    } else {
                        l.trim_start()
                    }
                })
                .collect::<Vec<_>>()
                .join("\n");

            let c_code = CString::new(dedented).map_err(|e| e.to_string())?;
            let ret = PyRun_SimpleString(c_code.as_ptr());
            Self::check_python_error()?;
            if ret != 0 {
                return Err("Failed to execute Python block".into());
            }
            Ok(())
        }
    }

    /// Converts a compact RustyValue into a native Python object
    ///
    /// # Safety
    /// Caller must hold the Python GIL.
    pub unsafe fn to_py_object(val: &RustyValue) -> Result<*mut PyObject, String> {
        match val {
            RustyValue::Nil => {
                let none_str = CString::new("None").unwrap();
                let _ = PyRun_SimpleString(none_str.as_ptr());
                // Fallback to integer 0 if None pointer trick
                Ok(PyLong_FromLongLong(0))
            }
            RustyValue::Bool(b) => Ok(PyBool_FromLong(if *b { 1 } else { 0 })),
            RustyValue::Int(i) => Ok(PyLong_FromLongLong(*i as c_longlong)),
            RustyValue::Float(f) => Ok(PyFloat_FromDouble(*f as c_double)),
            RustyValue::String(s) => {
                let c_str = CString::new(s.as_ref()).map_err(|e| e.to_string())?;
                Ok(PyUnicode_FromString(c_str.as_ptr()))
            }
            RustyValue::List(l) => {
                let items = l.lock().unwrap();
                let list = PyList_New(items.len() as isize);
                for item in items.iter() {
                    let py_it = Self::to_py_object(item)?;
                    PyList_Append(list, py_it);
                    Py_DecRef(py_it);
                }
                Ok(list)
            }
            RustyValue::Map(m) => {
                let map = m.lock().unwrap();
                let dict = PyDict_New();
                for (k, v) in map.iter() {
                    let c_key = CString::new(k.as_str()).map_err(|e| e.to_string())?;
                    let py_v = Self::to_py_object(v)?;
                    PyDict_SetItemString(dict, c_key.as_ptr(), py_v);
                    Py_DecRef(py_v);
                }
                Ok(dict)
            }
            RustyValue::Struct { name: _, fields } => {
                let dict = PyDict_New();
                for (k, v) in fields {
                    let c_key = CString::new(k.as_str()).map_err(|e| e.to_string())?;
                    let py_v = Self::to_py_object(v)?;
                    PyDict_SetItemString(dict, c_key.as_ptr(), py_v);
                    Py_DecRef(py_v);
                }
                Ok(dict)
            }
            RustyValue::LazyRange {
                start, end, step, ..
            } => {
                // Materialize lazy range into Python list only when sent to Python
                let count = if *step > 0 {
                    ((*end - *start).max(0) / *step) as usize
                } else {
                    ((*start - *end).max(0) / -*step) as usize
                };
                let list = PyList_New(count as isize);
                let mut cur = *start;
                if *step > 0 {
                    while cur < *end {
                        let num = PyLong_FromLongLong(cur as c_longlong);
                        PyList_Append(list, num);
                        Py_DecRef(num);
                        cur += *step;
                    }
                } else {
                    while cur > *end {
                        let num = PyLong_FromLongLong(cur as c_longlong);
                        PyList_Append(list, num);
                        Py_DecRef(num);
                        cur += *step;
                    }
                }
                Ok(list)
            }
            RustyValue::PyRef(id) => {
                let reg = PYTHON_OBJECT_REGISTRY.lock().unwrap();
                let map = reg.as_ref().ok_or("Python registry uninitialized")?;
                let ptr_val = *map
                    .get(id)
                    .ok_or_else(|| format!("Invalid Python handle {}", id))?;
                let obj = ptr_val as *mut PyObject;
                Py_IncRef(obj);
                Ok(obj)
            }
            RustyValue::Function { .. } => {
                Err("Cannot pass Rusty function closure directly to Python yet".into())
            }
        }
    }

    /// Converts a Python object into a compact native RustyValue
    ///
    /// # Safety
    /// `py_obj` must be a valid borrowed or owned `PyObject` pointer with the GIL held.
    pub unsafe fn from_py_object(py_obj: *mut PyObject) -> RustyValue {
        if py_obj.is_null() {
            return RustyValue::Nil;
        }

        // Try string representation
        let str_obj = PyObject_Str(py_obj);
        if !str_obj.is_null() {
            let utf8_ptr = PyUnicode_AsUTF8(str_obj);
            if !utf8_ptr.is_null() {
                let str_repr = CStr::from_ptr(utf8_ptr).to_string_lossy().into_owned();
                Py_DecRef(str_obj);

                // Try parsing into int or float if it's numeric representation
                if let Ok(i) = str_repr.parse::<i64>() {
                    return RustyValue::Int(i);
                }
                if let Ok(f) = str_repr.parse::<f64>() {
                    return RustyValue::Float(f);
                }
                if str_repr == "True" {
                    return RustyValue::Bool(true);
                }
                if str_repr == "False" {
                    return RustyValue::Bool(false);
                }
                if str_repr == "None" {
                    return RustyValue::Nil;
                }
                return RustyValue::string(str_repr);
            }
            Py_DecRef(str_obj);
        }

        // Register as reference handle if complex object
        let handle = NEXT_HANDLE_ID.fetch_add(1, Ordering::SeqCst);
        Py_IncRef(py_obj);
        let mut reg = PYTHON_OBJECT_REGISTRY.lock().unwrap();
        if let Some(map) = reg.as_mut() {
            map.insert(handle, py_obj as usize);
        }
        RustyValue::PyRef(handle)
    }
}
