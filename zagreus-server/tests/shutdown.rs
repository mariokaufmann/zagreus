#![cfg(unix)]

use std::io::Read;
use std::net::{TcpListener, TcpStream};
use std::path::PathBuf;
use std::process::{Child, Command, ExitStatus, Stdio};
use std::time::{Duration, Instant};

const STARTUP_TIMEOUT: Duration = Duration::from_secs(10);
const SHUTDOWN_TIMEOUT: Duration = Duration::from_secs(1);

struct Server {
    process: Child,
    port: u16,
    home: PathBuf,
}

impl Server {
    fn start(name: &str) -> Server {
        let home = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(name);
        std::fs::create_dir_all(&home).unwrap();
        let port = TcpListener::bind("127.0.0.1:0")
            .and_then(|listener| listener.local_addr())
            .unwrap()
            .port();
        let process = Command::new(env!("CARGO_BIN_EXE_zagreus-server"))
            .args(["--server-port", &port.to_string()])
            .env("HOME", &home)
            .stdout(Stdio::piped())
            .spawn()
            .unwrap();
        Server {
            process,
            port,
            home,
        }
    }

    fn connect(&self) -> TcpStream {
        let start = Instant::now();
        loop {
            match TcpStream::connect(("127.0.0.1", self.port)) {
                Ok(stream) => return stream,
                Err(err) if start.elapsed() > STARTUP_TIMEOUT => {
                    panic!("Server did not start: {err}")
                }
                Err(_) => std::thread::sleep(Duration::from_millis(20)),
            }
        }
    }

    fn send_signal(&self, signal: &str) {
        let status = Command::new("kill")
            .args(["-s", signal, &self.process.id().to_string()])
            .status()
            .unwrap();
        assert!(status.success());
    }

    fn wait_for_exit(&mut self) -> ExitStatus {
        let start = Instant::now();
        loop {
            if let Some(status) = self.process.try_wait().unwrap() {
                println!("Server exited after {:?}", start.elapsed());
                return status;
            }
            assert!(
                start.elapsed() < SHUTDOWN_TIMEOUT,
                "Server is still running"
            );
            std::thread::sleep(Duration::from_millis(5));
        }
    }
}

impl Drop for Server {
    fn drop(&mut self) {
        let _ = self.process.kill();
        let _ = self.process.wait();
        let _ = std::fs::remove_dir_all(&self.home);
    }
}

fn assert_stops_with_open_websocket(signal: &str) {
    let mut server = Server::start(&format!("shutdown_{signal}"));
    let url = format!("ws://127.0.0.1:{}/ws/instance/test", server.port);
    let (_websocket, _) = tungstenite::client(url, server.connect()).unwrap();

    server.send_signal(signal);
    let status = server.wait_for_exit();

    assert_eq!(status.code(), Some(0));
    let mut output = String::new();
    let mut stdout = server.process.stdout.take().unwrap();
    stdout.read_to_string(&mut output).unwrap();
    assert!(output.contains(&format!("Received SIG{signal}, shutting down.")));
}

#[test]
fn test_sigterm_stops_server_with_open_websocket() {
    assert_stops_with_open_websocket("TERM");
}

#[test]
fn test_sigint_stops_server_with_open_websocket() {
    assert_stops_with_open_websocket("INT");
}
