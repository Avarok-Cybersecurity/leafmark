//! `Rect` and `Point`: the small read-only subset of PyMuPDF's geometry classes that text users
//! rely on: named coordinates, `width`/`height`, sequence behaviour (`len`, indexing, unpacking,
//! `tuple(r)`), equality with any sequence of the same numbers, and PyMuPDF's `repr`.

use pyo3::exceptions::{PyIndexError, PyValueError};
use pyo3::prelude::*;
use pyo3::types::{PyAny, PyTuple};

/// A rectangle `(x0, y0, x1, y1)` in page coordinates (top-left origin, y down).
#[pyclass(module = "leafmark", frozen, sequence)]
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Rect {
    #[pyo3(get)]
    pub x0: f64,
    #[pyo3(get)]
    pub y0: f64,
    #[pyo3(get)]
    pub x1: f64,
    #[pyo3(get)]
    pub y1: f64,
}

/// A point `(x, y)`.
#[pyclass(module = "leafmark", frozen, sequence)]
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Point {
    #[pyo3(get)]
    pub x: f64,
    #[pyo3(get)]
    pub y: f64,
}

/// Numbers from `Rect(x0, y0, x1, y1)`, `Rect(seq)` or `Rect()`.
fn coords<const N: usize>(args: &Bound<'_, PyTuple>, what: &str) -> PyResult<[f64; N]> {
    let values: Vec<f64> = match args.len() {
        0 => vec![0.0; N],
        1 => args.get_item(0)?.extract()?,
        _ => args.extract()?,
    };
    values
        .try_into()
        .map_err(|_| PyValueError::new_err(format!("{what} needs {N} numbers")))
}

fn index(i: isize, len: isize) -> PyResult<usize> {
    let j = if i < 0 { i + len } else { i };
    if (0..len).contains(&j) {
        Ok(j as usize)
    } else {
        Err(PyIndexError::new_err("index out of range"))
    }
}

/// Equality with any sequence of the same numbers (`Rect(0, 0, 1, 1) == (0, 0, 1, 1)`).
fn same(other: &Bound<'_, PyAny>, v: &[f64]) -> bool {
    other.extract::<Vec<f64>>().is_ok_and(|o| o.as_slice() == v)
}

fn tuple_repr(py: Python<'_>, name: &str, v: &[f64]) -> PyResult<String> {
    Ok(format!("{name}{}", PyTuple::new(py, v)?.repr()?))
}

impl Rect {
    /// From core geometry (single precision, as PyMuPDF reports it).
    pub fn from_core(r: leafmark::geom::Rect) -> Self {
        Self {
            x0: f64::from(r.x0),
            y0: f64::from(r.y0),
            x1: f64::from(r.x1),
            y1: f64::from(r.y1),
        }
    }

    fn values(&self) -> [f64; 4] {
        [self.x0, self.y0, self.x1, self.y1]
    }
}

#[pymethods]
impl Rect {
    #[new]
    #[pyo3(signature = (*args))]
    fn new(args: &Bound<'_, PyTuple>) -> PyResult<Self> {
        let [x0, y0, x1, y1] = coords::<4>(args, "Rect")?;
        Ok(Self { x0, y0, x1, y1 })
    }

    #[getter]
    fn width(&self) -> f64 {
        (self.x1 - self.x0).max(0.0)
    }

    #[getter]
    fn height(&self) -> f64 {
        (self.y1 - self.y0).max(0.0)
    }

    #[getter]
    fn is_empty(&self) -> bool {
        self.x1 <= self.x0 || self.y1 <= self.y0
    }

    #[getter]
    fn tl(&self) -> Point {
        Point {
            x: self.x0,
            y: self.y0,
        }
    }

    #[getter]
    fn br(&self) -> Point {
        Point {
            x: self.x1,
            y: self.y1,
        }
    }

    fn __len__(&self) -> usize {
        4
    }

    fn __eq__(&self, other: &Bound<'_, PyAny>) -> bool {
        same(other, &self.values())
    }

    fn __getitem__(&self, i: isize) -> PyResult<f64> {
        Ok(self.values()[index(i, 4)?])
    }

    fn __iter__<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyAny>> {
        Ok(PyTuple::new(py, self.values())?.try_iter()?.into_any())
    }

    fn __repr__(&self, py: Python<'_>) -> PyResult<String> {
        tuple_repr(py, "Rect", &self.values())
    }
}

impl Point {
    /// From core geometry.
    pub fn from_core(p: leafmark::geom::Point) -> Self {
        Self {
            x: f64::from(p.x),
            y: f64::from(p.y),
        }
    }
}

#[pymethods]
impl Point {
    #[new]
    #[pyo3(signature = (*args))]
    fn new(args: &Bound<'_, PyTuple>) -> PyResult<Self> {
        let [x, y] = coords::<2>(args, "Point")?;
        Ok(Self { x, y })
    }

    fn __len__(&self) -> usize {
        2
    }

    fn __eq__(&self, other: &Bound<'_, PyAny>) -> bool {
        same(other, &[self.x, self.y])
    }

    fn __getitem__(&self, i: isize) -> PyResult<f64> {
        Ok([self.x, self.y][index(i, 2)?])
    }

    fn __iter__<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyAny>> {
        Ok(PyTuple::new(py, [self.x, self.y])?.try_iter()?.into_any())
    }

    fn __repr__(&self, py: Python<'_>) -> PyResult<String> {
        tuple_repr(py, "Point", &[self.x, self.y])
    }
}

/// A core rectangle from a Python `Rect` or any sequence of four numbers (`clip=`).
pub fn rect_arg(obj: &Bound<'_, PyAny>) -> PyResult<leafmark::geom::Rect> {
    let v: Vec<f32> = obj
        .try_iter()?
        .map(|x| x.and_then(|x| x.extract::<f32>()))
        .collect::<PyResult<_>>()?;
    match v[..] {
        [x0, y0, x1, y1] => Ok(leafmark::geom::Rect::new(x0, y0, x1, y1)),
        _ => Err(PyValueError::new_err("a rectangle needs 4 numbers")),
    }
}

/// A rectangle as the tuple `get_text` dicts carry.
pub fn rect_tuple(py: Python<'_>, r: leafmark::geom::Rect) -> PyResult<Bound<'_, PyTuple>> {
    PyTuple::new(py, Rect::from_core(r).values())
}

/// A point as a tuple.
pub fn point_tuple(py: Python<'_>, p: leafmark::geom::Point) -> PyResult<Bound<'_, PyTuple>> {
    PyTuple::new(py, [f64::from(p.x), f64::from(p.y)])
}
