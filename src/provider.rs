//! P007.1: local HTTP providers. Engine rules and fallback remain provider-independent.
use crate::board::{Board, N, Side};
use reqwest::{Client, Url};
use serde::Deserialize;
use serde_json::{Value, json};
use std::{fmt, time::Duration};

const MAX_RESPONSE: usize = 128 * 1024;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Provider {
    Ollama,
    OpenAiCompatible,
}
impl Provider {
    pub const ALL: [Self; 2] = [Self::Ollama, Self::OpenAiCompatible];
    pub fn label(self) -> &'static str {
        match self {
            Self::Ollama => "Ollama",
            Self::OpenAiCompatible => "OpenAI-compatible (local)",
        }
    }
    fn paths(self) -> (&'static str, &'static str) {
        match self {
            Self::Ollama => ("/api/tags", "/api/chat"),
            Self::OpenAiCompatible => ("/v1/models", "/v1/chat/completions"),
        }
    }
}
impl fmt::Display for Provider {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.label())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RequestTimeout {
    S5,
    S10,
    S25,
}
impl RequestTimeout {
    pub const ALL: [Self; 3] = [Self::S5, Self::S10, Self::S25];
    pub fn duration(self) -> Duration {
        Duration::from_secs(match self {
            Self::S5 => 5,
            Self::S10 => 10,
            Self::S25 => 25,
        })
    }
}
impl fmt::Display for RequestTimeout {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{} giây", self.duration().as_secs())
    }
}

#[derive(Debug, Clone)]
pub struct Config {
    pub provider: Provider,
    pub base: String,
    pub model: String,
    pub timeout: RequestTimeout,
}
impl Config {
    pub fn for_provider(provider: Provider) -> Self {
        let (base, model) = match provider {
            Provider::Ollama => ("http://127.0.0.1:11434", "qwen2.5:1.5b"),
            Provider::OpenAiCompatible => ("http://127.0.0.1:8080", ""),
        };
        Self {
            provider,
            base: base.into(),
            model: model.into(),
            timeout: RequestTimeout::S25,
        }
    }
}
impl Default for Config {
    fn default() -> Self {
        Self::for_provider(Provider::Ollama)
    }
}

fn endpoint(config: &Config, path: &str) -> Result<Url, String> {
    let mut u =
        Url::parse(config.base.trim()).map_err(|_| "URL máy chủ AI không hợp lệ".to_string())?;
    // No URL credentials, query, fragment, arbitrary path prefix or scheme.
    // Explicit, operator-controlled root URL; caller selects the API dialect.
    if !matches!(u.scheme(), "http" | "https")
        || u.host_str().is_none()
        || !u.username().is_empty()
        || u.password().is_some()
        || u.query().is_some()
        || u.fragment().is_some()
        || u.path() != "/"
    {
        return Err(
            "Chỉ nhập URL gốc http(s)://host:port, không kèm đường dẫn hoặc thông tin đăng nhập."
                .into(),
        );
    }
    u.set_path(path);
    Ok(u)
}
fn model(config: &Config) -> Result<&str, String> {
    let model = config.model.trim();
    if model.is_empty() || model.len() > 512 || model.chars().any(char::is_control) {
        return Err("Tên model trống hoặc không hợp lệ".into());
    }
    Ok(model)
}
fn client(timeout: Duration) -> Result<Client, String> {
    Client::builder()
        .connect_timeout(Duration::from_secs(3).min(timeout))
        .timeout(timeout)
        .redirect(reqwest::redirect::Policy::none())
        .no_proxy()
        .build()
        .map_err(|_| "Không tạo được HTTP client".into())
}
fn request_error(e: reqwest::Error) -> String {
    // Do not return URL, credentials, raw HTTP response or server diagnostics.
    if e.is_timeout() {
        "Máy chủ AI quá thời gian chờ".into()
    } else if e.is_connect() {
        "Không kết nối được máy chủ AI".into()
    } else {
        "Yêu cầu đến máy chủ AI thất bại".into()
    }
}
async fn read_json(mut response: reqwest::Response) -> Result<Value, String> {
    if !response.status().is_success() {
        return Err(format!("Máy chủ AI HTTP {}", response.status().as_u16()));
    }
    if response
        .content_length()
        .is_some_and(|n| n > MAX_RESPONSE as u64)
    {
        return Err("Phản hồi AI quá lớn".into());
    }
    let mut bytes = Vec::new();
    while let Some(chunk) = response.chunk().await.map_err(request_error)? {
        if chunk.len() > MAX_RESPONSE - bytes.len() {
            return Err("Phản hồi AI quá lớn".into());
        }
        bytes.extend_from_slice(&chunk);
    }
    let value: Value = serde_json::from_slice(&bytes)
        .map_err(|_| "Máy chủ AI trả JSON không hợp lệ".to_string())?;
    if value.get("error").is_some_and(|v| !v.is_null()) {
        return Err("Máy chủ AI trả lỗi".into());
    }
    Ok(value)
}
fn model_present(provider: Provider, v: &Value, model: &str) -> Result<bool, String> {
    let (list, field) = match provider {
        Provider::Ollama => ("models", "name"),
        Provider::OpenAiCompatible => ("data", "id"),
    };
    let latest = format!("{model}:latest");
    Ok(v.get(list)
        .and_then(Value::as_array)
        .ok_or("Danh sách model không hợp lệ")?
        .iter()
        .any(|m| {
            m.get(field).and_then(Value::as_str).is_some_and(|n| {
                n == model || (provider == Provider::Ollama && n == latest.as_str())
            })
        }))
}

