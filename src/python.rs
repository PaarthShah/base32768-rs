use pyo3::prelude::*;

use crate::lookups;
use crate::TABLES;

#[pyfunction]
#[pyo3(name = "encode")]
fn py_encode(data: &[u8]) -> String {
    crate::encode(data)
}

#[pyfunction]
#[pyo3(name = "decode")]
fn py_decode(s: &str) -> PyResult<Vec<u8>> {
    crate::decode(s).map_err(|e| pyo3::exceptions::PyValueError::new_err(e.to_string()))
}

/// Incrementally encode base32768 text to raw bytes (str -> bytes).
/// Mirrors the Python codecs.IncrementalEncoder interface.
#[pyclass(subclass)]
struct IncrementalEncoder {
    uint8: u8,
    num_bits: u8,
}

#[pymethods]
impl IncrementalEncoder {
    #[new]
    #[pyo3(signature = (_errors="strict"))]
    fn new(_errors: &str) -> Self {
        Self {
            uint8: 0,
            num_bits: 0,
        }
    }

    #[pyo3(signature = (input, r#final=false))]
    fn encode(&mut self, input: &str, r#final: bool) -> PyResult<Vec<u8>> {
        let tables = &*TABLES;
        let dt = &*tables.decode;
        let mut result = Vec::new();

        for ch in input.encode_utf16() {
            let entry = dt[ch as usize];
            if entry == lookups::INVALID {
                return Err(pyo3::exceptions::PyValueError::new_err(format!(
                    "Unrecognised Base32768 character: {}",
                    char::from_u32(ch as u32).unwrap_or(char::REPLACEMENT_CHARACTER)
                )));
            }

            let num_z_bits = if entry & lookups::SECONDARY_FLAG != 0 {
                7
            } else {
                15
            };
            let z = entry & 0x7FFF;

            for j in (0..num_z_bits).rev() {
                let bit = (z >> j) & 1;
                self.uint8 = (self.uint8 << 1) | bit as u8;
                self.num_bits += 1;

                if self.num_bits == 8 {
                    result.push(self.uint8);
                    self.uint8 = 0;
                    self.num_bits = 0;
                }
            }
        }

        if r#final {
            let expected = (1u8 << self.num_bits).wrapping_sub(1);
            if self.uint8 != expected {
                return Err(pyo3::exceptions::PyValueError::new_err("Padding mismatch"));
            }
            self.reset();
        }

        Ok(result)
    }

    fn reset(&mut self) {
        self.uint8 = 0;
        self.num_bits = 0;
    }

    fn getstate(&self) -> u16 {
        ((self.uint8 as u16) << 4) | self.num_bits as u16
    }

    fn setstate(&mut self, state: u16) {
        self.num_bits = (state & 0xF) as u8;
        self.uint8 = (state >> 4) as u8;
    }
}

/// Incrementally decode raw bytes to base32768 text (bytes -> str).
/// Mirrors the Python codecs.IncrementalDecoder interface.
#[pyclass(subclass)]
struct IncrementalDecoder {
    z: u16,
    num_z_bits: u8,
}

#[pymethods]
impl IncrementalDecoder {
    #[new]
    #[pyo3(signature = (_errors="strict"))]
    fn new(_errors: &str) -> Self {
        Self {
            z: 0,
            num_z_bits: 0,
        }
    }

    #[pyo3(signature = (input, r#final=false))]
    fn decode(&mut self, input: &[u8], r#final: bool) -> String {
        let tables = &*TABLES;
        let enc15 = &*tables.encode_15;
        let enc7 = &*tables.encode_7;

        let mut output: Vec<u16> = Vec::new();

        for &byte in input {
            for j in (0..8u8).rev() {
                let bit = (byte >> j) & 1;
                self.z = (self.z << 1) | bit as u16;
                self.num_z_bits += 1;

                if self.num_z_bits == 15 {
                    output.push(enc15[self.z as usize]);
                    self.z = 0;
                    self.num_z_bits = 0;
                }
            }
        }

        if r#final && self.num_z_bits != 0 {
            while self.num_z_bits != 15 && self.num_z_bits != 7 {
                self.z = (self.z << 1) | 1;
                self.num_z_bits += 1;
            }
            if self.num_z_bits == 15 {
                output.push(enc15[self.z as usize]);
            } else {
                output.push(enc7[self.z as usize]);
            }
            self.reset();
        }

        String::from_utf16(&output).unwrap()
    }

    fn reset(&mut self) {
        self.z = 0;
        self.num_z_bits = 0;
    }

    fn getstate(&self) -> (Vec<u8>, u32) {
        (vec![], ((self.z as u32) << 4) | self.num_z_bits as u32)
    }

    fn setstate(&mut self, state: (Vec<u8>, u32)) {
        self.num_z_bits = (state.1 & 0xF) as u8;
        self.z = (state.1 >> 4) as u16;
    }
}

#[pymodule(name = "base32768_rs")]
fn base32768_python(m: &Bound<'_, PyModule>) -> PyResult<()> {
    m.add_function(wrap_pyfunction!(py_encode, m)?)?;
    m.add_function(wrap_pyfunction!(py_decode, m)?)?;
    m.add_class::<IncrementalEncoder>()?;
    m.add_class::<IncrementalDecoder>()?;
    Ok(())
}
