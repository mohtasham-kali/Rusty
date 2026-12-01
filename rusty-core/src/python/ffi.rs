use std::ffi::{c_char, c_double, c_int, c_long, c_longlong, c_void};

pub type PyObject = c_void;
pub type PyThreadState = c_void;
pub type PyGILState = c_int;

extern "C" {
    // Interpreter Lifecycle
    pub fn Py_Initialize();
    pub fn Py_IsInitialized() -> c_int;
    pub fn Py_Finalize();
    pub fn PyRun_SimpleString(command: *const c_char) -> c_int;

    // GIL & Threads
    pub fn PyGILState_Ensure() -> PyGILState;
    pub fn PyGILState_Release(state: PyGILState);
    pub fn PyGILState_Check() -> c_int;
    pub fn PyEval_SaveThread() -> *mut PyThreadState;
    pub fn PyEval_RestoreThread(tstate: *mut PyThreadState);

    // Modules & Objects
    pub fn PyImport_ImportModule(name: *const c_char) -> *mut PyObject;
    pub fn PyObject_GetAttrString(o: *mut PyObject, attr: *const c_char) -> *mut PyObject;
    pub fn PyObject_SetAttrString(o: *mut PyObject, attr: *const c_char, v: *mut PyObject)
        -> c_int;
    pub fn PyObject_HasAttrString(o: *mut PyObject, attr: *const c_char) -> c_int;
    pub fn PyObject_Call(
        callable: *mut PyObject,
        args: *mut PyObject,
        kwargs: *mut PyObject,
    ) -> *mut PyObject;
    pub fn PyObject_CallObject(callable: *mut PyObject, args: *mut PyObject) -> *mut PyObject;
    pub fn PyObject_Str(o: *mut PyObject) -> *mut PyObject;

    // Reference Counting
    pub fn Py_IncRef(o: *mut PyObject);
    pub fn Py_DecRef(o: *mut PyObject);

    // Number / Primitives
    pub fn PyLong_FromLongLong(v: c_longlong) -> *mut PyObject;
    pub fn PyLong_AsLongLong(pylong: *mut PyObject) -> c_longlong;
    pub fn PyFloat_FromDouble(v: c_double) -> *mut PyObject;
    pub fn PyFloat_AsDouble(pyfloat: *mut PyObject) -> c_double;
    pub fn PyBool_FromLong(v: c_long) -> *mut PyObject;

    // String / Unicode
    pub fn PyUnicode_FromString(u: *const c_char) -> *mut PyObject;
    pub fn PyUnicode_AsUTF8(unicode: *mut PyObject) -> *const c_char;

    // Collections
    pub fn PyList_New(size: isize) -> *mut PyObject;
    pub fn PyList_Append(list: *mut PyObject, item: *mut PyObject) -> c_int;
    pub fn PyList_Size(list: *mut PyObject) -> isize;
    pub fn PyList_GetItem(list: *mut PyObject, index: isize) -> *mut PyObject;

    pub fn PyDict_New() -> *mut PyObject;
    pub fn PyDict_SetItemString(
        dict: *mut PyObject,
        key: *const c_char,
        val: *mut PyObject,
    ) -> c_int;
    pub fn PyDict_GetItemString(dict: *mut PyObject, key: *const c_char) -> *mut PyObject;
    pub fn PyDict_Keys(dict: *mut PyObject) -> *mut PyObject;
    pub fn PyDict_Size(dict: *mut PyObject) -> isize;

    pub fn PyTuple_New(size: isize) -> *mut PyObject;
    pub fn PyTuple_SetItem(tuple: *mut PyObject, pos: isize, o: *mut PyObject) -> c_int;
    pub fn PyTuple_Size(tuple: *mut PyObject) -> isize;
    pub fn PyTuple_GetItem(tuple: *mut PyObject, pos: isize) -> *mut PyObject;

    // Error Handling
    pub fn PyErr_Occurred() -> *mut PyObject;
    pub fn PyErr_Clear();
    pub fn PyErr_Fetch(
        ptype: *mut *mut PyObject,
        pval: *mut *mut PyObject,
        ptraceback: *mut *mut PyObject,
    );
    pub fn PyErr_NormalizeException(
        exc: *mut *mut PyObject,
        val: *mut *mut PyObject,
        tb: *mut *mut PyObject,
    );
}
