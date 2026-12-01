"""Local-only development fixture for Aether's optional sensor widget.

Run manually with Python 3; Ctrl+C to stop. No LHM, driver, elevation or
external connection required. All readings and labels are simulated.
Do not run alongside a real provider on the same port.
"""

import json
import math
import time
from http.server import BaseHTTPRequestHandler, HTTPServer


def inventory():
    wave = math.sin(time.monotonic() / 4)

    def sensor(identifier, kind, name, value):
        return {
            "SensorId": identifier,
            "Type": kind,
            "Text": name,
            "RawValue": value,
            "Children": [],
        }

    return {
        "Text": "Sensor",
        "Children": [{
            "Text": "Simulated hardware",
            "Children": [
                sensor("/fixture/cpu/temperature/0", "Temperature", "SIM CPU Package", round(55 + wave * 5, 1)),
                sensor("/fixture/cpu/temperature/1", "Temperature", "SIM CPU CCD 1", "48,5 °C"),
                sensor("/fixture/cpu/clock/0", "Clock", "SIM CPU Core", round(4200 + wave * 200)),
                sensor("/fixture/cpu/power/0", "Power", "SIM CPU Package Power", round(65 + wave * 10, 1)),
                sensor("/fixture/gpu/clock/0", "Clock", "SIM GPU Core", 2400),
                sensor("/fixture/gpu/power/0", "Power", "SIM GPU Power", 125),
                sensor("/fixture/ssd/temperature/0", "Temperature", "SIM SSD", 42),
                sensor("/fixture/fan/0", "Fan", "SIM Fan", round(950 + wave * 100)),
                sensor("/fixture/fan/1", "Fan", "SIM Stopped Fan", 0),
                sensor("/fixture/voltage/0", "Voltage", "SIM Voltage", 1.125),
                sensor("/fixture/load/0", "Load", "SIM Load", round(35 + wave * 10, 1)),
                sensor("/fixture/temperature/0", "Temperature", "SIM Missing sensor", None),
                sensor("/fixture/control/0", "Control", "SIM Unsupported control", 50),
            ],
        }],
    }


class Handler(BaseHTTPRequestHandler):
    def do_GET(self):
        if self.path != "/data.json":
            self.send_error(404)
            return
        body = json.dumps(inventory(), ensure_ascii=False).encode("utf-8")
        self.send_response(200)
        self.send_header("Content-Type", "application/json")
        self.send_header("Content-Length", str(len(body)))
        self.send_header("Connection", "close")
        self.end_headers()
        self.wfile.write(body)

    def log_message(self, _format, *_args):
        pass


class LocalServer(HTTPServer):
    allow_reuse_address = False

    def get_request(self):
        client, address = super().get_request()
        client.settimeout(2)
        return client, address


if __name__ == "__main__":
    with LocalServer(("127.0.0.1", 8085), Handler) as server:
        print("SIMULATED sensors only: http://127.0.0.1:8085/data.json (Ctrl+C to stop)", flush=True)
        try:
            server.serve_forever()
        except KeyboardInterrupt:
            pass
