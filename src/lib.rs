mod ballots;
mod rules;

use pyo3::prelude::*;

#[pymodule]
pub fn frca_native(m: &Bound<'_, PyModule>) -> PyResult<()> {
    m.add_function(wrap_pyfunction!(run, m)?)?;
    m.add_function(wrap_pyfunction!(desktop::desktop_skin, m)?)?;
    m.add_function(wrap_pyfunction!(rules::next_slate, m)?)?;
    m.add("CODE_CHARS", ballots::CODE_CHARS)?;
    m.add("CODE_LENGTH", ballots::CODE_LENGTH)?;
    m.add_function(wrap_pyfunction!(ballots::hash_code, m)?)?;
    m.add_function(wrap_pyfunction!(ballots::tally_checksum, m)?)?;
    m.add_function(wrap_pyfunction!(ballots::generate_codes, m)?)?;
    m.add_function(wrap_pyfunction!(ballots::validate, m)?)?;
    m.add_function(wrap_pyfunction!(ballots::submit, m)?)?;
    m.add_function(wrap_pyfunction!(ballots::sweep, m)?)?;
    m.add_function(wrap_pyfunction!(rules::calculate_thresholds, m)?)?;
    m.add_function(wrap_pyfunction!(rules::check_candidate_elected, m)?)?;
    m.add_function(wrap_pyfunction!(rules::elected, m)?)?;
    m.add_function(wrap_pyfunction!(rules::consensus, m)?)?;
    m.add_function(wrap_pyfunction!(rules::out_of_sync, m)?)?;
    Ok(())
}

mod desktop;
mod server;

#[pyfunction]
fn run(
    py: Python<'_>,
    init: Py<PyAny>,
    headless: bool,
    ready: Option<std::path::PathBuf>,
) -> PyResult<()> {
    let server = server::Server::start(py, init, ready.is_some());
    py.detach(move || {
        let result = match &server {
            Err(message) if headless || ready.is_some() => Err(message.clone()),
            Ok(s) if headless => {
                if let Some(path) = &ready {
                    std::fs::write(path, s.port.to_string())?;
                    while path.exists() {
                        std::thread::sleep(std::time::Duration::from_millis(100));
                    }
                } else {
                    s.headless();
                }
                Ok(())
            }
            _ => {
                if let (Some(path), Ok(s)) = (&ready, &server) {
                    std::fs::write(path, s.port.to_string())?;
                }
                desktop::show(&server, ready)
            }
        };
        if let Ok(s) = server {
            s.stop();
        }
        result.map_err(pyo3::exceptions::PyRuntimeError::new_err)
    })
}
