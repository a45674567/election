"""Load the native desktop app and adapt its HTTP requests to the Flask views."""
import io
import os
import sys
from urllib.parse import unquote_to_bytes

import frca_native


def initialise():
    import app

    def dispatch(method, path, query, headers, body, remote, port):
        # PEP 3333 maps incoming bytes to Latin-1, including the decoded path.
        environ = {
            "REQUEST_METHOD": method,
            "SCRIPT_NAME": "",
            "PATH_INFO": unquote_to_bytes(path).decode("latin1"),
            "QUERY_STRING": query,
            "SERVER_NAME": "localhost",
            "SERVER_PORT": str(port),
            "SERVER_PROTOCOL": "HTTP/1.1",
            "REMOTE_ADDR": remote,
            "CONTENT_LENGTH": str(len(body)),
            "wsgi.version": (1, 0),
            "wsgi.url_scheme": "http",
            "wsgi.input": io.BytesIO(body),
            "wsgi.errors": sys.stderr or io.StringIO(),
            "wsgi.multithread": True,
            "wsgi.multiprocess": False,
            "wsgi.run_once": False,
        }
        for name, value in headers:
            if name == "content-length" or "_" in name:
                continue
            key = "CONTENT_TYPE" if name == "content-type" else "HTTP_" + name.upper().replace("-", "_")
            sep = "; " if name == "cookie" else ", "
            decoded = value.decode("latin1")
            environ[key] = environ[key] + sep + decoded if key in environ else decoded

        status, response_headers = None, None
        chunks = []

        def start_response(line, fields, exc_info=None):
            nonlocal status, response_headers
            status, response_headers = int(line.split()[0]), fields
            return chunks.append

        response = app.app(environ, start_response)
        try:
            chunks.extend(response)
            return status, response_headers, b"".join(chunks)
        finally:
            if hasattr(response, "close"):
                response.close()

    def sweep():
        with app.app.app_context():
            app.sweep_provisional_ballots()

    return dispatch, app.DB_PATH, sweep


def main():
    # A smoke run binds only to an ephemeral loopback port. The caller
    # supplies a private temporary folder, so it cannot affect real data.
    smoke = "--smoke-test" in sys.argv
    if smoke:
        os.environ.pop("FRCA_DB_PATH", None)
        folder = os.environ["FRCA_DATA_DIR"]
        ready = os.path.join(folder, "ready")
    else:
        ready = None
    frca_native.run(initialise, "--headless" in sys.argv, ready)


if __name__ == "__main__":
    main()
