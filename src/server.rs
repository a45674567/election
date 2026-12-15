//! HTTP transport for the existing WSGI views. Run synchronous page and
//! report generation on blocking workers, never on a Tokio I/O thread.
use axum::{
    Router,
    body::{Body, Bytes},
    extract::{ConnectInfo, DefaultBodyLimit, State},
    http::{StatusCode, request::Parts},
    response::{IntoResponse, Response},
};
use pyo3::{prelude::*, types::PyBytes};
use std::{
    io,
    net::{SocketAddr, TcpListener},
    sync::Arc,
    time::Duration,
};
use tokio::{runtime::Runtime, sync::watch, task::JoinHandle};

#[derive(Clone)]
struct Web {
    dispatch: Arc<Py<PyAny>>,
    port: u16,
}

type WsgiResponse = (u16, Vec<(String, String)>, Vec<u8>);

async fn request(
    State(web): State<Web>,
    ConnectInfo(peer): ConnectInfo<SocketAddr>,
    parts: Parts,
    body: Bytes,
) -> Response {
    let result = tokio::task::spawn_blocking(move || {
        Python::attach(|py| -> PyResult<WsgiResponse> {
            let headers: Vec<_> = parts
                .headers
                .iter()
                .map(|(key, value)| (key.as_str(), PyBytes::new(py, value.as_bytes())))
                .collect();
            web.dispatch
                .call1(
                    py,
                    (
                        parts.method.as_str(),
                        parts.uri.path(),
                        parts.uri.query().unwrap_or(""),
                        headers,
                        PyBytes::new(py, &body),
                        peer.ip().to_string(),
                        web.port,
                    ),
                )?
                .extract(py)
        })
    })
    .await;
    let Ok(Ok((status, headers, content))) = result else {
        eprintln!("Failed to render a web response");
        return StatusCode::INTERNAL_SERVER_ERROR.into_response();
    };
    let mut builder = Response::builder().status(status);
    for (key, value) in headers {
        builder = builder.header(key, value);
    }
    builder
        .body(Body::from(content))
        .unwrap_or_else(|_| StatusCode::INTERNAL_SERVER_ERROR.into_response())
}

pub struct Server {
    runtime: Runtime,
    stop: watch::Sender<bool>,
    tasks: Vec<JoinHandle<io::Result<()>>>,
    pub port: u16,
    pub plain_http: bool,
    pub database: String,
}

impl Server {
    pub fn start(py: Python<'_>, init: Py<PyAny>, smoke: bool) -> Result<Self, String> {
        // Reserve the required port before opening or upgrading a database.
        let admin = TcpListener::bind(if smoke {"127.0.0.1:0"} else {"0.0.0.0:5000"})
            .map_err(|e| format!("Cannot open the election server ({e}). Check whether another copy is using port 5000."))?;
        let port = admin.local_addr().map_err(|e| e.to_string())?.port();
        let voter = if smoke {
            None
        } else {
            TcpListener::bind("0.0.0.0:80").ok()
        };
        let plain_http = voter.is_some();
        let (dispatch, database, sweep): (Py<PyAny>, String, Py<PyAny>) = init
            .call0(py)
            .and_then(|v| v.extract(py))
            .map_err(|e| format!("Could not initialise the election database and pages. {e}"))?;
        let dispatch = Arc::new(dispatch);
        let runtime = tokio::runtime::Builder::new_multi_thread()
            .worker_threads(2)
            .max_blocking_threads(16)
            .enable_all()
            .build()
            .map_err(|e| e.to_string())?;
        let (stop, _) = watch::channel(false);
        let mut tasks = Vec::new();
        {
            let _guard = runtime.enter();
            // Phone pages are script-free. A locked phone or an idle
            // projector must never stop the review deadline from expiring.
            let mut stopping = stop.subscribe();
            let sweep = Arc::new(sweep);
            tasks.push(runtime.spawn(async move {
                while tokio::time::timeout(Duration::from_secs(1), stopping.changed())
                    .await
                    .is_err()
                {
                    let callback = sweep.clone();
                    let result = tokio::task::spawn_blocking(move || {
                        Python::attach(|py| callback.call0(py).map(|_| ()))
                    })
                    .await;
                    if !matches!(result, Ok(Ok(()))) {
                        eprintln!("Failed to process pending ballots. Retrying.");
                    }
                }
                Ok(())
            }));
            for socket in [Some(admin), voter].into_iter().flatten() {
                let port = socket.local_addr().map_err(|e| e.to_string())?.port();
                socket.set_nonblocking(true).map_err(|e| e.to_string())?;
                let listener =
                    tokio::net::TcpListener::from_std(socket).map_err(|e| e.to_string())?;
                let router = Router::new()
                    .fallback(request)
                    .layer(DefaultBodyLimit::max(16 * 1024 * 1024))
                    .with_state(Web {
                        dispatch: dispatch.clone(),
                        port,
                    });
                let mut shutdown = stop.subscribe();
                tasks.push(runtime.spawn(async move {
                    axum::serve(
                        listener,
                        router.into_make_service_with_connect_info::<SocketAddr>(),
                    )
                    .with_graceful_shutdown(async move {
                        let _ = shutdown.changed().await;
                    })
                    .await
                }));
            }
        }
        Ok(Self {
            runtime,
            stop,
            tasks,
            port,
            plain_http,
            database,
        })
    }

    pub fn headless(&self) {
        println!("FRCA Election at http://127.0.0.1:{}/admin", self.port);
        self.runtime.block_on(tokio::signal::ctrl_c()).ok();
    }

    pub fn stop(self) {
        let _ = self.stop.send(true);
        self.runtime.block_on(async {
            for task in self.tasks {
                let _ = tokio::time::timeout(Duration::from_secs(5), task).await;
            }
        });
        // Dropping the runtime waits for any active SQLite writes to finish.
    }
}