pub async fn test(config: &Config) -> Result<String, String> {
    let selected = model(config)?;
    let url = endpoint(config, config.provider.paths().0)?;
    let response = client(config.timeout.duration())?
        .get(url)
        .send()
        .await
        .map_err(request_error)?;
    let v = read_json(response).await?;
    if model_present(config.provider, &v, selected)? {
        Ok(format!("Đã kết nối · {} · {selected}", config.provider))
    } else {
        Err(format!("Kết nối được, nhưng chưa có model {selected}"))
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Reply {
    row: usize,
    col: usize,
}

fn validate(content: &str, board: &Board, allowed: &[usize]) -> Result<usize, String> {
    let m: Reply =
        serde_json::from_str(content).map_err(|_| "AI không trả đúng JSON row/col".to_string())?;
    if !(1..=N).contains(&m.row) || !(1..=N).contains(&m.col) {
        return Err("AI chọn tọa độ ngoài bàn cờ".into());
    }
    let p = (m.row - 1) * N + (m.col - 1);
    if !board.empty(p) || !allowed.contains(&p) {
        return Err("AI chọn nước không hợp lệ hoặc ngoài danh sách".into());
    }
    Ok(p)
}
fn payload(config: &Config, selected: &str, board: &Board, side: Side, allowed: &[usize]) -> Value {
    let pairs: Vec<_> = allowed
        .iter()
        .map(|p| format!("({}, {})", p / N + 1, p % N + 1))
        .collect();
    let prompt = format!(
        "You play {} in a 15x15 freestyle Gomoku game. Five or more in a row wins. Opponent is {}. Empty cells are dots. Rows and columns start at 1. Choose exactly one move from this list, considering attack, defense and forks: {}. Return ONLY a JSON object with integer row and col.\nBoard:\n{}",
        side.mark(),
        side.other().mark(),
        pairs.join(", "),
        board.display_grid()
    );
    let messages = json!([{"role":"user","content":prompt}]);
    match config.provider {
        Provider::Ollama => json!({
            "model": selected, "stream": false, "messages": messages,
            "format": {"type":"object","properties":{"row":{"type":"integer","minimum":1,"maximum":15},"col":{"type":"integer","minimum":1,"maximum":15}},"required":["row","col"],"additionalProperties":false},
            "options":{"temperature":0.1,"num_predict":96,"num_ctx":2048}
        }),
        // Minimum common chat-completions contract. No API key, server-specific
        // structured-output extension or automatic retry. Strict local validator
        // still rejects non-JSON, wrong coordinates and non-candidate moves.
        Provider::OpenAiCompatible => json!({
            "model": selected, "stream": false, "messages": messages,
            "temperature": 0.1, "max_tokens": 96
        }),
    }
}
fn extract(provider: Provider, v: &Value) -> Result<&str, String> {
    let content = match provider {
        Provider::Ollama => v.pointer("/message/content"),
        Provider::OpenAiCompatible => v.pointer("/choices/0/message/content"),
    };
    content
        .and_then(Value::as_str)
        .ok_or_else(|| "Thiếu message.content trong phản hồi AI".into())
}

pub async fn choose(
    config: &Config,
    board: &Board,
    side: Side,
    allowed: &[usize],
) -> Result<usize, String> {
    choose_with_timeout(config, board, side, allowed, config.timeout.duration()).await
}
async fn choose_with_timeout(
    config: &Config,
    board: &Board,
    side: Side,
    allowed: &[usize],
    timeout: Duration,
) -> Result<usize, String> {
    let selected = model(config)?;
    let url = endpoint(config, config.provider.paths().1)?;
    if allowed.is_empty() || allowed.iter().any(|&p| !board.empty(p)) {
        return Err("Danh sách ứng viên trống hoặc không hợp lệ".into());
    }
    let response = client(timeout)?
        .post(url)
        .json(&payload(config, selected, board, side, allowed))
        .send()
        .await
        .map_err(request_error)?;
    let v = read_json(response).await?;
    validate(extract(config.provider, &v)?, board, allowed)
}

// Actual loopback HTTP transport fixture: no external server, no dependency
// changes, bounded accept/read/write waits. This is mock contract testing,
// explicitly not Ollama/llama.cpp/LM Studio runtime acceptance.
#[cfg(test)]
pub(crate) mod mock {
    use super::*;
    use std::{
        io::{Read, Write},
        net::TcpListener,
        sync::{
            Arc,
            atomic::{AtomicBool, Ordering},
        },
        thread::{self, JoinHandle},
        time::Instant,
    };

    pub(crate) struct Request {
        pub(crate) line: String,
        pub(crate) body: Vec<u8>,
    }
    pub(crate) struct Server {
        pub(crate) base: String,
        pub(crate) arrived: Arc<AtomicBool>,
        worker: JoinHandle<Request>,
    }
    impl Server {
        pub(crate) fn config(&self, provider: Provider) -> Config {
            Config {
                base: self.base.clone(),
                model: "test-model".into(),
                ..Config::for_provider(provider)
            }
        }
        pub(crate) fn join(self) -> Request {
            self.worker.join().expect("HTTP fixture")
        }
    }
    pub(crate) fn serve(
        status: &'static str,
        headers: &'static str,
        body: String,
        delay: Duration,
    ) -> Server {
        let listener = TcpListener::bind(("127.0.0.1", 0)).unwrap();
        let base = format!("http://{}", listener.local_addr().unwrap());
        listener.set_nonblocking(true).unwrap();
        let arrived = Arc::new(AtomicBool::new(false));
        let seen = arrived.clone();
        let worker = thread::spawn(move || {
            let deadline = Instant::now() + Duration::from_secs(5);
            let mut stream = loop {
                match listener.accept() {
                    Ok((stream, _)) => break stream,
                    Err(e)
                        if e.kind() == std::io::ErrorKind::WouldBlock
                            && Instant::now() < deadline =>
                    {
                        thread::sleep(Duration::from_millis(5))
                    }
                    Err(e) => panic!("fixture accept: {e}"),
                }
            };
            stream.set_nonblocking(false).unwrap();
            stream
                .set_read_timeout(Some(Duration::from_secs(3)))
                .unwrap();
            stream
                .set_write_timeout(Some(Duration::from_secs(3)))
                .unwrap();
            let mut bytes = Vec::new();
            let mut buf = [0u8; 4096];
            let (end, len) = loop {
                if let Some(i) = bytes.windows(4).position(|w| w == b"\r\n\r\n") {
                    let header = std::str::from_utf8(&bytes[..i]).unwrap();
                    let len = header
                        .lines()
                        .filter_map(|l| l.split_once(':'))
                        .find(|(k, _)| k.eq_ignore_ascii_case("content-length"))
                        .map(|(_, v)| v.trim().parse::<usize>().unwrap())
                        .unwrap_or(0);
                    assert!(len <= MAX_RESPONSE, "fixture request too large");
                    break (i + 4, len);
                }
                let n = stream.read(&mut buf).unwrap();
                assert!(n > 0 && bytes.len() + n <= MAX_RESPONSE);
                bytes.extend_from_slice(&buf[..n]);
            };
            while bytes.len() < end + len {
                let n = stream.read(&mut buf).unwrap();
                assert!(n > 0 && bytes.len() + n <= MAX_RESPONSE + 4096);
                bytes.extend_from_slice(&buf[..n]);
            }
            let line = std::str::from_utf8(&bytes[..end])
                .unwrap()
                .lines()
                .next()
                .unwrap()
                .to_owned();
            let request = Request {
                line,
                body: bytes[end..end + len].to_vec(),
            };
            seen.store(true, Ordering::Release);
            thread::sleep(delay);
            let response = format!(
                "HTTP/1.1 {status}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n{headers}\r\n{body}",
                body.len()
            );
            // Cancellation/timeout deliberately closes the peer; do not panic on it.
            let _ = stream.write_all(response.as_bytes());
            request
        });
        Server {
            base,
            arrived,
            worker,
        }
    }
    pub(crate) fn reply(provider: Provider, content: &str) -> String {
        match provider {
            Provider::Ollama => json!({"message":{"content":content}}),
            Provider::OpenAiCompatible => json!({"choices":[{"message":{"content":content}}]}),
        }
        .to_string()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rejects_bad_provider_moves() {
        let mut b = Board::default();
        b.put(0, Side::X);
        let allowed = [0, 16];
        assert_eq!(validate(r#"{"row":2,"col":2}"#, &b, &allowed), Ok(16));
        for reply in [
            r#"{"row":0,"col":2}"#,
            r#"{"row":16,"col":2}"#,
            r#"{"row":1,"col":1}"#,
            r#"{"row":2,"col":3}"#,
            r#"{"row":2,"col":2,"extra":0}"#,
            r#"{"row":2,"row":2,"col":2}"#,
            r#"{"row":2.0,"col":2}"#,
            "not json",
        ] {
            assert!(validate(reply, &b, &allowed).is_err(), "{reply}");
        }
    }
    #[test]
    fn endpoint_is_root_only_for_both() {
        for p in Provider::ALL {
            let c = Config::for_provider(p);
            assert!(
                endpoint(&c, p.paths().1)
                    .unwrap()
                    .as_str()
                    .ends_with(p.paths().1)
            );
            for base in [
                "file:///a",
                "http://user@localhost",
                "http://user:pw@localhost",
                "http://localhost/api/chat",
                "http://localhost/v1",
                "http://localhost/?key=x",
                "http://localhost/#x",
            ] {
                assert!(
                    endpoint(
                        &Config {
                            base: base.into(),
                            ..c.clone()
                        },
                        p.paths().1
                    )
                    .is_err(),
                    "{base}"
                );
            }
        }
        assert_eq!(Config::default().provider, Provider::Ollama);
        assert_eq!(
            Config::default().timeout.duration(),
            Duration::from_secs(25)
        );
    }
    #[tokio::test(flavor = "current_thread")]
    async fn mock_both_dialects_list_and_choose() {
        for p in Provider::ALL {
            let listing = match p {
                Provider::Ollama => json!({"models":[{"name":"test-model:latest"}]}),
                Provider::OpenAiCompatible => json!({"data":[{"id":"test-model"}]}),
            };
            let server = mock::serve("200 OK", "", listing.to_string(), Duration::ZERO);
            assert!(
                test(&server.config(p))
                    .await
                    .unwrap()
                    .contains("test-model")
            );
            assert_eq!(server.join().line, format!("GET {} HTTP/1.1", p.paths().0));

            let server = mock::serve(
                "200 OK",
                "",
                mock::reply(p, r#"{"row":2,"col":2}"#),
                Duration::ZERO,
            );
            let mut b = Board::default();
            b.put(0, Side::X);
            assert_eq!(
                choose(&server.config(p), &b, Side::O, &[16, 17]).await,
                Ok(16)
            );
            let request = server.join();
            assert_eq!(request.line, format!("POST {} HTTP/1.1", p.paths().1));
            let body: Value = serde_json::from_slice(&request.body).unwrap();
            assert_eq!(body["model"], "test-model");
            assert_eq!(body["stream"], false);
            assert!(
                body["messages"][0]["content"]
                    .as_str()
                    .unwrap()
                    .contains("(2, 2), (2, 3)")
            );
            match p {
                Provider::Ollama => assert_eq!(body["format"]["required"], json!(["row", "col"])),
                Provider::OpenAiCompatible => {
                    assert_eq!(body["max_tokens"], 96);
                    assert!(body.get("format").is_none());
                }
            }
        }
    }
    #[tokio::test(flavor = "current_thread")]
    async fn mock_missing_model_and_malformed_list() {
        for p in Provider::ALL {
            let empty = if p == Provider::Ollama {
                r#"{"models":[]}"#
            } else {
                r#"{"data":[]}"#
            };
            for body in [empty, r#"{"wrong":[]}"#] {
                let server = mock::serve("200 OK", "", body.into(), Duration::ZERO);
                assert!(test(&server.config(p)).await.is_err());
                server.join();
            }
        }
    }
    #[tokio::test(flavor = "current_thread")]
    async fn mock_bad_responses_fail_closed() {
        for p in Provider::ALL {
            let good = mock::reply(p, r#"{"row":2,"col":2}"#);
            let cases = [
                ("503 Service Unavailable", "", good.clone()),
                (
                    "302 Found",
                    "Location: http://127.0.0.1:1/secret\r\n",
                    good.clone(),
                ),
                ("200 OK", "", "not json".into()),
                (
                    "200 OK",
                    "",
                    r#"{"error":{"message":"do not expose"}}"#.into(),
                ),
                ("200 OK", "", mock::reply(p, r#"{"row":2,"col":3}"#)),
                ("200 OK", "", mock::reply(p, r#"{"row":1,"col":1}"#)),
                ("200 OK", "", "x".repeat(MAX_RESPONSE + 1)),
            ];
            let mut b = Board::default();
            b.put(0, Side::X);
            for (status, headers, body) in cases {
                let server = mock::serve(status, headers, body, Duration::ZERO);
                let err = choose(&server.config(p), &b, Side::O, &[16])
                    .await
                    .unwrap_err();
                if status.starts_with("302") {
                    assert!(err.contains("302"));
                }
                if status.starts_with("503") {
                    assert!(err.contains("503"));
                }
                assert!(!err.contains("do not expose"));
                server.join();
            }
        }
    }
    #[tokio::test(flavor = "current_thread")]
    async fn mock_deadline_covers_response_wait() {
        for p in Provider::ALL {
            let server = mock::serve(
                "200 OK",
                "",
                mock::reply(p, r#"{"row":2,"col":2}"#),
                Duration::from_millis(900),
            );
            let cfg = server.config(p);
            let err = choose_with_timeout(
                &cfg,
                &Board::default(),
                Side::X,
                &[16],
                Duration::from_millis(350),
            )
            .await
            .unwrap_err();
            assert!(err.contains("thời gian chờ"), "{err}");
            server.join();
        }
    }
    #[tokio::test(flavor = "current_thread")]
    async fn invalid_input_does_not_require_server() {
        let cfg = Config {
            base: "http://127.0.0.1:1".into(),
            model: "".into(),
            ..Config::default()
        };
        assert!(
            choose(&cfg, &Board::default(), Side::X, &[16])
                .await
                .unwrap_err()
                .contains("model")
        );
        let cfg = Config {
            model: "m".into(),
            ..cfg
        };
        assert!(
            choose(&cfg, &Board::default(), Side::X, &[225])
                .await
                .unwrap_err()
                .contains("ứng viên")
        );
    }
}
